import { describe, expect, it } from 'vitest';
import { hexToWorld, worldToHex } from './hexmath';
import {
  PERSPECTIVE_TILT,
  Projection,
  ROTATION_STEP,
  TOPDOWN_TILT,
  centerKeeping,
  relief,
  stepToward,
  type Camera,
} from './projection';

const cam = (over: Partial<Camera> = {}): Camera => ({
  cx: 1.5,
  cy: -2,
  scale: 12,
  angle: 0,
  tilt: PERSPECTIVE_TILT,
  ...over,
});

describe('Projection', () => {
  it('round-trips ground points for every rotation step and both tilts', () => {
    for (const tilt of [TOPDOWN_TILT, PERSPECTIVE_TILT]) {
      for (let k = 0; k < 6; k++) {
        const p = new Projection(cam({ angle: k * ROTATION_STEP, tilt }), 800, 600);
        for (const [q, r] of [
          [0, 0],
          [3, -5],
          [-7, 4],
        ] as const) {
          const w = hexToWorld(q, r);
          const [sx, sy] = p.toScreen(w.x, w.y);
          const back = p.toWorld(sx, sy);
          expect(back.x).toBeCloseTo(w.x, 9);
          expect(back.y).toBeCloseTo(w.y, 9);
        }
      }
    }
  });

  it('round-trips lifted points on their own plane', () => {
    const p = new Projection(cam({ angle: 2 * ROTATION_STEP }), 800, 600);
    const [sx, sy] = p.toScreen(4, 3, 0.9);
    const w = p.toWorld(sx, sy, 0.9);
    expect(w.x).toBeCloseTo(4, 9);
    expect(w.y).toBeCloseTo(3, 9);
  });

  it('lifts raised points up the screen only in the oblique view', () => {
    const p = new Projection(cam(), 800, 600);
    expect(p.toScreen(0, 0, 1)[1]).toBeLessThan(p.toScreen(0, 0, 0)[1]);
    expect(p.toScreen(0, 0, 1)[0]).toBe(p.toScreen(0, 0, 0)[0]);
  });

  it('puts the camera centre in the middle of the viewport', () => {
    const p = new Projection(cam({ angle: ROTATION_STEP }), 800, 600);
    expect(p.toScreen(1.5, -2)).toEqual([400, 300]);
  });

  it('keeps a hex looking like a hex after a 60° turn (same corner set)', () => {
    const a = new Projection(cam({ tilt: 1 }), 100, 100).corners;
    const b = new Projection(cam({ tilt: 1, angle: ROTATION_STEP }), 100, 100).corners;
    for (const c of a) {
      expect(b.some((d) => Math.hypot(d.x - c.x, d.y - c.y) < 1e-9)).toBe(true);
    }
  });

  it('shows exactly the two south walls at angle 0 and always two or three walls', () => {
    const facing = new Projection(cam(), 100, 100).facing;
    expect(facing.map((f, i) => (f ? i : -1)).filter((i) => i >= 0)).toEqual([2, 3]);
    for (let k = 0; k < 6; k++) {
      const n = new Projection(cam({ angle: k * ROTATION_STEP }), 100, 100).facing.filter(
        Boolean,
      ).length;
      expect(n).toBe(2);
    }
  });

  it('orders nearer hexes with a larger depth', () => {
    const p = new Projection(cam({ cx: 0, cy: 0 }), 100, 100);
    expect(p.depth(0, 5).ry).toBeGreaterThan(p.depth(0, -5).ry);
    const turned = new Projection(cam({ cx: 0, cy: 0, angle: Math.PI }), 100, 100);
    expect(turned.depth(0, 5).ry).toBeLessThan(turned.depth(0, -5).ry);
  });
});

describe('centerKeeping', () => {
  it('keeps the world point under the pointer when zooming or dragging', () => {
    const base = cam({ angle: 3 * ROTATION_STEP });
    const before = new Projection(base, 800, 600);
    const world = before.toWorld(250, 410);
    const next = { ...base, scale: 31 };
    const c = centerKeeping(world, 250, 410, 800, 600, next);
    const after = new Projection({ ...next, ...c }, 800, 600);
    const [sx, sy] = after.toScreen(world.x, world.y);
    expect(sx).toBeCloseTo(250, 9);
    expect(sy).toBeCloseTo(410, 9);
  });
});

describe('relief', () => {
  it('is 0 top-down, 1 in the full oblique view and clamped', () => {
    expect(relief(TOPDOWN_TILT)).toBe(0);
    expect(relief(PERSPECTIVE_TILT)).toBe(1);
    expect(relief(0.1)).toBe(1);
    expect(relief((1 + PERSPECTIVE_TILT) / 2)).toBeCloseTo(0.5, 9);
  });
});

describe('stepToward', () => {
  it('reproduces the original axial arrow mapping at angle 0', () => {
    expect(stepToward(0, 'right', false)).toEqual({ q: 1, r: 0 });
    expect(stepToward(0, 'left', false)).toEqual({ q: -1, r: 0 });
    expect(stepToward(0, 'up', false)).toEqual({ q: 0, r: -1 });
    expect(stepToward(0, 'up', true)).toEqual({ q: 1, r: -1 });
    expect(stepToward(0, 'down', false)).toEqual({ q: 0, r: 1 });
    expect(stepToward(0, 'down', true)).toEqual({ q: -1, r: 1 });
  });

  it('moves along the screen direction after rotating', () => {
    for (let k = 0; k < 6; k++) {
      const angle = k * ROTATION_STEP;
      const p = new Projection(cam({ angle, tilt: 1 }), 100, 100);
      const screenDir = (d: { q: number; r: number }): { x: number; y: number } => {
        const w = hexToWorld(d.q, d.r);
        return p.rotate(w.x, w.y);
      };
      expect(screenDir(stepToward(angle, 'right', false)).x).toBeGreaterThan(1.7);
      expect(screenDir(stepToward(angle, 'left', false)).x).toBeLessThan(-1.7);
      expect(screenDir(stepToward(angle, 'up', false)).y).toBeLessThan(-1.4);
      expect(screenDir(stepToward(angle, 'down', false)).y).toBeGreaterThan(1.4);
      // Plain up goes up-left, shift goes up-right; plain down goes down-right, shift down-left.
      expect(screenDir(stepToward(angle, 'up', false)).x).toBeLessThan(0);
      expect(screenDir(stepToward(angle, 'up', true)).x).toBeGreaterThan(0);
      expect(screenDir(stepToward(angle, 'down', false)).x).toBeGreaterThan(0);
      expect(screenDir(stepToward(angle, 'down', true)).x).toBeLessThan(0);
    }
  });

  it('stays on the grid: worldToHex of the step is the step itself', () => {
    const d = stepToward(2 * ROTATION_STEP, 'down', true);
    const w = hexToWorld(d.q, d.r);
    expect(worldToHex(w.x, w.y)).toEqual(d);
  });
});
