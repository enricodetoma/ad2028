import { describe, expect, it } from 'vitest';
import {
  HEIGHT_STEP,
  MAX_HEIGHT,
  SUN,
  elevationHeight,
  sideShade,
  slopeBrightness,
} from './relief';

describe('relief', () => {
  it('quantises heights, clamps them and keeps unexplored hexes flat', () => {
    expect(elevationHeight(0, true)).toBe(0);
    expect(elevationHeight(900, false)).toBe(0);
    expect(elevationHeight(-5000, true)).toBe(-MAX_HEIGHT);
    expect(elevationHeight(5000, true)).toBe(MAX_HEIGHT);
    const h = elevationHeight(430, true) / HEIGHT_STEP;
    expect(Math.abs(h - Math.round(h))).toBeLessThan(1e-9);
    expect(elevationHeight(-1, true)).toBe(0);
    expect(Object.is(elevationHeight(-1, true), -0)).toBe(false);
  });

  it('has a unit Sun vector on the left', () => {
    expect(Math.hypot(SUN.x, SUN.y)).toBeCloseTo(1, 9);
    expect(SUN.x).toBeLessThan(0);
  });

  it('shades a hex whose neighbour towards the Sun is higher, and lights one facing it', () => {
    const diffs = (edge: number, d: number): (number | undefined)[] =>
      Array.from({ length: 6 }, (_, i) => (i === edge ? d : 0));
    // Edge 4 is the west neighbour, which is towards the Sun.
    expect(slopeBrightness(diffs(4, 400))).toBeLessThan(0);
    expect(slopeBrightness(diffs(1, 400))).toBeGreaterThan(0);
    expect(slopeBrightness(Array(6).fill(0))).toBe(0);
  });

  it('ignores neighbours that are off the map or unexplored (no leak) and clamps', () => {
    expect(slopeBrightness(Array(6).fill(undefined))).toBe(0);
    expect(slopeBrightness(Array(6).fill(100000))).toBeLessThanOrEqual(26);
    expect(slopeBrightness([100000, undefined, undefined, undefined, 100000, undefined])).toBe(
      slopeBrightness([100000, 0, 0, 0, 100000, 0]),
    );
  });

  it('lights the south-west wall more than the south-east one', () => {
    expect(sideShade(3)).toBeGreaterThan(sideShade(2));
    for (let e = 0; e < 6; e++) {
      expect(sideShade(e)).toBeGreaterThan(0.4);
      expect(sideShade(e)).toBeLessThan(1);
    }
  });
});
