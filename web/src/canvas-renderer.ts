/**
 * Canvas 2D implementation of `MapRenderer` for the lunar surface.
 *
 * Two looks share one code path, blended by the camera tilt: the flat top-down board (tilt 1) and
 * the default oblique view (tilt `PERSPECTIVE_TILT`) where each hex is a prism raised by its
 * elevation, lit by the low polar Sun, with structures standing upright. Hexes are drawn back to
 * front (painter's order) with off-screen culling; a chunk cache is deferred until profiling asks
 * for it (docs/map-view-plan.md, M.9).
 *
 * Meaning is never carried by colour alone (AGENTS.md §5): permanent shadow is hatched, eternal
 * light has a bright inner outline, and deposits use distinct shapes.
 */
import { Light, Terrain, indexOf, type MapData, type Tile } from './core';
import terrainAtlasUrl from './assets/lunar-terrain.webp';
import marsAtlasUrl from './assets/mars-terrain.webp?no-inline';
import titanAtlasUrl from './assets/titan-terrain.webp?no-inline';
import buildingAtlasUrl from './assets/building-materials.webp?no-inline';
import { discBounds, hexToWorld, type Point } from './hexmath';
import { shapeOf } from './building-shapes';
import {
  BUILDING_SUN_HEIGHT,
  SILICON,
  buildingModel,
  depositModel,
  type Face,
} from './building-models';
import {
  EDGE_NEIGHBOURS,
  PERSPECTIVE_TILT,
  Projection,
  relief as reliefOf,
  type Camera,
} from './projection';
import {
  MAX_HEIGHT,
  SKIRT_DEPTH,
  SUN,
  elevationHeight,
  sideShade,
  slopeBrightness,
} from './relief';
import type {
  CeresHazardKey,
  DustLevelKey,
  EuropaCycleKey,
  SurfaceLayerKey,
  TitanWeatherKey,
} from './protocol';
import type { MapRenderer, Scene, StructureMark, ViewState } from './renderer';
// Optional raster atlas hooks for Ceres and Europa (left commented until the graphics agent supplies assets):
// import ceresAtlasUrl from './assets/ceres-terrain.webp?no-inline';
// import europaAtlasUrl from './assets/europa-terrain.webp?no-inline';

const TERRAIN_FILL: Record<Terrain, [number, number, number]> = {
  [Terrain.Plain]: [132, 134, 142],
  [Terrain.Highland]: [166, 160, 148],
  [Terrain.CraterFloor]: [58, 63, 78],
  [Terrain.CraterRim]: [108, 104, 104],
  [Terrain.Peak]: [214, 210, 200],
  [Terrain.HydrocarbonSea]: [42, 68, 86],
  [Terrain.NitrogenGlacier]: [224, 210, 183],
  [Terrain.ChaosIce]: [112, 134, 158],
};

const MARS_TERRAIN_FILL: Record<Terrain, [number, number, number]> = {
  [Terrain.Plain]: [166, 98, 68],
  [Terrain.Highland]: [192, 126, 86],
  [Terrain.CraterFloor]: [94, 58, 52],
  [Terrain.CraterRim]: [134, 78, 58],
  [Terrain.Peak]: [216, 166, 128],
  [Terrain.HydrocarbonSea]: [42, 68, 86],
  [Terrain.NitrogenGlacier]: [224, 210, 183],
  [Terrain.ChaosIce]: [112, 134, 158],
};

const TITAN_TERRAIN_FILL: Record<Terrain, [number, number, number]> = {
  [Terrain.Plain]: [184, 126, 56],
  [Terrain.Highland]: [210, 156, 84],
  [Terrain.CraterFloor]: [96, 68, 44],
  [Terrain.CraterRim]: [148, 102, 54],
  [Terrain.Peak]: [228, 188, 128],
  [Terrain.HydrocarbonSea]: [38, 64, 78],
  [Terrain.NitrogenGlacier]: [224, 210, 183],
  [Terrain.ChaosIce]: [112, 134, 158],
};

const CERES_TERRAIN_FILL: Record<Terrain, [number, number, number]> = {
  [Terrain.Plain]: [86, 88, 96],
  [Terrain.Highland]: [116, 118, 126],
  [Terrain.CraterFloor]: [44, 47, 56],
  [Terrain.CraterRim]: [102, 106, 118],
  [Terrain.Peak]: [198, 206, 218],
  [Terrain.HydrocarbonSea]: [42, 68, 86],
  [Terrain.NitrogenGlacier]: [224, 210, 183],
  [Terrain.ChaosIce]: [112, 134, 158],
};

const EUROPA_TERRAIN_FILL: Record<Terrain, [number, number, number]> = {
  [Terrain.Plain]: [188, 206, 224],
  [Terrain.Highland]: [206, 218, 232],
  [Terrain.CraterFloor]: [118, 146, 174],
  [Terrain.CraterRim]: [158, 178, 198],
  [Terrain.Peak]: [232, 240, 248],
  [Terrain.HydrocarbonSea]: [42, 68, 86],
  [Terrain.NitrogenGlacier]: [224, 210, 183],
  [Terrain.ChaosIce]: [118, 136, 158],
};

const PLUTO_TERRAIN_FILL: Record<Terrain, [number, number, number]> = {
  [Terrain.Plain]: [162, 108, 110],
  [Terrain.Highland]: [192, 140, 123],
  [Terrain.CraterFloor]: [102, 62, 79],
  [Terrain.CraterRim]: [131, 79, 87],
  [Terrain.Peak]: [226, 179, 150],
  [Terrain.HydrocarbonSea]: [70, 67, 87],
  [Terrain.ChaosIce]: [153, 114, 139],
  [Terrain.NitrogenGlacier]: [227, 213, 192],
};

