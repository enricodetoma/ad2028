import { describe, expect, it } from 'vitest';
import { discBounds, hexToWorld, worldToHex } from './hexmath';

describe('hexmath', () => {
  it('round-trips every hex of a disc through world space', () => {
    const radius = 12;
    for (let r = -radius; r <= radius; r++) {
      for (let q = Math.max(-radius, -radius - r); q <= Math.min(radius, radius - r); q++) {
        const p = hexToWorld(q, r);
        expect(worldToHex(p.x, p.y)).toEqual({ q, r });
      }
    }
  });

  it('picks the nearest hex for points slightly off-centre', () => {
    const p = hexToWorld(3, -2);
    expect(worldToHex(p.x + 0.4, p.y - 0.3)).toEqual({ q: 3, r: -2 });
  });

  it('places neighbours at distance sqrt(3) in world units', () => {
    const a = hexToWorld(0, 0);
    const b = hexToWorld(1, 0);
    expect(Math.hypot(b.x - a.x, b.y - a.y)).toBeCloseTo(Math.sqrt(3));
  });

  it('bounds the disc', () => {
    const { width, height } = discBounds(10);
    const far = hexToWorld(10, 0);
    expect(far.x + Math.sqrt(3) / 2).toBeLessThanOrEqual(width / 2 + 1e-9);
    expect(hexToWorld(0, 10).y + 1).toBeLessThanOrEqual(height / 2 + 1e-9);
  });
});
