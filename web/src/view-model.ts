/**
 * Pure helpers that turn engine messages into what the UI draws and shows. No DOM, no WASM:
 * everything here is unit-tested against the real engine through the loopback transport.
 */
import { Light, indexOf, type DepositKind, type MapData, type Terrain, type Tile } from './core';
import {
  RESOURCE_KEYS,
  type BuildingKey,
  type GameEvent,
  type GoalKey,
  type MarsGoalKey,
  type Order,
  type PlayerViewMsg,
  type ResourceKey,
  type RulesMsg,
  type Stock,
  type StructureMsg,
  type SurfaceLayerKey,
  type TitanGoalKey,
  type TitanWeatherKey,
} from './protocol';
import type { Overlay, StructureMark } from './renderer';

export const UNKNOWN_TERRAIN = 255;

/** The explored part of the map as `MapData` (unknown hexes have `known: false`). */
export function mapFromView(v: PlayerViewMsg): MapData {
  return mapFromTiles(v.radius, v.tiles);
}

/** The Mars layer as `MapData`, or `undefined` before the colony ship arrived. */
export function marsMapFromView(v: PlayerViewMsg): MapData | undefined {
  return v.mars ? mapFromTiles(v.mars.radius, v.mars.tiles) : undefined;
}

/** The Titan layer as `MapData`, or `undefined` before the Titan expedition arrived. */
export function titanMapFromView(v: PlayerViewMsg): MapData | undefined {
  return v.titan ? mapFromTiles(v.titan.radius, v.titan.tiles) : undefined;
}

/** Five numbers per tile (terrain, light, deposit kind + 1, deposit amount, elevation), row-major. */
export function mapFromTiles(radius: number, flat: readonly number[]): MapData {
  const tiles: Tile[] = [];
  let i = 0;
  const r = radius;
  for (let row = -r; row <= r; row++) {
    for (let q = Math.max(-r, -r - row); q <= Math.min(r, r - row); q++) {
      const b = i * 5;
      const terrain = flat[b] ?? UNKNOWN_TERRAIN;
      const depositCode = flat[b + 2] ?? 0;
      tiles.push({
        q,
        r: row,
        known: terrain !== UNKNOWN_TERRAIN,
        terrain: (terrain === UNKNOWN_TERRAIN ? 0 : terrain) as Terrain,
        light: (flat[b + 1] ?? 0) as Light,
        elevation: flat[b + 4] ?? 0,
        deposit:
          depositCode === 0
            ? null
            : { kind: (depositCode - 1) as DepositKind, amount: flat[b + 3] ?? 0 },
      });
      i++;
    }
  }
  return { radius, tiles, starts: [], hash: '' };
}

export function zeroStock(): Stock {
  return Object.fromEntries(RESOURCE_KEYS.map((k) => [k, 0])) as Stock;
}

function scale(stock: Stock, permille: number): Stock {
  const out = zeroStock();
  for (const k of RESOURCE_KEYS) out[k] = Math.trunc((stock[k] * permille) / 1000);
  return out;
}

function add(a: Stock, b: Stock): Stock {
  const out = zeroStock();
  for (const k of RESOURCE_KEYS) out[k] = a[k] + b[k];
  return out;
}

function sub(a: Stock, b: Stock): Stock {
  const out = zeroStock();
  for (const k of RESOURCE_KEYS) out[k] = a[k] - b[k];
  return out;
}

export function covers(have: Stock, cost: Stock): boolean {
  return RESOURCE_KEYS.every((k) => have[k] >= cost[k]);
}

