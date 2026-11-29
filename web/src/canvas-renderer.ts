/**
 * Canvas 2D implementation of `MapRenderer` for the lunar surface.
 *
 * Meaning is never carried by colour alone (AGENTS.md §5): permanent shadow is hatched, eternal
 * light has a bright inner outline, and deposits use distinct shapes. Hexes are redrawn every frame
 * with off-screen culling; chunked per-zoom caching is a later optimisation if profiling asks for it.
 */
import { DepositKind, Light, Terrain, indexOf, type MapData, type Tile } from './core';
import { HEX_CORNERS, discBounds, hexToWorld, worldToHex } from './hexmath';
import type { MapRenderer, Scene, ViewState } from './renderer';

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
const MIN_SCALE_FOR_DETAIL = 9;

function shade([r, g, b]: [number, number, number], elevation: number): string {
  // Brighter on high ground, darker in depressions: ±28 for ±1000 m.
  const d = Math.max(-28, Math.min(28, Math.round(elevation * 0.028)));
  const c = (v: number) => Math.max(0, Math.min(255, v + d));
  return `rgb(${c(r)},${c(g)},${c(b)})`;
}

export class CanvasMapRenderer implements MapRenderer {
  private canvas: HTMLCanvasElement | undefined;
  private ctx: CanvasRenderingContext2D | undefined;
  private width = 0;
  private height = 0;
  private dpr = 1;
  private view: ViewState = { cx: 0, cy: 0, scale: 10 };
  private cachedMap: MapData | undefined;
  private fills: string[] = [];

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
    this.dpr = window.devicePixelRatio || 1;
    if (this.canvas) {
      this.canvas.width = Math.max(1, Math.round(width * this.dpr));
      this.canvas.height = Math.max(1, Math.round(height * this.dpr));
      this.canvas.style.width = `${width}px`;
      this.canvas.style.height = `${height}px`;
    }
  }

  setView(view: ViewState): void {
    this.view = view;
  }

  fit(map: MapData): ViewState {
    const { width, height } = discBounds(map.radius);
    const scale = Math.max(2, Math.min(this.width / width, this.height / height) * 0.96);
    return { cx: 0, cy: 0, scale };
  }

  private toScreen(wx: number, wy: number): [number, number] {
    const { cx, cy, scale } = this.view;
    return [(wx - cx) * scale + this.width / 2, (wy - cy) * scale + this.height / 2];
  }

  pick(map: MapData, x: number, y: number): Tile | null {
    const { cx, cy, scale } = this.view;
    const wx = (x - this.width / 2) / scale + cx;
    const wy = (y - this.height / 2) / scale + cy;
    const { q, r } = worldToHex(wx, wy);
    const i = indexOf(map.radius, q, r);
    return map.tiles[i] ?? null;
  }

  draw(scene: Scene): void {
    const ctx = this.ctx;
    if (!ctx) return;
    const { map, hover } = scene;
    if (this.cachedMap !== map) {
      this.fills = map.tiles.map((t) => shade(TERRAIN_FILL[t.terrain], t.elevation));
      this.cachedMap = map;
    }
    const { scale } = this.view;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.fillStyle = BACKGROUND;
    ctx.fillRect(0, 0, this.width, this.height);

    const margin = scale * 1.2;
    const detail = scale >= MIN_SCALE_FOR_DETAIL;
    const inset = Math.max(0, scale * 0.04);

    for (const [i, tile] of map.tiles.entries()) {
      const w = hexToWorld(tile.q, tile.r);
      const [sx, sy] = this.toScreen(w.x, w.y);
      if (sx < -margin || sy < -margin || sx > this.width + margin || sy > this.height + margin) {
        continue;
      }
      this.hexPath(ctx, sx, sy, scale - inset);
      ctx.fillStyle = this.fills[i] ?? '#888';
      ctx.fill();
      if (tile.light === Light.PermanentShadow) this.hatch(ctx, sx, sy, scale - inset, detail);
      if (tile.light === Light.EternalLight) {
        this.hexPath(ctx, sx, sy, (scale - inset) * 0.72);
        ctx.strokeStyle = '#ffe066';
        ctx.lineWidth = Math.max(1, scale * 0.1);
        ctx.stroke();
      }
      if (tile.deposit) this.deposit(ctx, sx, sy, scale, tile.deposit.kind);
    }

    for (const s of map.starts) {
      const w = hexToWorld(s.q, s.r);
      const [sx, sy] = this.toScreen(w.x, w.y);
      this.startMarker(ctx, sx, sy, scale, s.player);
    }

    if (hover) {
      const w = hexToWorld(hover.q, hover.r);
      const [sx, sy] = this.toScreen(w.x, w.y);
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
    this.cachedMap = undefined;
  }

  private hexPath(ctx: CanvasRenderingContext2D, x: number, y: number, size: number): void {
    ctx.beginPath();
    HEX_CORNERS.forEach((c, i) => {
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
