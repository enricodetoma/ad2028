import { describe, expect, it } from 'vitest';
import { DepositKind, Light, Terrain, type MapData, type Tile } from './core';
import { CanvasMapRenderer, inPolygon } from './canvas-renderer';
import { hexToWorld } from './hexmath';
import { PERSPECTIVE_TILT, Projection, ROTATION_STEP, TOPDOWN_TILT } from './projection';
import { elevationHeight } from './relief';

/** A small synthetic disc; `elevation(q, r)` shapes it. No engine needed. */
function disc(radius: number, elevation: (q: number, r: number) => number): MapData {
  const tiles: Tile[] = [];
  for (let r = -radius; r <= radius; r++) {
    for (let q = Math.max(-radius, -radius - r); q <= Math.min(radius, radius - r); q++) {
      tiles.push({
        q,
        r,
        known: true,
        terrain: Terrain.Plain,
        light: Light.Variable,
        elevation: elevation(q, r),
        deposit: null,
      });
    }
  }
  return { radius, tiles, starts: [], hash: '' } as unknown as MapData;
}

function renderer(tilt: number, angle = 0, scale = 30): CanvasMapRenderer {
  const r = new CanvasMapRenderer();
  r.resize(800, 600);
  r.setView({ cx: 0, cy: 0, scale, angle, tilt });
  return r;
}

describe('inPolygon', () => {
  it('tells inside from outside', () => {
    const sq: [number, number][] = [
      [0, 0],
      [10, 0],
      [10, 10],
      [0, 10],
    ];
    expect(inPolygon(5, 5, sq)).toBe(true);
    expect(inPolygon(11, 5, sq)).toBe(false);
  });
});

describe('CanvasMapRenderer.pick', () => {
  it('picks the hex at the centre of each hex, in both views and every rotation', () => {
    const map = disc(4, () => 0);
    for (const tilt of [TOPDOWN_TILT, PERSPECTIVE_TILT]) {
      for (let k = 0; k < 6; k++) {
        const r = renderer(tilt, k * ROTATION_STEP);
        const proj = new Projection(
          { cx: 0, cy: 0, scale: 30, angle: k * ROTATION_STEP, tilt },
          800,
          600,
        );
        for (const t of map.tiles) {
          const w = hexToWorld(t.q, t.r);
          const [x, y] = proj.toScreen(w.x, w.y);
          expect(r.pick(map, x, y)).toBe(t);
        }
      }
    }
  });

  it('returns null outside the map', () => {
    const map = disc(2, () => 0);
    expect(renderer(PERSPECTIVE_TILT).pick(map, 5, 5)).toBeNull();
  });

  it('lets a raised hex hide the hex behind it', () => {
    // The hex at (0, 1) is in front of (0, 0) (larger r = nearer at angle 0) and very high.
    const map = disc(3, (q, r) => (q === 0 && r === 1 ? 1500 : 0));
    const r = renderer(PERSPECTIVE_TILT);
    const proj = new Projection(
      { cx: 0, cy: 0, scale: 30, angle: 0, tilt: PERSPECTIVE_TILT },
      800,
      600,
    );
    const raised = map.tiles.find((t) => t.q === 0 && t.r === 1);
    const behind = map.tiles.find((t) => t.q === 0 && t.r === 0);
    const w = hexToWorld(0, 1);
    const h = elevationHeight(1500, true);
    // Centre of the raised top face: picks the raised hex.
    const [tx, ty] = proj.toScreen(w.x, w.y, h);
    expect(r.pick(map, tx, ty)).toBe(raised);
    // The flat hex behind is partly covered by it: the point just above the raised top is the hex behind.
    const [bx, by] = proj.toScreen(0, 0);
    expect(r.pick(map, bx, by)).toBe(behind);
    // A point on the lower right of the flat hex, which the raised prism's wall paints over.
    expect(r.pick(map, bx + 13, by + 8)).toBe(raised);
    expect(renderer(TOPDOWN_TILT).pick(map, bx + 13, by + 8)).toBe(behind);
  });

  it('picks a hex by its side wall', () => {
    const map = disc(3, (q, r) => (q === 0 && r === 0 ? 900 : 0));
    const r = renderer(PERSPECTIVE_TILT);
    const proj = new Projection(
      { cx: 0, cy: 0, scale: 30, angle: 0, tilt: PERSPECTIVE_TILT },
      800,
      600,
    );
    const [sx, sy] = proj.toScreen(0, 0, elevationHeight(900, true));
    // Just below the front corner of the top face, inside the wall.
    const wall = r.pick(map, sx, sy + 30 * PERSPECTIVE_TILT + 8);
    expect(wall?.q).toBe(0);
    expect(wall?.r).toBe(0);
  });

  it('does not leak the height of unexplored hexes', () => {
    const known = disc(3, (q, r) => (q === 1 && r === 0 ? 1400 : 0));
    const hiddenTiles = known.tiles.map((t) =>
      t.q === 1 && t.r === 0 ? { ...t, known: false } : t,
    );
    const map = { ...known, tiles: hiddenTiles } as MapData;
    const r = renderer(PERSPECTIVE_TILT);
    const proj = new Projection(
      { cx: 0, cy: 0, scale: 30, angle: 0, tilt: PERSPECTIVE_TILT },
      800,
      600,
    );
    const w = hexToWorld(1, 0);
    const [x, y] = proj.toScreen(w.x, w.y); // flat position
    expect(r.pick(map, x, y)?.q).toBe(1);
    expect(DepositKind.WaterIce).toBeDefined();
    expect(DepositKind.BrineFacula).toBeDefined();
    expect(DepositKind.OrganicClay).toBeDefined();
    expect(DepositKind.LineaeCrack).toBeDefined();
    expect(DepositKind.PlumeVent).toBeDefined();
    expect(Light.DimSolar).toBe(4);
    expect(Light.JovianDim).toBe(5);
    expect(Terrain.ChaosIce).toBe(6);
  });
});

describe('CanvasMapRenderer.fit', () => {
  it('fits the map in both views and leaves more room for the shorter oblique view', () => {
    const map = disc(10, () => 0);
    const r = new CanvasMapRenderer();
    r.resize(800, 600);
    const flat = r.fit(map, TOPDOWN_TILT);
    const oblique = r.fit(map, PERSPECTIVE_TILT);
    expect(flat.angle).toBe(0);
    expect(oblique.tilt).toBe(PERSPECTIVE_TILT);
    expect(oblique.scale).toBeGreaterThanOrEqual(flat.scale);
  });

  it('draws Europa chaos ice, plume vents, and radiation storm without throwing', () => {
    const map = disc(3, () => 0);
    if (map.tiles[0]) {
      map.tiles[0].terrain = Terrain.ChaosIce;
      map.tiles[0].light = Light.JovianDim;
      map.tiles[0].deposit = { kind: DepositKind.PlumeVent, amount: 100 };
    }
    if (map.tiles[1]) {
      map.tiles[1].deposit = { kind: DepositKind.LineaeCrack, amount: 100 };
    }
    const r = renderer(PERSPECTIVE_TILT);
    expect(() =>
      r.draw({
        map,
        hover: null,
        terrainTextures: false,
        layer: 'europa',
        europaCycle: 'radiation_storm',
      }),
    ).not.toThrow();
  });
});