/** The price of one order for this player, mirroring the core (superpower perks included). */
export function orderCost(v: PlayerViewMsg, rules: RulesMsg, order: Order): Stock {
  const perks = v.own.perks;
  switch (order.type) {
    case 'build': {
      const rule = rules.buildings.find((b) => b.kind === order.kind);
      return rule ? scale(rule.cost, perks.build_cost_permille) : zeroStock();
    }
    case 'request_cargo':
      return scale(rules.cargo_cost, perks.cargo_cost_permille);
    case 'launch': {
      const sat = rules.satellites.find((s) => s.kind === order.kind);
      if (order.to === 'titan_orbit') {
        const launch = scale(rules.titan_spaceport_launch_cost, perks.launch_cost_permille);
        return sat ? add(sat.cost, launch) : launch;
      }
      // The launcher actually used is decided by the core; the cheaper mass driver is assumed here
      // when the player owns an operational one (an estimate, the core has the last word).
      const hasDriver = v.structures.some(
        (s) => s.owner === v.viewer && s.kind === 'mass_driver' && s.build_left === 0,
      );
      const launch = scale(
        hasDriver ? rules.mass_driver_cost : rules.launchpad_cost,
        perks.launch_cost_permille,
      );
      return sat ? add(sat.cost, launch) : launch;
    }
    case 'sabotage':
      return rules.sabotage_cost;
    case 'launch_colony_ship':
      return perks.mars_ship_cost;
    case 'launch_titan_expedition':
      return perks.titan_ship_cost;
    case 'send_mars_supply':
      return scale(rules.mars_supply_cost, perks.mars_supply_cost_permille);
    case 'send_titan_supply':
      return perks.titan_supply_cost;
    case 'build_mars': {
      const rule = rules.buildings.find((b) => b.kind === order.kind);
      return rule
        ? scale(scale(rule.cost, perks.build_cost_permille), perks.mars_cost_permille)
        : zeroStock();
    }
    case 'build_titan': {
      const rule = rules.buildings.find((b) => b.kind === order.kind);
      return rule
        ? scale(scale(rule.cost, perks.build_cost_permille), perks.titan_cost_permille)
        : zeroStock();
    }
    case 'gift_credits': {
      const c = zeroStock();
      c.credits = order.amount;
      return c;
    }
    case 'demolish':
    case 'demolish_mars':
    case 'demolish_titan':
    case 'propose_treaty':
    case 'accept_treaty':
    case 'declare_war':
      return zeroStock();
  }
}

/** Stock left after paying for the drafted orders in order (hints only; the core decides). */
export function budgetAfter(v: PlayerViewMsg, rules: RulesMsg, draft: readonly Order[]): Stock {
  let left = v.own.stock;
  for (const o of draft) left = sub(left, orderCost(v, rules, o));
  return left;
}

export function ownStructures(v: PlayerViewMsg): StructureMsg[] {
  return v.structures.filter((s) => s.owner === v.viewer);
}

/** Turns of construction a building will take for this player on Moon, Mars, or Titan. */
export function buildTurns(
  v: PlayerViewMsg,
  rules: RulesMsg,
  kind: BuildingKey,
  layer: SurfaceLayerKey = 'moon',
): number {
  const base = rules.buildings.find((b) => b.kind === kind)?.build_turns ?? 0;
  if (base === 0) return 0;
  if (layer === 'mars') {
    return Math.max(
      1,
      base + 1 - v.own.perks.build_turns_bonus - v.own.perks.mars_build_turns_bonus,
    );
  }
  if (layer === 'titan') {
    const drillBonus = kind === 'ocean_drill' ? v.own.perks.titan_drill_turns_bonus : 0;
    return Math.max(
      1,
      base + 1 - v.own.perks.build_turns_bonus - v.own.perks.titan_build_turns_bonus - drillBonus,
    );
  }
  return Math.max(1, base - v.own.perks.build_turns_bonus);
}

export interface GoalStatus {
  key: GoalKey;
  /** Turn on which it was completed, if it was. */
  doneTurn: number | null;
  /** Progress numbers for the goal's detail line: `current` out of `target`. */
  current: number;
  target: number;
  /** Extra percentage figure (shadow share), when relevant. */
  sharePermille?: number;
}

