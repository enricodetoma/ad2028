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
import { DepositKind, Light, Terrain, indexOf, type MapData, type Tile } from './core';
import { discBounds, hexToWorld, type Point } from './hexmath';
import { shapeOf } from './building-shapes';
import {
  EDGE_NEIGHBOURS,
  PERSPECTIVE_TILT,
  Projection,
  relief as reliefOf,
  type Camera,
} from './projection';
import { SKIRT_DEPTH, SUN, elevationHeight, sideShade, slopeBrightness } from './relief';
import type { MapRenderer, Scene, StructureMark, ViewState } from './renderer';

const TERRAIN_FILL: Record<Terrain, [number, number, number]> = {
  [Terrain.Plain]: [132, 134, 142],
  [Terrain.Highland]: [166, 160, 148],
  [Terrain.CraterFloor]: [58, 63, 78],
  [Terrain.CraterRim]: [108, 104, 104],
  [Terrain.Peak]: [214, 210, 200],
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

const BACKGROUND = '#07090f';
const UNKNOWN_FILL = '#0d1019';
const MIN_SCALE_FOR_DETAIL = 9;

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

  mount(container: HTMLElement): HTMLElement {
    const canvas = document.createElement('canvas');
    canvas.style.display = 'block';
    canvas.style.touchAction = 'none';
    container.appendChild(canvas);
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d') ?? undefined;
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

  private prepare(map: MapData): Prepared {
    if (this.prepared?.map === map) return this.prepared;
    const n = map.tiles.length;
    const heights = new Float64Array(n);
    const base: Rgb[] = [];
    const slope = new Int8Array(n);
    const neighbours = new Int32Array(n * 6);
    const world: Point[] = [];
    for (const [i, t] of map.tiles.entries()) {
      heights[i] = elevationHeight(t.elevation, t.known);
      base.push(TERRAIN_FILL[t.terrain]);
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
    this.prepared = { map, heights, base, slope, neighbours, world, order: [], orderAngle: NaN };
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
    const prep = this.prepare(map);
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
    const prep = this.prepare(map);
    const order = this.orderFor(prep);
    const { scale, tilt } = this.view;
    const relief = reliefOf(tilt);
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.fillStyle = BACKGROUND;
    ctx.fillRect(0, 0, this.width, this.height);

    const margin = scale * 1.2;
    const detail = scale >= MIN_SCALE_FOR_DETAIL;
    const inset = this.grid ? Math.max(0, scale * 0.04) : 0;
    const size = scale - inset;

    const structuresAt = new Map<number, StructureMark[]>();
    for (const m of overlay?.structures ?? []) {
      const i = indexOf(map.radius, m.q, m.r);
      const list = structuresAt.get(i);
      if (list) list.push(m);
      else structuresAt.set(i, [m]);
    }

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
          ctx.fillStyle = unknown ? '#090b13' : rgb(rgbBase, delta, sideShade(e));
          ctx.fill();
        }
      }
      this.polygon(ctx, top);
      ctx.fillStyle = unknown ? UNKNOWN_FILL : rgb(rgbBase, delta);
      ctx.fill();
      if (!this.grid) {
        // Hides the hairline seams between neighbouring fills.
        ctx.strokeStyle = ctx.fillStyle;
        ctx.lineWidth = 1;
        ctx.stroke();
      }
      if (!unknown) {
        if (tile.light === Light.PermanentShadow) this.hatch(ctx, sx, sy, size, detail);
        if (tile.light === Light.EternalLight) {
          this.hexPath(ctx, sx, sy, size * 0.72);
          ctx.strokeStyle = '#ffe066';
          ctx.lineWidth = Math.max(1, scale * 0.1);
          ctx.stroke();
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
      if (tile.deposit) {
        ctx.globalAlpha = overlay && overlay.visible[i] === false ? 0.5 : 1;
        this.deposit(ctx, sx, sy, scale, tile.deposit.kind);
        ctx.globalAlpha = 1;
      }
      if (overlay?.highlights.has(i)) this.highlight(ctx, sx, sy, scale);
      for (const m of structuresAt.get(i) ?? []) this.structure(ctx, sx, sy, scale, m, relief);
    }

    if (overlay) {
      for (const ping of overlay.pings ?? []) {
        const [sx, sy] = this.topCentre(prep, ping.q, ping.r);
        ctx.strokeStyle = PLAYER_COLORS[ping.owner % PLAYER_COLORS.length] ?? '#fff';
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

  dispose(): void {
    this.canvas?.remove();
    this.canvas = undefined;
    this.ctx = undefined;
    this.prepared = undefined;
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

  private deposit(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    scale: number,
    kind: DepositKind,
  ): void {
    const s = scale * 0.34;
    ctx.save();
    // Deposits lie on the ground: squashed with the view, like the hex itself.
    ctx.translate(x, y);
    ctx.scale(1, Math.max(0.7, this.view.tilt));
    x = 0;
    y = 0;
    ctx.beginPath();
    if (kind === DepositKind.WaterIce) {
      // Diamond.
      ctx.moveTo(x, y - s * 1.2);
      ctx.lineTo(x + s, y);
      ctx.lineTo(x, y + s * 1.2);
      ctx.lineTo(x - s, y);
      ctx.fillStyle = '#74c0fc';
    } else if (kind === DepositKind.Helium3) {
      // Triangle.
      ctx.moveTo(x, y - s * 1.15);
      ctx.lineTo(x + s * 1.1, y + s * 0.85);
      ctx.lineTo(x - s * 1.1, y + s * 0.85);
      ctx.fillStyle = '#f783ac';
    } else {
      // Square.
      ctx.rect(x - s * 0.9, y - s * 0.9, s * 1.8, s * 1.8);
      ctx.fillStyle = '#ffa94d';
    }
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = '#0b0e16';
    ctx.lineWidth = Math.max(1, scale * 0.06);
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

  /** A structure: its own silhouette in the owner's colour; dashed when unfinished or only drafted. */
  private structure(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    scale: number,
    m: StructureMark,
    relief: number,
  ): void {
    const color = PLAYER_COLORS[m.owner % PLAYER_COLORS.length] ?? '#fff';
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
      ctx.fillStyle = '#0b0e16';
      ctx.font = `700 ${Math.round(size * 1.1)}px system-ui, sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(String(m.owner + 1), x, y + size * 0.06);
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
    ctx.fillStyle = PLAYER_COLORS[player % PLAYER_COLORS.length] ?? '#fff';
    ctx.fill();
    ctx.strokeStyle = '#0b0e16';
    ctx.lineWidth = Math.max(1.5, scale * 0.12);
    ctx.stroke();
    if (scale >= 7) {
      ctx.fillStyle = '#0b0e16';
      ctx.font = `700 ${Math.round(radius * 1.15)}px system-ui, sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      // Numbers are formatted by `Intl` elsewhere for text; a bare digit needs no locale.
      ctx.fillText(String(player + 1), x, y + radius * 0.06);
    }
  }
}
