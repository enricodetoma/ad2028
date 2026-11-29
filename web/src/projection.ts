/**
 * Camera maths for the lunar map: a rotation about the view centre followed by a vertical squash
 * (`tilt`). `tilt = 1` is the flat top-down view; `PERSPECTIVE_TILT` is the default oblique view,
 * where elevation lifts a hex up the screen. Pure functions, no DOM, so the renderer, the pan/zoom
 * controller and the tests share one definition. Floating point is fine in the client.
 */
import { HEX_CORNERS, hexToWorld, type Axial, type Point } from './hexmath';

/** Vertical squash of the default oblique view. */
export const PERSPECTIVE_TILT = 0.58;
export const TOPDOWN_TILT = 1;
/** The view turns in steps of one hex side. */
export const ROTATION_STEP = Math.PI / 3;

export interface Camera {
  /** World point at the viewport centre. */
  cx: number;
  cy: number;
  /** CSS pixels per world unit (hex size). */
  scale: number;
  /** Rotation about the view centre, radians (positive = clockwise on screen). */
  angle: number;
  /** Vertical squash, `PERSPECTIVE_TILT`..1. */
  tilt: number;
}

/** 0 for the flat view, 1 for the full oblique view: how much elevation shows. */
export function relief(tilt: number): number {
  return Math.max(0, Math.min(1, (1 - tilt) / (1 - PERSPECTIVE_TILT)));
}

/** Axial offset of the neighbour behind each hex edge; edge `i` runs from corner `i` to `i + 1`. */
export const EDGE_NEIGHBOURS: readonly Axial[] = [
  { q: 1, r: -1 },
  { q: 1, r: 0 },
  { q: 0, r: 1 },
  { q: -1, r: 1 },
  { q: -1, r: 0 },
  { q: 0, r: -1 },
];

/** World angle (radians) of the outward normal of edge `i`. */
export function edgeNormalAngle(i: number): number {
  return (Math.PI / 180) * (60 * i - 60);
}

export class Projection {
  private readonly cos: number;
  private readonly sin: number;
  /** Unit hex corners in screen space (rotated, squashed). */
  readonly corners: readonly Point[];
  /** Which hex edges face the viewer, i.e. show their side wall when the neighbour is lower. */
  readonly facing: readonly boolean[];

  constructor(
    readonly camera: Camera,
    readonly width: number,
    readonly height: number,
  ) {
    this.cos = Math.cos(camera.angle);
    this.sin = Math.sin(camera.angle);
    this.corners = HEX_CORNERS.map((c) => ({
      x: c.x * this.cos - c.y * this.sin,
      y: (c.x * this.sin + c.y * this.cos) * camera.tilt,
    }));
    this.facing = Array.from({ length: 6 }, (_, i) => {
      const a = edgeNormalAngle(i);
      return Math.cos(a) * this.sin + Math.sin(a) * this.cos > 1e-6;
    });
  }

  /** Screen point of a world point lifted by `h` world units. */
  toScreen(wx: number, wy: number, h = 0): [number, number] {
    const { cx, cy, scale, tilt } = this.camera;
    const dx = wx - cx;
    const dy = wy - cy;
    const rx = dx * this.cos - dy * this.sin;
    const ry = dx * this.sin + dy * this.cos;
    return [rx * scale + this.width / 2, (ry * tilt - h) * scale + this.height / 2];
  }

  /** World point under a screen point, on the plane lifted by `h` (0 = the mean plain). */
  toWorld(sx: number, sy: number, h = 0): Point {
    const { cx, cy, scale, tilt } = this.camera;
    const rx = (sx - this.width / 2) / scale;
    const ry = ((sy - this.height / 2) / scale + h) / tilt;
    return { x: cx + rx * this.cos + ry * this.sin, y: cy - rx * this.sin + ry * this.cos };
  }

  /** Rotated coordinates of a world point relative to the view centre: larger `ry` is nearer. */
  depth(wx: number, wy: number): { rx: number; ry: number } {
    const dx = wx - this.camera.cx;
    const dy = wy - this.camera.cy;
    return { rx: dx * this.cos - dy * this.sin, ry: dx * this.sin + dy * this.cos };
  }

  /** Screen direction of a world vector (rotation only, no squash). */
  rotate(x: number, y: number): Point {
    return { x: x * this.cos - y * this.sin, y: x * this.sin + y * this.cos };
  }
}

/**
 * The camera centre that keeps world point `world` under screen point `(sx, sy)` at the given
 * scale, angle and tilt. Used for zoom around the cursor and for dragging.
 */
export function centerKeeping(
  world: Point,
  sx: number,
  sy: number,
  width: number,
  height: number,
  camera: Pick<Camera, 'scale' | 'angle' | 'tilt'>,
): { cx: number; cy: number } {
  const cos = Math.cos(camera.angle);
  const sin = Math.sin(camera.angle);
  const rx = (sx - width / 2) / camera.scale;
  const ry = (sy - height / 2) / (camera.scale * camera.tilt);
  return { cx: world.x - (rx * cos + ry * sin), cy: world.y - (-rx * sin + ry * cos) };
}

export type ArrowKey = 'left' | 'right' | 'up' | 'down';

/**
 * The axial offset one arrow key moves the keyboard cursor, relative to the *screen*: so the
 * keys still feel right after the view is rotated. At angle 0 this is the original mapping
 * (right = +q, up = (0, -1), shift+up = (+1, -1), down = (0, +1), shift+down = (-1, +1)).
 */
export function stepToward(angle: number, key: ArrowKey, shift: boolean): Axial {
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const dirs = EDGE_NEIGHBOURS.map((n) => {
    const w = hexToWorld(n.q, n.r);
    return { n, x: w.x * cos - w.y * sin, y: w.x * sin + w.y * cos };
  });
  const pick = (list: typeof dirs, by: (d: (typeof dirs)[number]) => number): Axial => {
    let best = list[0];
    for (const d of list) if (best === undefined || by(d) > by(best)) best = d;
    return best?.n ?? { q: 0, r: 0 };
  };
  if (key === 'right') return pick(dirs, (d) => d.x);
  if (key === 'left') return pick(dirs, (d) => -d.x);
  // Up / down: the two neighbours that point most upwards (or downwards), then left or right.
  const sign = key === 'up' ? -1 : 1;
  const two = [...dirs].sort((a, b) => sign * (b.y - a.y)).slice(0, 2);
  // Plain up = the left one, shift+up = the right one; plain down = the right one, shift+down = left.
  const wantRight = key === 'up' ? shift : !shift;
  return pick(two, (d) => (wantRight ? d.x : -d.x));
}