export interface MarsGoalStatus {
  key: MarsGoalKey;
  doneTurn: number | null;
  current: number;
  target: number;
}

export interface TitanGoalStatus {
  key: TitanGoalKey;
  doneTurn: number | null;
  current: number;
  target: number;
}

/** Phase 2 Foothold goal progress (kept for callers checking the legacy helper). */
export function marsGoal(v: PlayerViewMsg, rules: RulesMsg): GoalStatus | undefined {
  if (v.own.phase !== 'phase2' && v.own.phase !== 'phase2_complete') return undefined;
  const g = v.own.mars_foothold;
  return {
    key: 'closed_loop',
    doneTurn: g.done,
    current: Math.min(g.streak, rules.mars_foothold_turns),
    target: rules.mars_foothold_turns,
  };
}

/** All three Phase 2 Mars goal statuses, once Mars is active for this player. */
export function marsGoals(v: PlayerViewMsg, rules: RulesMsg): MarsGoalStatus[] {
  if (
    v.own.phase !== 'phase2' &&
    v.own.phase !== 'phase2_complete' &&
    v.victory_mode !== 'mars_scenario' &&
    v.mars === null
  ) {
    return [];
  }
  const g = v.own.mars_goals;
  return [
    {
      key: 'foothold',
      doneTurn: g.done.foothold,
      current: Math.min(g.foothold_streak, rules.mars_foothold_turns),
      target: rules.mars_foothold_turns,
    },
    {
      key: 'propellant_link',
      doneTurn: g.done.propellant_link,
      current: Math.min(g.propellant_exported, rules.mars_propellant_export_target),
      target: rules.mars_propellant_export_target,
    },
    {
      key: 'terraforming',
      doneTurn: g.done.terraforming,
      current: Math.min(g.atmo_contributed, rules.mars_atmo_player_target),
      target: rules.mars_atmo_player_target,
    },
  ];
}

/** All three Phase 3 Titan goal statuses, once Titan is active for this player. */
export function titanGoals(v: PlayerViewMsg, rules: RulesMsg): TitanGoalStatus[] {
  if (
    v.own.phase !== 'phase3' &&
    v.own.phase !== 'phase3_complete' &&
    v.victory_mode !== 'titan_scenario' &&
    v.titan === null
  ) {
    return [];
  }
  const g = v.own.titan_goals;
  return [
    {
      key: 'cryo_foothold',
      doneTurn: g.done.cryo_foothold,
      current: Math.min(g.foothold_streak, rules.titan_foothold_turns),
      target: rules.titan_foothold_turns,
    },
    {
      key: 'hydrocarbon_hub',
      doneTurn: g.done.hydrocarbon_hub,
      current: Math.min(g.propellant_exported, rules.titan_propellant_export_target),
      target: rules.titan_propellant_export_target,
    },
    {
      key: 'subsurface_ocean',
      doneTurn: g.done.subsurface_ocean,
      current: Math.min(g.ocean_science, rules.titan_ocean_player_target),
      target: rules.titan_ocean_player_target,
    },
  ];
}

export function goalStatuses(v: PlayerViewMsg, rules: RulesMsg): GoalStatus[] {
  const g = v.own.goals;
  const driver = v.structures.some(
    (s) => s.owner === v.viewer && s.kind === 'mass_driver' && s.build_left === 0,
  );
  const modules = v.satellites.filter(
    (s) =>
      s.owner === v.viewer &&
      s.kind === 'shipyard_module' &&
      s.arrival_turn <= v.turn &&
      (s.node === 'lunar_orbit' || s.node === 'l2'),
  ).length;
  return [
    {
      key: 'closed_loop',
      doneTurn: g.done.closed_loop,
      current: Math.min(g.closed_loop_streak, rules.closed_loop_turns),
      target: rules.closed_loop_turns,
    },
    {
      key: 'mass_driver',
      doneTurn: g.done.mass_driver,
      current: driver ? 1 : 0,
      target: 1,
    },
    {
      key: 'solar_shield',
      doneTurn: g.done.solar_shield,
      current: Math.min(g.shield_streak, rules.shield_hold_turns),
      target: rules.shield_hold_turns,
      sharePermille: v.own.share_permille,
    },
    {
      key: 'cislunar_shipyard',
      doneTurn: g.done.cislunar_shipyard,
      current: Math.min(modules, rules.shipyard_modules_required),
      target: rules.shipyard_modules_required,
    },
  ];
}