/** Colour of each player's marker; the player number is always drawn next to it as well. */
export const PLAYER_COLORS = [
  '#ff5a5f',
  '#4dabf7',
  '#ffd43b',
  '#69db7c',
  '#da77f2',
  '#ffa94d',
  '#3bc9db',
  '#f783ac',
] as const;

export const ASI_COLOR = '#e6194b';

export function ownerColor(owner: number): string {
  if (owner === 250) return ASI_COLOR;
  return PLAYER_COLORS[owner % PLAYER_COLORS.length] ?? '#fff';
}

const BACKGROUND = '#07090f';
const MARS_BACKGROUND = '#140907';
const TITAN_BACKGROUND = '#181007';
const CERES_BACKGROUND = '#0a0b0e';
const EUROPA_BACKGROUND = '#070c14';
const UNKNOWN_FILL = '#0d1019';
const MARS_UNKNOWN_FILL = '#1d0e0b';
const TITAN_UNKNOWN_FILL = '#24170a';
const CERES_UNKNOWN_FILL = '#12141a';
const EUROPA_UNKNOWN_FILL = '#0b1420';
const MIN_SCALE_FOR_DETAIL = 9;
// The atlas has three cells across, in Terrain code order. Sample inside each cell so that
// a coordinate-based offset can vary the crop without bleeding into the neighbouring material.
const ATLAS_CELL = 160;
const ATLAS_SAMPLE = 120;

type Rgb = [number, number, number];

/** Brighter on high ground, darker in depressions: ±28 for ±1000 m. */
function elevationShade(elevation: number): number {
  return Math.max(-28, Math.min(28, Math.round(elevation * 0.028)));
}

function rgb([r, g, b]: Rgb, delta: number, factor = 1): string {
  const c = (v: number) => Math.max(0, Math.min(255, Math.round((v + delta) * factor)));
  return `rgb(${c(r)},${c(g)},${c(b)})`;
}

/** Per-map data the renderer derives once: heights, base colours, neighbours and slope light. */
interface Prepared {
  map: MapData;
  layer: SurfaceLayerKey;
  heights: Float64Array;
  base: Rgb[];
  /** Brightness offset from the slope towards the Sun; applied scaled by the relief. */
  slope: Int8Array;
  /** `6 * i + e`: index of the neighbour behind edge `e` of tile `i`, or -1 off the map. */
  neighbours: Int32Array;
  world: Point[];
  /** Tile indices back to front for the cached angle. */
  order: number[];
  orderAngle: number;
}

/** Even-odd point-in-polygon test. */
export function inPolygon(
  x: number,
  y: number,
  pts: readonly (readonly [number, number])[],
): boolean {
  let inside = false;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    const a = pts[i];
    const b = pts[j];
    if (!a || !b) continue;
    if (a[1] > y !== b[1] > y && x < ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1]) + a[0]) {
      inside = !inside;
    }
  }
  return inside;
}

export class CanvasMapRenderer implements MapRenderer {
  private canvas: HTMLCanvasElement | undefined;
  private ctx: CanvasRenderingContext2D | undefined;
  private width = 0;
  private height = 0;
  private dpr = 1;
  private view: Camera = { cx: 0, cy: 0, scale: 10, angle: 0, tilt: PERSPECTIVE_TILT };
  private grid = true;
  private prepared: Prepared | undefined;
  private proj = new Projection(this.view, 0, 0);
  private terrainAtlas: HTMLImageElement | undefined;
  private marsAtlas: HTMLImageElement | undefined;
  private titanAtlas: HTMLImageElement | undefined;
  private buildingAtlas: HTMLImageElement | undefined;
  private readonly buildingShadows = new WeakMap<readonly Face[], Map<number, Path2D>>();
  private invalidate: (() => void) | undefined;

