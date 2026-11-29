/**
 * Relief of the lunar surface for the oblique view: how high a hex stands, and how the low polar
 * Sun lights its top and its side walls. Pure functions of elevation, so the look is deterministic
 * and a player never sees the height of a hex they have not explored (unknown hexes are flat).
 */
import type { Point } from './hexmath';
import { edgeNormalAngle } from './projection';

/** World units (hex sizes) of height per metre of elevation. */
export const HEIGHT_PER_METRE = 0.0009;
/** Heights are quantised to whole steps so terraces read clearly. */
export const HEIGHT_STEP = 0.18;
export const MAX_HEIGHT = 1.4;
/** Depth of the wall drawn along the edge of the map. */
export const SKIRT_DEPTH = 0.7;

/** Unit vector, in world space, pointing from the surface towards the Sun (low, from the left). */
export const SUN: Point = (() => {
  const x = -0.9;
  const y = -0.35;
  const len = Math.hypot(x, y);
  return { x: x / len, y: y / len };
})();

/** Height in world units; hexes the player has not explored are flat. */
export function elevationHeight(elevation: number, known: boolean): number {
  if (!known) return 0;
  const h = Math.round((elevation * HEIGHT_PER_METRE) / HEIGHT_STEP) * HEIGHT_STEP;
  return Math.max(-MAX_HEIGHT, Math.min(MAX_HEIGHT, h)) + 0; // `+ 0` normalises -0
}

/**
 * Brightness offset (about -26..26) of a hex top from the slope towards its six neighbours.
 * `diffs[i]` is the neighbour's elevation minus this hex's, in metres, behind edge `i`; `undefined`
 * for an off-map or unexplored neighbour (ignored). A higher neighbour on the Sun's side casts
 * shade; a higher neighbour on the far side leaves this hex facing the Sun.
 */
export function slopeBrightness(diffs: readonly (number | undefined)[]): number {
  let sum = 0;
  for (const [i, d] of diffs.entries()) {
    if (d === undefined) continue;
    const a = edgeNormalAngle(i);
    sum += d * (Math.cos(a) * SUN.x + Math.sin(a) * SUN.y);
  }
  return Math.max(-26, Math.min(26, Math.round(-sum * 0.07))) + 0; // `+ 0` normalises -0
}

/** Multiplier for the colour of the side wall behind edge `i`: lit towards the Sun, dark away. */
export function sideShade(edge: number): number {
  const a = edgeNormalAngle(edge);
  const lit = Math.cos(a) * SUN.x + Math.sin(a) * SUN.y;
  return 0.68 + 0.2 * lit;
}