/** Slots in use at a node, over all players (orbit is public). */
export function nodeUsage(v: PlayerViewMsg, node: string): { used: number; own: number } {
  const at = v.satellites.filter((s) => s.node === node);
  return { used: at.length, own: at.filter((s) => s.owner === v.viewer).length };
}

/** Operational launch capacity per turn: mass drivers 3, launchpads 1 (mirrors the core tables). */
export function launchCapacity(v: PlayerViewMsg): number {
  let cap = 0;
  for (const s of ownStructures(v)) {
    if (s.build_left !== 0) continue;
    if (s.kind === 'mass_driver') cap += 3;
    if (s.kind === 'launchpad') cap += 1;
  }
  return cap;
}

export interface DraftView {
  orders: readonly Order[];
  selected: { q: number; r: number } | null;
  highlights: readonly [number, number][];
  pings?: readonly { q: number; r: number; owner: number }[];
}

/** Everything the canvas draws on top of the terrain. */
export function overlayFromView(v: PlayerViewMsg, map: MapData, draft: DraftView): Overlay {
  const structures: StructureMark[] = v.structures.map((s) => ({
    q: s.q,
    r: s.r,
    kind: s.kind,
    owner: s.owner,
    building: s.build_left > 0,
    ghost: false,
  }));
  for (const o of draft.orders) {
    if (o.type === 'build') {
      structures.push({
        q: o.q,
        r: o.r,
        kind: o.kind,
        owner: v.viewer,
        building: true,
        ghost: true,
      });
    }
  }
  const highlights = new Set<number>();
  for (const [q, r] of draft.highlights) {
    const i = indexOf(map.radius, q, r);
    if (i >= 0) highlights.add(i);
  }
  return {
    structures,
    visible: [...v.visible].map((c) => c === '1'),
    highlights,
    selected: draft.selected,
    ...(draft.pings && draft.pings.length > 0 ? { pings: draft.pings } : {}),
  };
}

/** Overlay for the Mars surface (colonies, Mars structures, Mars fog of war, build ghosts). */
export function marsOverlayFromView(v: PlayerViewMsg, map: MapData, draft: DraftView): Overlay {
  const m = v.mars;
  const structures: StructureMark[] = [
    ...(m?.colonies ?? []).map((c) => ({
      q: c.q,
      r: c.r,
      kind: 'base' as const,
      owner: c.owner,
      building: false,
      ghost: false,
    })),
    ...(m?.structures ?? []).map((s) => ({
      q: s.q,
      r: s.r,
      kind: s.kind,
      owner: s.owner,
      building: s.build_left > 0,
      ghost: false,
    })),
  ];
  for (const o of draft.orders) {
    if (o.type === 'build_mars') {
      structures.push({
        q: o.q,
        r: o.r,
        kind: o.kind,
        owner: v.viewer,
        building: true,
        ghost: true,
      });
    }
  }
  const highlights = new Set<number>();
  for (const [q, r] of draft.highlights) {
    const i = indexOf(map.radius, q, r);
    if (i >= 0) highlights.add(i);
  }
  return {
    structures,
    visible: m ? [...m.visible].map((c) => c === '1') : map.tiles.map(() => false),
    highlights,
    selected: draft.selected,
    ...(draft.pings && draft.pings.length > 0 ? { pings: draft.pings } : {}),
  };
}

