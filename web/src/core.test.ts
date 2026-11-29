import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { LIMITS, MapGenError, generateMap, indexOf, loadCore } from './core';

beforeAll(async () => {
  // Needs `npm run build:wasm` first (CI does this).
  const bytes = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));
  await loadCore(bytes);
});

describe('core wrapper', () => {
  it('generates the right number of tiles and one start per player', () => {
    const map = generateMap(2028n, 14, 3);
    expect(map.tiles.length).toBe(3 * 14 * 14 + 3 * 14 + 1);
    expect(map.starts.map((s) => s.player)).toEqual([0, 1, 2]);
    expect(map.hash).toMatch(/^[0-9a-f]{16}$/);
  });

  it('is deterministic: same seed, same hash; another seed, another hash', () => {
    const a = generateMap(7n, 16, 2);
    const b = generateMap(7n, 16, 2);
    const c = generateMap(8n, 16, 2);
    expect(a.hash).toBe(b.hash);
    expect(a.hash).not.toBe(c.hash);
  });

  it('keeps tile order consistent with indexOf', () => {
    const map = generateMap(99n, 12, 2);
    for (const [i, t] of map.tiles.entries()) {
      expect(indexOf(map.radius, t.q, t.r)).toBe(i);
    }
    expect(indexOf(map.radius, map.radius + 1, 0)).toBe(-1);
  });

  it('reports failures as stable codes', () => {
    expect(() => generateMap(1n, LIMITS.minRadius - 1, 2)).toThrow(MapGenError);
    try {
      generateMap(1n, 20, 99);
      expect.unreachable();
    } catch (e) {
      expect(e).toBeInstanceOf(MapGenError);
      expect((e as MapGenError).code).toBe('map_gen.invalid_player_count');
    }
  });
});