  mount(container: HTMLElement, invalidate: () => void): HTMLElement {
    const canvas = document.createElement('canvas');
    canvas.style.display = 'block';
    canvas.style.touchAction = 'none';
    container.appendChild(canvas);
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d') ?? undefined;
    this.invalidate = invalidate;
    return canvas;
  }

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
    this.dpr = (typeof window === 'undefined' ? 1 : window.devicePixelRatio) || 1;
    if (this.canvas) {
      this.canvas.width = Math.max(1, Math.round(width * this.dpr));
      this.canvas.height = Math.max(1, Math.round(height * this.dpr));
      this.canvas.style.width = `${width}px`;
      this.canvas.style.height = `${height}px`;
    }
    this.proj = new Projection(this.view, this.width, this.height);
  }

  setView(view: ViewState): void {
    this.view = view;
    this.proj = new Projection(view, this.width, this.height);
  }

  setGrid(on: boolean): void {
    this.grid = on;
  }

  fit(map: MapData, tilt: number): ViewState {
    const { width, height } = discBounds(map.radius);
    const relief = reliefOf(tilt);
    // The oblique view is shorter, but raised hexes and the edge wall add height back.
    const needHeight = height * tilt + (1.4 + SKIRT_DEPTH) * relief;
    const scale = Math.max(2, Math.min(this.width / width, this.height / needHeight) * 0.96);
    return { cx: 0, cy: 0, scale, angle: 0, tilt };
  }

  private prepare(map: MapData, layer: SurfaceLayerKey = 'moon'): Prepared {
    if (this.prepared?.map === map && this.prepared.layer === layer) return this.prepared;
    const palette =
      layer === 'pluto'
        ? PLUTO_TERRAIN_FILL
        : layer === 'mars'
          ? MARS_TERRAIN_FILL
          : layer === 'titan'
            ? TITAN_TERRAIN_FILL
            : layer === 'ceres'
              ? CERES_TERRAIN_FILL
              : layer === 'europa'
                ? EUROPA_TERRAIN_FILL
                : TERRAIN_FILL;
    const n = map.tiles.length;
    const heights = new Float64Array(n);
    const base: Rgb[] = [];
    const slope = new Int8Array(n);
    const neighbours = new Int32Array(n * 6);
    const world: Point[] = [];
    for (const [i, t] of map.tiles.entries()) {
      heights[i] = elevationHeight(t.elevation, t.known);
      base.push(palette[t.terrain]);
      world.push(hexToWorld(t.q, t.r));
      for (const [e, off] of EDGE_NEIGHBOURS.entries()) {
        neighbours[i * 6 + e] = indexOf(map.radius, t.q + off.q, t.r + off.r);
      }
    }
    for (const [i, t] of map.tiles.entries()) {
      if (!t.known) continue;
      const diffs: (number | undefined)[] = [];
      for (let e = 0; e < 6; e++) {
        const nb = map.tiles[neighbours[i * 6 + e] ?? -1];
        diffs.push(nb?.known ? nb.elevation - t.elevation : undefined);
      }
      slope[i] = slopeBrightness(diffs);
    }
    this.prepared = {
      map,
      layer,
      heights,
      base,
      slope,
      neighbours,
      world,
      order: [],
      orderAngle: NaN,
    };
    return this.prepared;
  }

  /** Tile indices from far to near for the current view angle (cached while the angle holds). */
  private orderFor(prep: Prepared): readonly number[] {
    const angle = this.view.angle;
    if (prep.orderAngle !== angle) {
      const keys = prep.world.map((w) => this.proj.depth(w.x, w.y));
      prep.order = prep.world.map((_, i) => i);
      prep.order.sort((a, b) => {
        const ka = keys[a];
        const kb = keys[b];
        if (!ka || !kb) return 0;
        return ka.ry - kb.ry || ka.rx - kb.rx || a - b;
      });
      prep.orderAngle = angle;
    }
    return prep.order;
  }

  /** Top face of a hex in screen space (also the picking shape); `size` is in pixels. */
  private topPolygon(sx: number, sy: number, size: number): [number, number][] {
    return this.proj.corners.map((c) => [sx + c.x * size, sy + c.y * size]);
  }

  /** Quad of the side wall behind edge `e`, falling `drop` world units, or `null` if hidden. */
  private sideQuad(
    top: readonly [number, number][],
    e: number,
    drop: number,
    scale: number,
  ): [number, number][] | null {
    if (!this.proj.facing[e] || drop <= 1e-6) return null;
    const a = top[e];
    const b = top[(e + 1) % 6];
    if (!a || !b) return null;
    const d = drop * scale;
    return [a, b, [b[0], b[1] + d], [a[0], a[1] + d]];
  }

  pick(map: MapData, x: number, y: number): Tile | null {
    const prep = this.prepare(map, this.prepared?.map === map ? this.prepared.layer : 'moon');
    const order = this.orderFor(prep);
    const { scale, tilt } = this.view;
    const relief = reliefOf(tilt);
    const size = scale - (this.grid ? Math.max(0, scale * 0.04) : 0);
    // Nearest hex first: a raised hex hides the ones behind it.
    for (let k = order.length - 1; k >= 0; k--) {
      const i = order[k] ?? 0;
      const w = prep.world[i];
      const tile = map.tiles[i];
      if (!w || !tile) continue;
      const h = (prep.heights[i] ?? 0) * relief;
      const [sx, sy] = this.proj.toScreen(w.x, w.y, h);
      const reach = scale * 1.1;
      if (Math.abs(x - sx) > reach || y < sy - reach || y > sy + reach + (h + SKIRT_DEPTH) * scale)
        continue;
      const top = this.topPolygon(sx, sy, size);
      if (inPolygon(x, y, top)) return tile;
      for (let e = 0; e < 6; e++) {
        const nb = prep.neighbours[i * 6 + e] ?? -1;
        const hn = nb < 0 ? -SKIRT_DEPTH * relief : (prep.heights[nb] ?? 0) * relief;
        const quad = this.sideQuad(top, e, h - hn, scale);
        if (quad && inPolygon(x, y, quad)) return tile;
      }
    }
    return null;
  }

  /** Screen position of the top centre of hex `(q, r)`. */
  private topCentre(prep: Prepared, q: number, r: number): [number, number] {
    const w = hexToWorld(q, r);
    const i = indexOf(prep.map.radius, q, r);
    const h = (prep.heights[i] ?? 0) * reliefOf(this.view.tilt);
    return this.proj.toScreen(w.x, w.y, h);
  }

  draw(scene: Scene): void {
    const ctx = this.ctx;
    if (!ctx) return;
    const { map, hover, overlay } = scene;
    const layer: SurfaceLayerKey = scene.layer ?? 'moon';
    const isMars = layer === 'mars';
    const isTitan = layer === 'titan';
    const isCeres = layer === 'ceres';
    const isEuropa = layer === 'europa';
    const isPluto = layer === 'pluto';
    const prep = this.prepare(map, layer);
    const order = this.orderFor(prep);
    const { scale, tilt } = this.view;
    const relief = reliefOf(tilt);
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.fillStyle = isMars
      ? MARS_BACKGROUND
      : isTitan
        ? TITAN_BACKGROUND
        : isCeres
          ? CERES_BACKGROUND
          : isEuropa
            ? EUROPA_BACKGROUND
            : BACKGROUND;
    ctx.fillRect(0, 0, this.width, this.height);

    const margin = scale * 1.2;
    const detail = scale >= MIN_SCALE_FOR_DETAIL;
    const textureStrength = Math.min(1, (scale - MIN_SCALE_FOR_DETAIL) / 9);
    const atlas =
      scene.terrainTextures && !isPluto && textureStrength > 0
        ? isMars
          ? (this.marsAtlas ??= this.loadAtlas(marsAtlasUrl))
          : isTitan
            ? (this.titanAtlas ??= this.loadAtlas(titanAtlasUrl))
            : isCeres || isEuropa || isPluto
              ? undefined
              : (this.terrainAtlas ??= this.loadAtlas(terrainAtlasUrl))
        : undefined;
    const inset = this.grid ? Math.max(0, scale * 0.04) : 0;
    const size = scale - inset;

    const structuresAt = new Map<number, StructureMark[]>();
    for (const m of overlay?.structures ?? []) {
      const i = indexOf(map.radius, m.q, m.r);
      const list = structuresAt.get(i);
      if (list) list.push(m);
      else structuresAt.set(i, [m]);
    }
    const materials =
      detail && structuresAt.size
        ? (this.buildingAtlas ??= this.loadAtlas(buildingAtlasUrl))
        : undefined;
    const shadows = relief > 0 ? this.shadowsByHex(prep, structuresAt) : undefined;

    const markers: { i: number; sx: number; sy: number }[] = [];
    for (const i of order) {
      const tile = map.tiles[i];
      const w = prep.world[i];
      if (!tile || !w) continue;
      const h = (prep.heights[i] ?? 0) * relief;
      const [sx, sy] = this.proj.toScreen(w.x, w.y, h);
      // Walls hang below the top, so a hex above the screen can still show its wall.
      if (
        sx < -margin ||
        sx > this.width + margin ||
        sy < -margin - (h + SKIRT_DEPTH + 1.4) * scale ||
        sy > this.height + margin
      ) {
        continue;
      }
      const top = this.topPolygon(sx, sy, size);
      const rgbBase = prep.base[i] ?? [136, 136, 136];
      const delta = elevationShade(tile.elevation) + Math.round((prep.slope[i] ?? 0) * relief);
      const unknown = !tile.known;

      // Side walls first, then the top.
      if (relief > 0.02) {
        for (let e = 0; e < 6; e++) {
          const nb = prep.neighbours[i * 6 + e] ?? -1;
          const hn = nb < 0 ? -SKIRT_DEPTH * relief : (prep.heights[nb] ?? 0) * relief;
          const quad = this.sideQuad(top, e, h - hn, scale);
          if (!quad) continue;
          this.polygon(ctx, quad);
          ctx.fillStyle = unknown
            ? isMars
              ? '#140a08'
              : isTitan
                ? '#160d06'
                : isCeres
                  ? '#0c0d12'
                  : isEuropa
                    ? '#08101a'
                    : '#090b13'
            : rgb(rgbBase, delta, sideShade(e));
          ctx.fill();
        }
      }
      this.polygon(ctx, top);
      ctx.fillStyle = unknown
        ? isMars
          ? MARS_UNKNOWN_FILL
          : isTitan
            ? TITAN_UNKNOWN_FILL
            : isCeres
              ? CERES_UNKNOWN_FILL
              : isEuropa
                ? EUROPA_UNKNOWN_FILL
                : UNKNOWN_FILL
        : rgb(rgbBase, delta);
      ctx.fill();
      if (!this.grid) {
        // Hides the hairline seams between neighbouring fills.
        ctx.strokeStyle = ctx.fillStyle;
        ctx.lineWidth = 1;
        ctx.stroke();
      }
      if (!unknown) {
        if (atlas?.naturalWidth) this.textureTop(ctx, atlas, tile, sx, sy, size, textureStrength);
        if (tile.terrain === Terrain.HydrocarbonSea && detail) {
          this.hexPath(ctx, sx, sy, size * 0.65);
          ctx.strokeStyle = 'rgba(130, 198, 224, 0.35)';
          ctx.lineWidth = Math.max(1, scale * 0.08);
          ctx.stroke();
        }
        if (tile.terrain === Terrain.NitrogenGlacier && detail) {
          ctx.beginPath();
          for (const offset of [-0.12, 0.06, 0.23]) {
            ctx.moveTo(sx - size * 0.5, sy + size * offset);
            ctx.lineTo(sx + size * 0.46, sy + size * (offset - 0.17));
          }
          ctx.strokeStyle = '#6e505995';
          ctx.lineWidth = Math.max(1, scale * 0.06);
          ctx.stroke();
        }
        if (tile.terrain === Terrain.ChaosIce && detail) {
          ctx.save();
          ctx.strokeStyle = 'rgba(162, 102, 74, 0.45)';
          ctx.lineWidth = Math.max(1, scale * 0.07);
          ctx.beginPath();
          ctx.moveTo(sx - size * 0.48, sy - size * 0.16);
          ctx.lineTo(sx + size * 0.32, sy + size * 0.22);
          ctx.moveTo(sx - size * 0.18, sy + size * 0.36);
          ctx.lineTo(sx + size * 0.44, sy - size * 0.22);
          ctx.stroke();
          ctx.restore();
        }
        for (const { path, origin, opacity } of shadows?.get(i) ?? []) {
          const [x, y] = this.proj.toScreen(origin.x, origin.y, h);
          this.paintShadow(ctx, path, x, y, opacity * relief);
        }
        if (detail && relief > 0 && tile.deposit && !structuresAt.has(i)) {
          const path = this.buildingShadow(depositModel(tile.deposit.kind), 0);
          this.paintShadow(ctx, path, sx, sy, 0.28 * relief);
        }
        if (tile.light === Light.PermanentShadow) this.hatch(ctx, sx, sy, size, detail);
        if (tile.light === Light.EternalLight) {
          this.hexPath(ctx, sx, sy, size * 0.72);
          ctx.strokeStyle = '#ffe066';
          ctx.lineWidth = Math.max(1, scale * 0.1);
          ctx.stroke();
        }
        if (tile.light === Light.DimSolar && detail) {
          ctx.save();
          this.hexPath(ctx, sx, sy, size * 0.72);
          ctx.setLineDash([Math.max(2, scale * 0.14), Math.max(2, scale * 0.18)]);
          ctx.strokeStyle = 'rgba(170, 185, 210, 0.36)';
          ctx.lineWidth = Math.max(0.8, scale * 0.06);
          ctx.stroke();
          ctx.restore();
        }
        if (overlay && overlay.visible[i] === false) {
          // Explored but out of sight: veiled, so it reads as "remembered" without relying on colour only
          // (structures of others are not drawn there at all).
          this.polygon(ctx, top);
          ctx.fillStyle = 'rgba(7,9,15,0.5)';
          ctx.fill();
        }
      }
      if (tile.deposit || overlay?.highlights.has(i) || structuresAt.has(i)) {
        markers.push({ i, sx, sy });
      }
    }

    // Second pass, nearest last: what the player acts on must never hide behind a raised hex in
    // front (an ice deposit on a crater floor, a building, a valid build site).
    for (const { i, sx, sy } of markers) {
      const tile = map.tiles[i];
      if (!tile) continue;
      const structures = structuresAt.get(i) ?? [];
      if (overlay?.highlights.has(i)) this.highlight(ctx, sx, sy, scale);
      for (const m of structures) {
        this.structure(
          ctx,
          sx,
          sy,
          scale,
          m,
          relief,
          layer,
          materials?.naturalWidth ? materials : undefined,
        );
      }
      if (tile.known && tile.deposit) {
        const occupied = structures.length > 0;
        ctx.globalAlpha = overlay?.visible[i] === false ? 0.5 : 1;
        this.mesh(
          ctx,
          sx + (occupied ? scale * 0.55 : 0),
          sy + (occupied ? scale * 0.26 : 0),
          Math.max(5, occupied ? scale * 0.65 : scale),
          relief,
          depositModel(tile.deposit.kind),
          tile,
        );
        ctx.globalAlpha = 1;
      }
    }

    if (isMars && scene.dustLevel && scene.dustLevel !== 'clear') {
      this.drawDustStorm(ctx, scene.dustLevel);
    }
    if (isTitan) {
      this.drawTitanWeather(ctx, scene.titanWeather ?? 'haze');
    }
    if (isCeres && scene.ceresHazard && scene.ceresHazard !== 'calm') {
      this.drawCeresHazard(ctx, scene.ceresHazard);
    }
    if (isPluto && scene.plutoFreeze) {
      ctx.fillStyle = 'rgba(217, 198, 243, 0.13)';
      ctx.fillRect(0, 0, this.width, this.height);
    }
    if (isEuropa && scene.europaCycle && scene.europaCycle !== 'quiet_tide') {
      this.drawEuropaCycle(ctx, scene.europaCycle);
    }

    if (overlay) {
      for (const ping of overlay.pings ?? []) {
        const [sx, sy] = this.topCentre(prep, ping.q, ping.r);
        ctx.strokeStyle = ownerColor(ping.owner);
        ctx.lineWidth = Math.max(2, scale * 0.12);
        for (const k of [1, 1.7, 2.4]) {
          this.hexPath(ctx, sx, sy, scale * k);
          ctx.stroke();
        }
      }
      if (overlay.selected) {
        const [sx, sy] = this.topCentre(prep, overlay.selected.q, overlay.selected.r);
        this.hexPath(ctx, sx, sy, scale);
        ctx.strokeStyle = '#ffe066';
        ctx.lineWidth = Math.max(2.5, scale * 0.16);
        ctx.stroke();
      }
    }

    for (const s of overlay ? [] : map.starts) {
      const [sx, sy] = this.topCentre(prep, s.q, s.r);
      this.startMarker(ctx, sx, sy, scale, s.player);
    }

    if (hover) {
      const [sx, sy] = this.topCentre(prep, hover.q, hover.r);
      this.hexPath(ctx, sx, sy, scale);
      ctx.strokeStyle = '#ffffff';
      ctx.lineWidth = 2;
      ctx.stroke();
    }
  }

  private drawDustStorm(
    ctx: CanvasRenderingContext2D,
    level: Exclude<DustLevelKey, 'clear'>,
  ): void {
    const global = level === 'global';
    const veil = ctx.createLinearGradient(0, 0, this.width * 0.17, this.height);
    veil.addColorStop(0, global ? '#c8875a55' : '#cb88552b');
    for (const centre of [0.2, 0.48, 0.75]) {
      veil.addColorStop(centre - 0.12, global ? '#ab613b30' : '#ab613b08');
      veil.addColorStop(centre, global ? '#e0a67259' : '#e0a6722b');
      veil.addColorStop(centre + 0.09, global ? '#a4542d38' : '#a4542d0b');
    }
    veil.addColorStop(1, global ? '#b1784e45' : '#b1784e12');
    ctx.fillStyle = veil;
    ctx.fillRect(0, 0, this.width, this.height);
  }

  private drawTitanWeather(ctx: CanvasRenderingContext2D, weather: TitanWeatherKey): void {
    const squall = weather === 'cryo_squall';
    const rain = weather === 'methane_rain';
    // Persistent golden organic haze; thicker streaks when methane rain or cryogenic squall hits.
    const haze = ctx.createLinearGradient(0, 0, this.width, this.height);
    haze.addColorStop(0, squall ? '#c97b2c44' : rain ? '#c9883b28' : '#d6974514');
    haze.addColorStop(0.5, squall ? '#8a4c1e38' : '#b8763010');
    haze.addColorStop(1, squall ? '#5b392848' : rain ? '#91602c22' : '#9c672c14');
    ctx.fillStyle = haze;
    ctx.fillRect(0, 0, this.width, this.height);
    if (!rain && !squall) return;
    ctx.save();
    ctx.strokeStyle = squall ? 'rgba(220, 235, 250, 0.28)' : 'rgba(232, 192, 128, 0.22)';
    ctx.lineWidth = squall ? 1.5 : 1;
    const step = squall ? 56 : 84;
    ctx.beginPath();
    for (let x = -this.height; x < this.width + this.height; x += step) {
      ctx.moveTo(x, 0);
      ctx.lineTo(x + (squall ? 140 : 75), this.height);
    }
    ctx.stroke();
    ctx.restore();
  }

  private drawEuropaCycle(
    ctx: CanvasRenderingContext2D,
    cycle: Exclude<EuropaCycleKey, 'quiet_tide'>,
  ): void {
    const storm = cycle === 'radiation_storm';
    const veil = ctx.createLinearGradient(0, 0, this.width, this.height);
    veil.addColorStop(0, storm ? 'rgba(130, 210, 255, 0.16)' : 'rgba(90, 195, 220, 0.10)');
    veil.addColorStop(0.5, storm ? 'rgba(190, 110, 255, 0.10)' : 'rgba(120, 220, 235, 0.05)');
    veil.addColorStop(1, storm ? 'rgba(90, 175, 245, 0.14)' : 'rgba(70, 165, 200, 0.09)');
    ctx.fillStyle = veil;
    ctx.fillRect(0, 0, this.width, this.height);
    ctx.save();
    ctx.strokeStyle = storm ? 'rgba(170, 228, 255, 0.30)' : 'rgba(155, 235, 245, 0.18)';
    ctx.lineWidth = storm ? 1.5 : 1;
    const step = storm ? 60 : 96;
    ctx.beginPath();
    for (let x = -this.height; x < this.width + this.height; x += step) {
      ctx.moveTo(x, 0);
      ctx.lineTo(x + (storm ? 110 : 45), this.height);
    }
    ctx.stroke();
    ctx.restore();
  }

  private drawCeresHazard(
    ctx: CanvasRenderingContext2D,
    hazard: Exclude<CeresHazardKey, 'calm'>,
  ): void {
    const debris = hazard === 'belt_debris_shower';
    const veil = ctx.createLinearGradient(0, 0, this.width, this.height);
    veil.addColorStop(0, debris ? 'rgba(180, 195, 220, 0.14)' : 'rgba(195, 225, 240, 0.12)');
    veil.addColorStop(1, debris ? 'rgba(95, 110, 138, 0.10)' : 'rgba(150, 190, 215, 0.08)');
    ctx.fillStyle = veil;
    ctx.fillRect(0, 0, this.width, this.height);
    ctx.save();
    ctx.strokeStyle = debris ? 'rgba(235, 240, 255, 0.30)' : 'rgba(200, 232, 248, 0.22)';
    ctx.lineWidth = debris ? 1.5 : 1;
    const step = debris ? 68 : 92;
    ctx.beginPath();
    for (let x = -this.height; x < this.width + this.height; x += step) {
      ctx.moveTo(x, 0);
      ctx.lineTo(x + (debris ? 130 : 40), this.height);
    }
    ctx.stroke();
    ctx.restore();
  }

  dispose(): void {
    this.canvas?.remove();
    this.canvas = undefined;
    this.ctx = undefined;
    this.invalidate = undefined;
    this.prepared = undefined;
  }

  /** Request the atlas only when it can be drawn. The base fill covers loading and errors. */
  private loadAtlas(url: string): HTMLImageElement {
    const atlas = new Image();
    atlas.onload = () => this.invalidate?.();
    atlas.src = url;
    return atlas;
  }

  private shadowsByHex(prep: Prepared, structures: ReadonlyMap<number, StructureMark[]>) {
    const receivers = new Map<number, { path: Path2D; origin: Point; opacity: number }[]>();
    const { tiles, radius } = prep.map;
    for (const [index, marks] of structures) {
      const tile = tiles[index];
      const origin = prep.world[index];
      if (!tile?.known || !origin) continue;
      const height = prep.heights[index] ?? 0;
      for (const mark of marks) {
        const model = buildingModel(mark.kind, prep.layer);
        if (!model || mark.ghost) continue;
        const modelHeight = Math.max(...model.flatMap((face) => face.vertices.map((v) => v[2])));
        // A hex and a building can overlap even when their centres are almost two radii apart.
        const padding = 1.85;
        const reach = (modelHeight + height + MAX_HEIGHT) / BUILDING_SUN_HEIGHT;
        const range = Math.ceil((reach + padding) / 1.5);
        for (let dr = -range; dr <= range; dr++) {
          for (let dq = -range; dq <= range; dq++) {
            const target = indexOf(radius, tile.q + dq, tile.r + dr);
            const centre = prep.world[target];
            if (!tiles[target]?.known || !centre) continue;
            const rise = (prep.heights[target] ?? 0) - height;
            if (rise >= modelHeight) continue;
            const dx = centre.x - origin.x;
            const dy = centre.y - origin.y;
            const along = -dx * SUN.x - dy * SUN.y;
            if (
              Math.abs(dx * SUN.y - dy * SUN.x) > padding ||
              along < -padding ||
              along > (modelHeight - rise) / BUILDING_SUN_HEIGHT + padding
            )
              continue;
            const entry = {
              path: this.buildingShadow(model, rise),
              origin,
              opacity: mark.building ? 0.18 : 0.38,
            };
            const list = receivers.get(target);
            if (list) list.push(entry);
            else receivers.set(target, [entry]);
          }
        }
      }
    }
    return receivers;
  }

  /** Project only the portions above the receiving surface, so uphill shadows cannot travel backwards. */
  private buildingShadow(model: readonly Face[], rise: number): Path2D {
    const planes = this.buildingShadows.get(model) ?? new Map<number, Path2D>();
    const key = Math.round(rise * 1000);
    let shadow = planes.get(key);
    if (!shadow) {
      shadow = new Path2D();
      for (const { vertices } of model) {
        const ground: Point[] = [];
        const project = (x: number, y: number, z: number) => {
          const distance = (z - rise) / BUILDING_SUN_HEIGHT;
          ground.push({ x: x - SUN.x * distance, y: y - SUN.y * distance });
        };
        let previous = vertices.at(-1);
        for (const vertex of vertices) {
          if (previous && previous[2] < rise !== vertex[2] < rise) {
            const t = (rise - previous[2]) / (vertex[2] - previous[2]);
            project(
              previous[0] + (vertex[0] - previous[0]) * t,
              previous[1] + (vertex[1] - previous[1]) * t,
              rise,
            );
          }
          if (vertex[2] >= rise) project(...vertex);
          previous = vertex;
        }
        if (ground.length < 3) continue;
        // Give every projected face the same winding so overlaps fill as one shadow.
        let area = 0;
        for (let i = 0, j = ground.length - 1; i < ground.length; j = i++) {
          const a = ground[j];
          const b = ground[i];
          if (a && b) area += a.x * b.y - a.y * b.x;
        }
        if (Math.abs(area) < 1e-8) continue;
        if (area < 0) ground.reverse();
        for (const [i, point] of ground.entries()) {
          if (i === 0) shadow.moveTo(point.x, point.y);
          else shadow.lineTo(point.x, point.y);
        }
        shadow.closePath();
      }
      planes.set(key, shadow);
      this.buildingShadows.set(model, planes);
    }
    return shadow;
  }

  private paintShadow(
    ctx: CanvasRenderingContext2D,
    path: Path2D,
    x: number,
    y: number,
    opacity: number,
  ): void {
    ctx.save();
    ctx.clip();
    const { x: right, y: down } = this.proj.rotate(this.view.scale, 0);
    const tilt = this.view.tilt;
    ctx.transform(right, down * tilt, -down, right * tilt, x, y);
    ctx.fillStyle = `rgba(5, 8, 13, ${opacity})`;
    ctx.fill(path);
    ctx.restore();
  }

  /** Blend material detail into the lit top face, using the current hex path as a clip. */
  private textureTop(
    ctx: CanvasRenderingContext2D,
    atlas: HTMLImageElement,
    tile: Tile,
    x: number,
    y: number,
    size: number,
    strength: number,
  ): void {
    const hash = Math.imul(tile.q, 0x9e3779b1) ^ Math.imul(tile.r, 0x85ebca77);
    const sourceX = (tile.terrain % 3) * ATLAS_CELL + 4 + (hash & 31);
    const sourceY = Math.floor(tile.terrain / 3) * ATLAS_CELL + 4 + ((hash >>> 8) & 31);
    const { x: cos, y: sin } = this.proj.rotate(1, 0);
    const vertical = size * this.view.tilt;
    ctx.save();
    ctx.clip();
    ctx.transform(size * cos, vertical * sin, -size * sin, vertical * cos, x, y);
    ctx.globalCompositeOperation = 'soft-light';
    ctx.globalAlpha = strength;
    ctx.drawImage(atlas, sourceX, sourceY, ATLAS_SAMPLE, ATLAS_SAMPLE, -1, -1, 2, 2);
    ctx.restore();
  }

  private polygon(
    ctx: CanvasRenderingContext2D,
    pts: readonly (readonly [number, number])[],
  ): void {
    ctx.beginPath();
    pts.forEach(([px, py], i) => {
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    });
    ctx.closePath();
  }

  private hexPath(ctx: CanvasRenderingContext2D, x: number, y: number, size: number): void {
    ctx.beginPath();
    this.proj.corners.forEach((c, i) => {
      const px = x + c.x * size;
      const py = y + c.y * size;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    });
    ctx.closePath();
  }

  /** Diagonal hatching clipped to the hex: marks permanent shadow without relying on colour. */
  private hatch(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    size: number,
    detail: boolean,
  ): void {
    ctx.save();
    this.hexPath(ctx, x, y, size);
    ctx.clip();
    ctx.strokeStyle = 'rgba(190,210,255,0.45)';
    ctx.lineWidth = 1;
    const step = detail ? Math.max(4, size * 0.3) : Math.max(3, size * 0.6);
    ctx.beginPath();
    for (let d = -size * 2; d <= size * 2; d += step) {
      ctx.moveTo(x - size + d, y + size);
      ctx.lineTo(x + size + d, y - size);
    }
    ctx.stroke();
    ctx.restore();
  }

  /** Dashed ring plus a faint fill: a hex where the selected building may go. */
  private highlight(ctx: CanvasRenderingContext2D, x: number, y: number, scale: number): void {
    this.hexPath(ctx, x, y, scale * 0.86);
    ctx.fillStyle = 'rgba(255,255,255,0.14)';
    ctx.fill();
    ctx.setLineDash([Math.max(2, scale * 0.25), Math.max(2, scale * 0.2)]);
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = Math.max(1.5, scale * 0.1);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  private mesh(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    scale: number,
    relief: number,
    model: readonly Face[],
    coord: Pick<Tile, 'q' | 'r'>,
    materials?: HTMLImageElement,
    unfinished = false,
  ): number {
    const project = ([vx, vy, vz]: Face['vertices'][number]): [number, number] => {
      const rotated = this.proj.rotate(vx, vy);
      return [x + rotated.x * scale, y + (rotated.y * this.view.tilt - vz * relief) * scale];
    };
    const faces = model.map((face) => ({
      face,
      depth:
        face.vertices.reduce((sum, [vx, vy, vz]) => {
          return sum + this.proj.rotate(vx, vy).y * relief + vz * this.view.tilt;
        }, 0) / face.vertices.length,
    }));
    faces.sort((a, b) => a.depth - b.depth);
    let roofY = y;
    ctx.save();
    if (unfinished) ctx.setLineDash([Math.max(2, scale * 0.15), Math.max(2, scale * 0.1)]);
    for (const { face } of faces) {
      const [a, b, c] = [
        project(face.mapping[0]),
        project(face.mapping[1]),
        project(face.mapping[2]),
      ] as const;
      const [ux, uy, vx, vy] = [b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]];
      if (ux * vy - uy * vx <= 0.01) continue;
      const points = face.vertices.map(project);
      for (const [, py] of points) roofY = Math.min(py, roofY);
      this.polygon(ctx, points);
      ctx.fillStyle = face.color;
      ctx.fill();
      if (materials) {
        ctx.save();
        ctx.clip();
        ctx.transform(ux, uy, vx, vy, a[0], a[1]);
        ctx.globalCompositeOperation = 'soft-light';
        const cell = materials.naturalWidth / 2;
        const tx = (face.material % 2) * cell + 1;
        const ty = Math.floor(face.material / 2) * cell + 1;
        // Choose a stable swatch crop in model space. Photovoltaic cells retain the full grid.
        const [ox, oy, oz] = face.mapping[0];
        const hash =
          Math.imul(coord.q + Math.round(ox * 97), 0x9e3779b1) ^
          Math.imul(coord.r + Math.round(oy * 97 + oz * 173), 0x85ebca77);
        const variation = face.material === SILICON ? 0 : cell * 0.32;
        const span = cell - 2 - variation;
        ctx.globalAlpha *= 0.75 + (hash & 7) * 0.035;
        ctx.drawImage(
          materials,
          tx + (variation * ((hash >>> 5) & 15)) / 15,
          ty + (variation * ((hash >>> 9) & 15)) / 15,
          span,
          span,
          0,
          0,
          1,
          1,
        );
        ctx.restore();
      }
      ctx.strokeStyle = 'rgba(23, 30, 35, 0.42)';
      ctx.lineWidth = unfinished ? 0.9 : 0.45;
      ctx.stroke();
    }
    ctx.restore();
    return roofY;
  }

  /** A model or a silhouette, with the owner and construction state drawn above the terrain. */
  private structure(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    scale: number,
    m: StructureMark,
    relief: number,
    layer: SurfaceLayerKey,
    materials?: HTMLImageElement,
  ): void {
    const color = ownerColor(m.owner);
    const model = buildingModel(m.kind, layer);
    if (model && !m.ghost) {
      ctx.save();
      ctx.globalAlpha = m.building ? 0.55 : 1;
      const roofY = this.mesh(ctx, x, y, scale, relief, model, m, materials, m.building);
      ctx.restore();
      const markerRadius = Math.max(3, scale * 0.13);
      const markerY = roofY - markerRadius - 2;
      ctx.beginPath();
      ctx.arc(x, markerY, markerRadius, 0, Math.PI * 2);
      ctx.fillStyle = color;
      ctx.fill();
      ctx.strokeStyle = '#0b0e16';
      ctx.lineWidth = 1;
      ctx.stroke();
      if (m.kind === 'base' && scale >= 12) {
        ctx.fillStyle = '#fff';
        ctx.font = `700 ${Math.max(8, Math.round(scale * 0.2))}px system-ui, sans-serif`;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(m.owner === 250 ? 'ASI' : String(m.owner + 1), x, markerY);
      }
      return;
    }
    const poly = shapeOf(m.kind);
    const size = scale * (m.kind === 'base' ? 0.66 : 0.58);
    if (relief > 0.05) {
      // In the oblique view the silhouette stands on the hex: a soft shadow on the ground, cast away from the Sun.
      const away = this.proj.rotate(-SUN.x, -SUN.y);
      ctx.beginPath();
      ctx.ellipse(
        x + away.x * size * 0.5 * relief,
        y + away.y * size * 0.5 * relief * this.view.tilt,
        size * 0.95,
        size * 0.95 * this.view.tilt * 0.7,
        0,
        0,
        Math.PI * 2,
      );
      ctx.fillStyle = `rgba(0,0,0,${(0.4 * relief).toFixed(2)})`;
      ctx.fill();
    }
    y -= relief * size * 0.85;
    ctx.save();
    ctx.beginPath();
    if (poly) {
      poly.forEach(([px, py], i) => {
        if (i === 0) ctx.moveTo(x + px * size, y + py * size);
        else ctx.lineTo(x + px * size, y + py * size);
      });
      ctx.closePath();
    } else {
      ctx.arc(x, y, size, 0, Math.PI * 2);
    }
    ctx.globalAlpha = m.building && !m.ghost ? 0.55 : 1;
    if (!m.ghost) {
      ctx.fillStyle = color;
      ctx.fill();
    }
    ctx.globalAlpha = 1;
    ctx.strokeStyle = m.ghost ? color : '#0b0e16';
    ctx.lineWidth = Math.max(1.5, scale * 0.12);
    if (m.building || m.ghost)
      ctx.setLineDash([Math.max(2, scale * 0.2), Math.max(2, scale * 0.16)]);
    ctx.stroke();
    ctx.restore();
    if (m.kind === 'base' && scale >= 7) {
      ctx.fillStyle = m.owner === 250 ? '#fff' : '#0b0e16';
      ctx.font = `700 ${Math.round(size * (m.owner === 250 ? 0.7 : 1.1))}px system-ui, sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(m.owner === 250 ? 'ASI' : String(m.owner + 1), x, y + size * 0.06);
    }
  }

  private startMarker(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    scale: number,
    player: number,
  ): void {
    const radius = scale * 0.62;
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, Math.PI * 2);
    ctx.fillStyle = ownerColor(player);
    ctx.fill();
    ctx.strokeStyle = '#0b0e16';
    ctx.lineWidth = Math.max(1.5, scale * 0.12);
    ctx.stroke();
    if (scale >= 7) {
      ctx.fillStyle = player === 250 ? '#fff' : '#0b0e16';
      ctx.font = `700 ${Math.round(radius * (player === 250 ? 0.72 : 1.15))}px system-ui, sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      // Numbers are formatted by `Intl` elsewhere for text; a bare digit needs no locale.
      ctx.fillText(player === 250 ? 'ASI' : String(player + 1), x, y + radius * 0.06);
    }
  }
}