/** Overlay for the Titan surface (colonies, Titan structures, haze fog of war, build ghosts). */
export function titanOverlayFromView(v: PlayerViewMsg, map: MapData, draft: DraftView): Overlay {
  const t = v.titan;
  const structures: StructureMark[] = [
    ...(t?.colonies ?? []).map((c) => ({
      q: c.q,
      r: c.r,
      kind: 'base' as const,
      owner: c.owner,
      building: false,
      ghost: false,
    })),
    ...(t?.structures ?? []).map((s) => ({
      q: s.q,
      r: s.r,
      kind: s.kind,
      owner: s.owner,
      building: s.build_left > 0,
      ghost: false,
    })),
  ];
  for (const o of draft.orders) {
    if (o.type === 'build_titan') {
      structures.push({
        q: o.q,
        r: o.r,
        kind: o.kind,
        owner: v.viewer,
        building: true,
        ghost: true,
      });
    }
  }
  const highlights = new Set<number>();
  for (const [q, r] of draft.highlights) {
    const i = indexOf(map.radius, q, r);
    if (i >= 0) highlights.add(i);
  }
  return {
    structures,
    visible: t ? [...t.visible].map((c) => c === '1') : map.tiles.map(() => false),
    highlights,
    selected: draft.selected,
    ...(draft.pings && draft.pings.length > 0 ? { pings: draft.pings } : {}),
  };
}

const DUST_SOLAR_PERMILLE = { clear: 1000, regional: 500, global: 250 } as const;
const TITAN_WEATHER_HEATING: Record<TitanWeatherKey, number> = {
  haze: 1000,
  methane_rain: 1250,
  cryo_squall: 1600,
};

/** Expected Mars-local net per turn (Oxygen/Water/Food/Energy follow dust storm solar attenuation). */
export function projectedMarsNet(v: PlayerViewMsg, rules: RulesMsg): Stock {
  let net = zeroStock();
  if (!v.mars) return net;
  const byKind = new Map(rules.buildings.map((b) => [b.kind, b]));
  const dustPm = DUST_SOLAR_PERMILLE[v.mars.dust_level];
  for (const s of v.mars.structures) {
    if (s.owner !== v.viewer || s.build_left !== 0) continue;
    const rule = byKind.get(s.kind);
    if (!rule) continue;
    let out = rule.output;
    if (s.kind === 'solar_array') {
      const solarPm = Math.trunc((v.own.perks.solar_permille * dustPm) / 1000);
      out = scale(out, solarPm);
    }
    net = add(net, out);
    net = sub(net, rule.upkeep);
  }
  return net;
}

/** Expected Titan-local net per turn (follows current methane weather scaling). */
export function projectedTitanNet(v: PlayerViewMsg, rules: RulesMsg): Stock {
  let net = zeroStock();
  if (!v.titan) return net;
  const byKind = new Map(rules.buildings.map((b) => [b.kind, b]));
  const heatPm = v.titan.heating_permille || TITAN_WEATHER_HEATING[v.titan.weather];
  for (const s of v.titan.structures) {
    if (s.owner !== v.viewer || s.build_left !== 0) continue;
    const rule = byKind.get(s.kind);
    if (!rule) continue;
    let out = rule.output;
    if (s.kind === 'cryo_turbine') out = scale(out, v.titan.turbine_permille);
    else if (s.kind === 'methane_harvester') out = scale(out, v.titan.harvester_permille);
    net = add(net, out);
    const up = { ...rule.upkeep };
    if (s.kind === 'habitat' || s.kind === 'aero_hub' || s.kind === 'ocean_drill') {
      up.energy = Math.trunc((up.energy * heatPm) / 1000);
    }
    net = sub(net, up);
  }
  return net;
}

/** Net balance per turn of a resource and whether it is a life-support deficit. */
export function netOf(v: PlayerViewMsg, key: ResourceKey): number {
  return v.own.last_net[key];
}

