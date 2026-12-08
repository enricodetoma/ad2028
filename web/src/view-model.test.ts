import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { indexOf } from './core';
import type { Order } from './protocol';
import { LocalSession, loopbackTransport } from './session';
import {
  ceresGoals,
  ceresMapFromView,
  ceresOverlayFromView,
  europaGoals,
  europaMapFromView,
  europaOverlayFromView,
  layerAlerts,
  mapFromTiles,
  marsGoals,
  marsMapFromView,
  marsOverlayFromView,
  budgetAfter,
  goalStatuses,
  launchCapacity,
  mapFromView,
  nodeUsage,
  orderCost,
  overlayFromView,
  projectedCeresNet,
  projectedEuropaNet,
  projectedMarsNet,
  projectedNet,
  zeroStock,
} from './view-model';

const wasm = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));

async function session(superpowers?: ('usa' | 'china' | 'india' | null)[]) {
  return LocalSession.create(loopbackTransport(wasm), {
    seed: '2028',
    radius: 24,
    players: 3,
    seats: ['human', 'normal', 'normal'],
    ...(superpowers ? { superpowers } : {}),
  });
}

describe('view model', () => {
  it('builds MapData with fog: unknown hexes are not known', async () => {
    const s = await session();
    const v = await s.view();
    const map = mapFromView(v);
    expect(map.tiles.length).toBe(3 * 24 * 25 + 1);
    const known = map.tiles.filter((t) => t.known).length;
    expect(known).toBeGreaterThan(0);
    expect(known).toBeLessThan(map.tiles.length);
    for (const [i, t] of map.tiles.entries()) expect(indexOf(24, t.q, t.r)).toBe(i);
    const base = v.structures.find((x) => x.kind === 'base');
    expect(map.tiles[indexOf(24, base?.q ?? 0, base?.r ?? 0)]?.known).toBe(true);
  });

  it('prices orders with the superpower perks, like the core', async () => {
    const s = await session(['china', 'usa', null]);
    const [v, rules] = [await s.view(), await s.rules()];
    const habitat: Order = { type: 'build', kind: 'habitat', q: 0, r: 0 };
    expect(orderCost(v, rules, habitat).minerals).toBe(61); // 60 x 1.02, rounded down
    const left = budgetAfter(v, rules, [habitat, habitat]);
    expect(left.minerals).toBe(v.own.stock.minerals - 122);
    expect(orderCost(v, rules, { type: 'demolish', q: 0, r: 0 })).toEqual(zeroStock());
  });

  it('the price shown matches what the core charges', async () => {
    const s = await session(['india', 'usa', null]);
    const [v, rules] = [await s.view(), await s.rules()];
    const [q, r] = (await s.validSites('solar_array'))[0] ?? [0, 0];
    const order: Order = { type: 'build', kind: 'solar_array', q, r };
    const predicted = budgetAfter(v, rules, [order]);
    await s.endTurn([order]);
    const after = await s.view();
    // One turn of base income and upkeep on top of the build price.
    expect(after.own.stock.minerals).toBe(predicted.minerals + 4);
  });

  it('reports goal progress and capacity from the view', async () => {
    const s = await session();
    const [v, rules] = [await s.view(), await s.rules()];
    const goals = goalStatuses(v, rules);
    expect(goals.map((g) => g.key)).toEqual([
      'closed_loop',
      'mass_driver',
      'solar_shield',
      'cislunar_shipyard',
    ]);
    expect(goals.every((g) => g.doneTurn === null && g.current === 0)).toBe(true);
    expect(launchCapacity(v)).toBe(0);
    expect(nodeUsage(v, 'l1')).toEqual({ used: 0, own: 0 });
  });

  it('draws drafted builds as ghosts and maps highlights to tile indices', async () => {
    const s = await session();
    const v = await s.view();
    const map = mapFromView(v);
    const sites = await s.validSites('habitat');
    const first = sites[0] ?? [0, 0];
    const overlay = overlayFromView(v, map, {
      orders: [{ type: 'build', kind: 'habitat', q: first[0], r: first[1] }],
      selected: { q: first[0], r: first[1] },
      highlights: sites,
    });
    expect(overlay.structures.filter((x) => x.ghost)).toHaveLength(1);
    expect(overlay.highlights.size).toBe(sites.length);
    expect(overlay.visible.length).toBe(map.tiles.length);
    expect(overlay.visible.some(Boolean)).toBe(true);
  });

  it('builds the Mars layer map from its tiles and only when the view has one', async () => {
    const s = await session();
    const v = await s.view();
    expect(v.mars).toBeNull();
    expect(marsMapFromView(v)).toBeUndefined();
    const radius = 3;
    const n = 3 * radius * (radius + 1) + 1;
    const flat = Array.from({ length: n }, (_, i) => [
      i % 5,
      1,
      i === 4 ? 2 : 0,
      i === 4 ? 9 : 0,
      i,
    ]).flat();
    const map = mapFromTiles(radius, flat);
    expect(map.tiles).toHaveLength(n);
    expect(map.tiles.every((t) => t.known)).toBe(true);
    expect(map.tiles[4]?.deposit).toEqual({ kind: 1, amount: 9 });
    const withMars = {
      ...v,
      mars: {
        layer: 'mars' as const,
        radius,
        tiles: flat,
        visible: '1'.repeat(n),
        colonies: [{ owner: 0, q: 0, r: 0 }],
        structures: [],
        dust_level: 'clear' as const,
        dust_turns_left: 0,
        atmosphere: 0,
        atmo_global_target: 180,
      },
    };
    expect(marsMapFromView(withMars)?.radius).toBe(3);
  });

  it('tracks all three Mars goals and Mars overlay in MarsStart', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), {
      seed: '2028',
      radius: 18,
      players: 2,
      seats: ['human', 'easy'],
      victory_mode: 'mars_scenario',
      kit: 'mars_start',
    });
    const [v, rules] = [await s.view(), await s.rules()];
    expect(v.mars).not.toBeNull();
    expect(marsGoals(v, rules).map((g) => g.key)).toEqual([
      'foothold',
      'propellant_link',
      'terraforming',
    ]);
    const map = marsMapFromView(v);
    expect(map).toBeDefined();
    if (map) {
      const overlay = marsOverlayFromView(v, map, { orders: [], selected: null, highlights: [] });
      expect(overlay.visible.some(Boolean)).toBe(true);
      expect(overlay.visible.some((x) => !x)).toBe(true);
    }
    expect(projectedMarsNet(v, rules)).toBeDefined();
  });

  it('projects Turn 1 net balance matching the resolved Turn 1 idle balance', async () => {
    const s = await session();
    const [v, rules] = [await s.view(), await s.rules()];
    const proj = projectedNet(v, rules);
    expect(proj.oxygen).toBe(-2);
    expect(proj.water).toBe(-2);
    expect(proj.food).toBe(-2);
    expect(proj.energy).toBe(10);
    expect(proj.credits).toBe(20);
    expect(proj.minerals).toBe(4);
    await s.endTurn([]);
    const after = await s.view();
    expect(proj).toEqual(after.own.last_net);
  });

  it('computes per-layer inactive alerts (shortages, storms/squalls, and build completions)', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), {
      seed: '2028',
      radius: 18,
      players: 2,
      seats: ['human', 'normal'],
      victory_mode: 'titan_scenario',
      kit: 'titan_start',
    });
    const base = await s.view();
    expect(base.mars).not.toBeNull();
    expect(base.titan).not.toBeNull();

    const clearView = {
      ...base,
      own: {
        ...base.own,
        in_shortage: false,
        mars_in_shortage: false,
        titan_in_shortage: false,
      },
      mars: base.mars ? { ...base.mars, dust_level: 'clear' as const } : null,
      titan: base.titan ? { ...base.titan, weather: 'methane_rain' as const } : null,
    };
    expect(layerAlerts(clearView, [])).toEqual({
      moon: [],
      mars: [],
      titan: [],
      ceres: [],
      europa: [],
      pluto: [],
    });

    const alertedView = {
      ...clearView,
      own: {
        ...clearView.own,
        in_shortage: true,
        mars_in_shortage: true,
        titan_in_shortage: true,
      },
      mars: clearView.mars ? { ...clearView.mars, dust_level: 'regional' as const } : null,
      titan: clearView.titan ? { ...clearView.titan, weather: 'cryo_squall' as const } : null,
    };
    const alerts = layerAlerts(alertedView, [
      { type: 'construction_completed', player: base.viewer, kind: 'solar_array', q: 0, r: 0 },
      { type: 'mars_construction_completed', player: base.viewer, kind: 'moxie_plant', q: 1, r: 0 },
      {
        type: 'titan_construction_completed',
        player: base.viewer,
        kind: 'cryo_turbine',
        q: 0,
        r: 1,
      },
      // Another player's completion should not light up our layer badge.
      {
        type: 'titan_construction_completed',
        player: base.viewer + 1,
        kind: 'outpost',
        q: 2,
        r: 0,
      },
    ]);
    expect(alerts).toEqual({
      moon: ['shortage', 'completed'],
      mars: ['shortage', 'storm', 'completed'],
      titan: ['shortage', 'storm', 'completed'],
      ceres: [],
      europa: [],
      pluto: [],
    });
  });

  it('exposes Ceres map, goals, valid sites, overlay, and net balance in ceres_scenario', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), {
      seed: '2028',
      radius: 16,
      players: 2,
      seats: ['human', 'normal'],
      victory_mode: 'ceres_scenario',
      kit: 'ceres_start',
    });
    const [v, rules] = [await s.view(), await s.rules()];
    const cmap = ceresMapFromView(v);
    expect(cmap).toBeDefined();
    if (!cmap) throw new Error('expected ceres map');
    expect(ceresGoals(v, rules).map((g) => g.key)).toEqual([
      'ceres_foothold',
      'belt_stepping_stone',
      'ceres_prebiotic_survey',
    ]);
    const sites = await s.validSites('brine_extractor', 'ceres');
    expect(sites.length).toBeGreaterThan(0);
    const first = sites[0] ?? [0, 0];
    const overlay = ceresOverlayFromView(v, cmap, {
      orders: [
        {
          type: 'build_surface',
          layer: 'ceres',
          kind: 'brine_extractor',
          q: first[0],
          r: first[1],
        },
      ],
      selected: null,
      highlights: sites,
    });
    expect(overlay.structures.some((x) => x.ghost && x.kind === 'brine_extractor')).toBe(true);
    expect(projectedCeresNet(v, rules).credits).toBe(0);
    expect(layerAlerts(v, []).ceres).toEqual([]);
  });

  it('exposes Europa map, goals, valid sites, overlay, and net balance in europa_scenario', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), {
      seed: '2028',
      radius: 16,
      players: 2,
      seats: ['human', 'normal'],
      victory_mode: 'europa_scenario',
      kit: 'europa_start',
    });
    const [v, rules] = [await s.view(), await s.rules()];
    const emap = europaMapFromView(v);
    expect(emap).toBeDefined();
    if (!emap) throw new Error('expected europa map');
    expect(europaGoals(v, rules).map((g) => g.key)).toEqual([
      'shielded_sub_ice_colony',
      'jovian_infrastructure',
      'europa_ocean_life_search',
    ]);
    const sites = await s.validSites('cryobot_dock', 'europa');
    expect(sites.length).toBeGreaterThan(0);
    const iceSites = await s.validSites('ice_vault_habitat', 'europa');
    expect(iceSites.length).toBeGreaterThan(0);
    const first = sites[0] ?? [0, 0];
    const overlay = europaOverlayFromView(v, emap, {
      orders: [
        {
          type: 'build_surface',
          layer: 'europa',
          kind: 'cryobot_dock',
          q: first[0],
          r: first[1],
        },
      ],
      selected: null,
      highlights: sites,
    });
    expect(overlay.structures.some((x) => x.ghost && x.kind === 'cryobot_dock')).toBe(true);
    expect(projectedEuropaNet(v, rules).credits).toBe(0);
    expect(layerAlerts(v, []).europa).toEqual([]);
  });

  it('exposes ASI crisis view, valid sites for ASI buildings, and ASI order costs', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), {
      seed: '2028',
      radius: 24,
      players: 3,
      seats: ['human', 'normal', 'normal'],
      victory_mode: 'asi_crisis',
      kit: 'asi_crisis',
      asi_enabled: true,
    });
    const [v, rules] = [await s.view(), await s.rules()];
    expect(v.asi).toBeDefined();
    expect(v.asi?.enabled).toBe(true);
    expect(v.own.asi).toBeDefined();
    const coreSites = await s.validSites('compute_core');
    const pdSites = await s.validSites('point_defense');
    expect(coreSites.length).toBeGreaterThan(0);
    expect(pdSites.length).toBeGreaterThan(0);
    expect(
      orderCost(v, rules, { type: 'cut_comms', layer: 'moon', source: { kind: 'earth' } }),
    ).toEqual(zeroStock());
    expect(orderCost(v, rules, { type: 'intercept_probe', probe_id: 1 })).toEqual(
      rules.asi_intercept_cost,
    );
    const localView = {
      ...v,
      own: {
        ...v.own,
        asi: v.own.asi ? { ...v.own.asi, base_integrity: { moon: 100 } } : undefined,
      },
    };
    expect(
      orderCost(localView, rules, { type: 'strike_asi_base', layer: 'moon', origin: 1 }),
    ).toEqual(rules.asi_strike_cost);
    expect(
      orderCost(localView, rules, { type: 'strike_asi_base', layer: 'mars', origin: 1 }),
    ).toEqual({
      ...zeroStock(),
      credits: 150,
      minerals: 120,
      propellant: 75,
    });
  });
});
