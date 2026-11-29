/**
 * Pure helpers that turn engine messages into what the UI draws and shows. No DOM, no WASM:
 * everything here is unit-tested against the real engine through the loopback transport.
 */
import { Light, indexOf, type DepositKind, type MapData, type Terrain, type Tile } from './core';
import {
  RESOURCE_KEYS,
  type BuildingKey,
  type GoalKey,
  type Order,
  type PlayerViewMsg,
  type ResourceKey,
  type RulesMsg,
  type Stock,
  type StructureMsg,
} from './protocol';
import type { Overlay, StructureMark } from './renderer';

export const UNKNOWN_TERRAIN = 255;

/** The explored part of the map as `MapData` (unknown hexes have `known: false`). */
export function mapFromView(v: PlayerViewMsg): MapData {
  return mapFromTiles(v.radius, v.tiles);
}

/** The Mars layer as `MapData` (every hex known), or `undefined` before the colony ship arrived. */
export function marsMapFromView(v: PlayerViewMsg): MapData | undefined {
  return v.mars ? mapFromTiles(v.mars.radius, v.mars.tiles) : undefined;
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
      return zeroStock();
    case 'build_mars': {
      const rule = rules.buildings.find((b) => b.kind === order.kind);
      return rule
        ? scale(scale(rule.cost, perks.build_cost_permille), rules.mars_cost_permille)
        : zeroStock();
    }
    case 'gift_credits': {
      const c = zeroStock();
      c.credits = order.amount;
      return c;
    }
    case 'demolish':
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

/** Turns of construction a building will take for this player. */
export function buildTurns(v: PlayerViewMsg, rules: RulesMsg, kind: BuildingKey): number {
  const base = rules.buildings.find((b) => b.kind === kind)?.build_turns ?? 0;
  return base === 0 ? 0 : Math.max(1, base - v.own.perks.build_turns_bonus);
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

/** Phase 2 goal progress (shown once the colony ship has left). */
export function marsGoal(v: PlayerViewMsg, rules: RulesMsg): GoalStatus | undefined {
  if (v.own.phase !== 'phase2') return undefined;
  const g = v.own.mars_foothold;
  return {
    key: 'closed_loop',
    doneTurn: g.done,
    current: Math.min(g.streak, rules.mars_foothold_turns),
    target: rules.mars_foothold_turns,
  };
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
  const layers = [
    { radius: v.radius, tiles: v.tiles, structures: v.structures },
    ...(v.mars
      ? [{ radius: v.mars.radius, tiles: v.mars.tiles, structures: v.mars.structures }]
      : []),
  ];
  for (const layer of layers) {
    for (const s of layer.structures) {
      if (s.owner !== v.viewer || s.build_left !== 0) continue;
      const rule = byKind.get(s.kind);
      if (!rule) continue;
      let out = rule.output;
      if (s.kind === 'solar_array') {
        const idx = indexOf(layer.radius, s.q, s.r);
        const light = idx >= 0 ? layer.tiles[idx * 5 + 1] : 0;
        const tilePermille = light === Light.EternalLight ? 2000 : 1000;
        out = scale(out, Math.trunc((tilePermille * v.own.perks.solar_permille) / 1000));
      }
      net = add(net, out);
      net = sub(net, rule.upkeep);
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
