/**
 * Pointy-top hex geometry for axial coordinates `(q, r)`, matching the core's `HexCoord`.
 *
 * "World" units are multiples of the hex size (centre to corner), so `size = 1` here.
 * Floating point is fine in the client: only the Rust core must be integer-only.
 */

const SQRT3 = Math.sqrt(3);

export interface Point {
  x: number;
  y: number;
}

export interface Axial {
  q: number;
  r: number;
}

/** Centre of a hex in world units. */
export function hexToWorld(q: number, r: number): Point {
  return { x: SQRT3 * (q + r / 2), y: 1.5 * r };
}

/** The hex containing a world point. */
export function worldToHex(x: number, y: number): Axial {
  const qf = (SQRT3 / 3) * x - y / 3;
  const rf = (2 / 3) * y;
  return cubeRound(qf, rf);
}

function cubeRound(qf: number, rf: number): Axial {
  const sf = -qf - rf;
  let q = Math.round(qf);
  let r = Math.round(rf);
  const s = Math.round(sf);
  const dq = Math.abs(q - qf);
  const dr = Math.abs(r - rf);
  const ds = Math.abs(s - sf);
  if (dq > dr && dq > ds) {
    q = -r - s;
  } else if (dr > ds) {
    r = -q - s;
  }
  return { q: q + 0, r: r + 0 }; // `+ 0` normalises -0
}

/** Offsets of the six corners from the hex centre (size 1), starting at the top corner. */
export const HEX_CORNERS: readonly Point[] = Array.from({ length: 6 }, (_, i) => {
  const angle = (Math.PI / 180) * (60 * i - 90);
  return { x: Math.cos(angle), y: Math.sin(angle) };
});

/** Bounding box of a disc of the given radius, in world units. */
export function discBounds(radius: number): { width: number; height: number } {
  return { width: SQRT3 * (2 * radius + 1), height: 3 * radius + 2 };
}