/**
 * Expected per-turn net balance from currently operational structures and satellites.
 * Used on Turn 1 before the first turn has resolved so initial upkeep deficits are visible.
 */
export function projectedNet(v: PlayerViewMsg, rules: RulesMsg): Stock {
  let net = zeroStock();
  const byKind = new Map(rules.buildings.map((b) => [b.kind, b]));
  for (const s of v.structures) {
    if (s.owner !== v.viewer || s.build_left !== 0) continue;
    const rule = byKind.get(s.kind);
    if (!rule) continue;
    let out = rule.output;
    if (s.kind === 'solar_array') {
      const idx = indexOf(v.radius, s.q, s.r);
      const light = idx >= 0 ? v.tiles[idx * 5 + 1] : 0;
      const tilePermille = light === Light.EternalLight ? 2000 : 1000;
      out = scale(out, Math.trunc((tilePermille * v.own.perks.solar_permille) / 1000));
    }
    net = add(net, out);
    net = sub(net, rule.upkeep);
  }
  if (v.mars) {
    for (const s of v.mars.structures) {
      if (s.owner !== v.viewer || s.build_left !== 0) continue;
      const rule = byKind.get(s.kind);
      if (!rule) continue;
      for (const k of RESOURCE_KEYS) {
        if (k === 'oxygen' || k === 'water' || k === 'food' || k === 'energy') continue;
        net[k] += rule.output[k] - rule.upkeep[k];
      }
    }
  }
  if (v.titan) {
    for (const s of v.titan.structures) {
      if (s.owner !== v.viewer || s.build_left !== 0) continue;
      const rule = byKind.get(s.kind);
      if (!rule) continue;
      const out =
        s.kind === 'methane_harvester'
          ? scale(rule.output, v.titan.harvester_permille)
          : rule.output;
      for (const k of RESOURCE_KEYS) {
        if (k === 'oxygen' || k === 'water' || k === 'food' || k === 'energy') continue;
        net[k] += out[k] - rule.upkeep[k];
      }
    }
  }
  const satByKind = new Map(rules.satellites.map((s) => [s.kind, s]));
  for (const sat of v.satellites) {
    if (sat.owner !== v.viewer || sat.arrival_turn > v.turn) continue;
    const satRule = satByKind.get(sat.kind);
    if (satRule) net = sub(net, satRule.upkeep);
  }
  if (net.credits > 0) {
    const penalty = Math.max(0, Math.min(1000, v.climate.penalty_permille));
    net = { ...net, credits: Math.trunc((net.credits * (1000 - penalty)) / 1000) };
  }
  return net;
}

export type LayerAlertKey = 'shortage' | 'storm' | 'completed';

/** Non-colour-only alert badges shown on unlocked surface layer tabs when inactive. */
export function layerAlerts(
  v: PlayerViewMsg,
  lastEvents: readonly GameEvent[],
): Record<SurfaceLayerKey, LayerAlertKey[]> {
  const moon: LayerAlertKey[] = [];
  if (v.own.in_shortage) moon.push('shortage');
  if (lastEvents.some((e) => e.type === 'construction_completed' && e.player === v.viewer)) {
    moon.push('completed');
  }

  const mars: LayerAlertKey[] = [];
  if (v.mars !== null) {
    if (v.own.mars_in_shortage) mars.push('shortage');
    if (v.mars.dust_level !== 'clear') mars.push('storm');
    if (lastEvents.some((e) => e.type === 'mars_construction_completed' && e.player === v.viewer)) {
      mars.push('completed');
    }
  }

  const titan: LayerAlertKey[] = [];
  if (v.titan !== null) {
    if (v.own.titan_in_shortage) titan.push('shortage');
    if (v.titan.weather === 'cryo_squall') titan.push('storm');
    if (
      lastEvents.some((e) => e.type === 'titan_construction_completed' && e.player === v.viewer)
    ) {
      titan.push('completed');
    }
  }

  return { moon, mars, titan };
}
