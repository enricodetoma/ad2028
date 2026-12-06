/**
 * Pure helpers that turn engine messages into what the UI draws and shows. No DOM, no WASM:
 * everything here is unit-tested against the real engine through the loopback transport.
 */
import { Light, indexOf, type DepositKind, type MapData, type Terrain, type Tile } from './core';
import {
  RESOURCE_KEYS,
  PLUTO_GOAL_KEYS,
  type BuildingKey,
  type CeresGoalKey,
  type EuropaGoalKey,
  type GameEvent,
  type GoalKey,
  type MarsGoalKey,
  type Order,
  type OuterLayerKey,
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

/** The Ceres layer as `MapData`, or `undefined` before arriving on Ceres. */
export function ceresMapFromView(v: PlayerViewMsg): MapData | undefined {
  const c = v.outer_surfaces?.ceres;
  return c ? mapFromTiles(c.radius, c.tiles) : undefined;
}

/** The Europa layer as `MapData`, or `undefined` before arriving on Europa. */
export function europaMapFromView(v: PlayerViewMsg): MapData | undefined {
  const e = v.outer_surfaces?.europa;
  return e ? mapFromTiles(e.radius, e.tiles) : undefined;
}

export function plutoMapFromView(v: PlayerViewMsg): MapData | undefined {
  const surface = v.outer_surfaces?.pluto;
  return surface ? mapFromTiles(surface.radius, surface.tiles) : undefined;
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
      if (order.to === 'charon_l1') {
        return add(
          sat?.cost ?? zeroStock(),
          scale(rules.pluto_orbit_launch_cost ?? zeroStock(), perks.launch_cost_permille),
        );
      }
      if (order.to === 'enceladus_refuel') {
        const operational = (structures: StructureMsg[] | undefined, kind: BuildingKey) =>
          structures?.some((s) => s.kind === kind && s.owner === v.viewer && s.build_left === 0);
        const base = operational(v.outer_surfaces?.europa?.structures, 'jovian_launchpad')
          ? rules.jovian_launchpad_launch_cost
          : operational(v.outer_surfaces?.ceres?.structures, 'belt_drydock')
            ? rules.belt_drydock_launch_cost
            : rules.launchpad_cost;
        return add(
          sat?.cost ?? zeroStock(),
          scale(base ?? zeroStock(), perks.launch_cost_permille),
        );
      }
      if (order.to === 'titan_orbit') {
        const launch = scale(rules.titan_spaceport_launch_cost, perks.launch_cost_permille);
        return sat ? add(sat.cost, launch) : launch;
      }
      if (order.to === 'ceres_orbit') {
        const launch = scale(
          rules.belt_drydock_launch_cost ?? zeroStock(),
          perks.launch_cost_permille,
        );
        return sat ? add(sat.cost, launch) : launch;
      }
      if (order.to === 'jovian_flyby') {
        const launch = scale(
          rules.jovian_launchpad_launch_cost ?? zeroStock(),
          perks.launch_cost_permille,
        );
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
    case 'build_surface': {
      const rule = rules.buildings.find((b) => b.kind === order.kind);
      if (!rule) return zeroStock();
      const mult =
        order.layer === 'ceres'
          ? (v.own.outer_surfaces?.ceres?.cost_permille ?? rules.ceres_cost_permille ?? 1550)
          : order.layer === 'europa'
            ? (v.own.outer_surfaces?.europa?.cost_permille ?? rules.europa_cost_permille ?? 1650)
            : order.layer === 'pluto'
              ? (v.own.outer_surfaces?.pluto?.cost_permille ?? 1000)
              : 1000;
      let priced = scale(scale(rule.cost, perks.build_cost_permille), mult);
      if (order.layer === 'europa' && order.kind === 'ice_vault_habitat') {
        priced = scale(priced, perks.europa_ice_vault_permille ?? 1000);
      }
      return priced;
    }
    case 'launch_expedition':
      if (order.target === 'pluto') return v.own.pluto_ship_cost ?? zeroStock();
      return order.target === 'ceres'
        ? (v.own.outer_surfaces?.ceres?.ship_cost ?? rules.ceres_ship_cost ?? zeroStock())
        : order.target === 'europa'
          ? (v.own.outer_surfaces?.europa?.ship_cost ?? rules.europa_ship_cost ?? zeroStock())
          : zeroStock();
    case 'send_supply':
      if (order.target === 'pluto') return v.own.outer_surfaces?.pluto?.supply_cost ?? zeroStock();
      return order.target === 'ceres'
        ? (v.own.outer_surfaces?.ceres?.supply_cost ?? rules.ceres_supply_cost_mars ?? zeroStock())
        : order.target === 'europa'
          ? (v.own.outer_surfaces?.europa?.supply_cost ??
            rules.europa_supply_cost_ceres ??
            zeroStock())
          : zeroStock();
    case 'gift_credits': {
      const c = zeroStock();
      c.credits = order.amount;
      return c;
    }
    case 'demolish':
    case 'demolish_mars':
    case 'demolish_titan':
    case 'demolish_surface':
    case 'launch_interstellar_expedition':
    case 'propose_treaty':
    case 'accept_treaty':
    case 'declare_war':
    case 'cut_comms':
      return zeroStock();
    case 'intercept_probe':
      return rules.asi_intercept_cost ?? zeroStock();
    case 'strike_asi_base': {
      const base = rules.asi_strike_cost ?? zeroStock();
      const hasLocalBase = v.own.asi?.base_integrity?.[order.layer] !== undefined;
      return hasLocalBase ? base : scale(base, rules.asi_strike_remote_permille ?? 1500);
    }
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
  if (layer === 'ceres') {
    return Math.max(
      1,
      base + 1 - v.own.perks.build_turns_bonus - (v.own.perks.ceres_build_turns_bonus ?? 0),
    );
  }
  if (layer === 'europa') {
    return Math.max(1, base + 1 - v.own.perks.build_turns_bonus);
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

export interface CeresGoalStatus {
  key: CeresGoalKey;
  doneTurn: number | null;
  current: number;
  target: number;
}

export interface EuropaGoalStatus {
  key: EuropaGoalKey;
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

/** All three Ceres goal statuses once Ceres is active for this player. */
export function ceresGoals(v: PlayerViewMsg, rules: RulesMsg): CeresGoalStatus[] {
  const own = v.own.outer_surfaces?.ceres;
  const surf = v.outer_surfaces?.ceres;
  if (!own && !surf && v.victory_mode !== 'ceres_scenario') {
    return [];
  }
  const done = own?.goal_done ?? {};
  const footholdTarget = rules.ceres_foothold_turns ?? 4;
  const exportTarget = rules.ceres_propellant_export_target ?? 50;
  const scienceTarget = rules.ceres_prebiotic_player_target ?? 36;
  return [
    {
      key: 'ceres_foothold',
      doneTurn: done['ceres_foothold'] ?? null,
      current: Math.min(own?.foothold_streak ?? 0, footholdTarget),
      target: footholdTarget,
    },
    {
      key: 'belt_stepping_stone',
      doneTurn: done['belt_stepping_stone'] ?? null,
      current: Math.min(own?.export_total ?? 0, exportTarget),
      target: exportTarget,
    },
    {
      key: 'ceres_prebiotic_survey',
      doneTurn: done['ceres_prebiotic_survey'] ?? null,
      current: Math.min(own?.science_total ?? 0, scienceTarget),
      target: scienceTarget,
    },
  ];
}

/** All three Europa goal statuses once Europa is active for this player. */
export function europaGoals(v: PlayerViewMsg, rules: RulesMsg): EuropaGoalStatus[] {
  const own = v.own.outer_surfaces?.europa;
  const surf = v.outer_surfaces?.europa;
  if (!own && !surf && v.victory_mode !== 'europa_scenario') {
    return [];
  }
  const done = own?.goal_done ?? {};
  const footholdTarget = rules.europa_foothold_turns ?? 8;
  const exportTarget = rules.europa_propellant_export_target ?? 240;
  const scienceTarget = rules.europa_ocean_player_target ?? 500;
  return [
    {
      key: 'shielded_sub_ice_colony',
      doneTurn: done['shielded_sub_ice_colony'] ?? null,
      current: Math.min(own?.foothold_streak ?? 0, footholdTarget),
      target: footholdTarget,
    },
    {
      key: 'jovian_infrastructure',
      doneTurn: done['jovian_infrastructure'] ?? null,
      current: Math.min(own?.export_total ?? 0, exportTarget),
      target: exportTarget,
    },
    {
      key: 'europa_ocean_life_search',
      doneTurn: done['europa_ocean_life_search'] ?? null,
      current: Math.min(own?.science_total ?? 0, scienceTarget),
      target: scienceTarget,
    },
  ];
}

export function plutoGoals(v: PlayerViewMsg, rules: RulesMsg) {
  const own = v.own.outer_surfaces?.pluto;
  if (!v.outer_surfaces?.pluto || !own) return [];
  const targets = [rules.pluto_foothold_turns ?? 1, rules.pluto_science_target ?? 1, 1];
  const progress = [own.foothold_streak, own.science_total, 0];
  return PLUTO_GOAL_KEYS.map((key, index) => {
    const target = targets[index] ?? 1;
    const doneTurn = own.goal_done[key] ?? null;
    return {
      key,
      doneTurn,
      target,
      current: doneTurn === null ? Math.min(target, progress[index] ?? 0) : target,
    };
  });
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

/** Overlay for an outer-system surface (colonies, structures, fog of war, build ghosts). */
export function outerOverlayFromView(
  v: PlayerViewMsg,
  layer: OuterLayerKey,
  map: MapData,
  draft: DraftView,
): Overlay {
  const c = v.outer_surfaces?.[layer];
  const structures: StructureMark[] = [
    ...(c?.colonies ?? []).map((col) => ({
      q: col.q,
      r: col.r,
      kind: 'base' as const,
      owner: col.owner,
      building: false,
      ghost: false,
    })),
    ...(c?.structures ?? []).map((s) => ({
      q: s.q,
      r: s.r,
      kind: s.kind,
      owner: s.owner,
      building: s.build_left > 0,
      ghost: false,
    })),
  ];
  for (const o of draft.orders) {
    if (o.type === 'build_surface' && o.layer === layer) {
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
    visible: c ? [...c.visible].map((ch) => ch === '1') : map.tiles.map(() => false),
    highlights,
    selected: draft.selected,
    ...(draft.pings && draft.pings.length > 0 ? { pings: draft.pings } : {}),
  };
}

/** Overlay for the Ceres surface (colonies, Ceres structures, fog of war, build ghosts). */
export function ceresOverlayFromView(v: PlayerViewMsg, map: MapData, draft: DraftView): Overlay {
  return outerOverlayFromView(v, 'ceres', map, draft);
}

/** Overlay for the Europa surface (colonies, Europa structures, fog of war, build ghosts). */
export function plutoOverlayFromView(v: PlayerViewMsg, map: MapData, draft: DraftView): Overlay {
  return outerOverlayFromView(v, 'pluto', map, draft);
}

export function europaOverlayFromView(v: PlayerViewMsg, map: MapData, draft: DraftView): Overlay {
  return outerOverlayFromView(v, 'europa', map, draft);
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

/** Expected Ceres-local net per turn (DimSolar 200‰ solar and active hazard multipliers). */
export function projectedCeresNet(v: PlayerViewMsg, rules: RulesMsg): Stock {
  let net = zeroStock();
  const c = v.outer_surfaces?.ceres;
  if (!c) return net;
  const byKind = new Map(rules.buildings.map((b) => [b.kind, b]));
  const brinePm = c.hazard_key === 'vapor_outgassing' ? 1350 : 1000;
  const hasBeacon = v.satellites.some(
    (s) =>
      s.owner === v.viewer &&
      s.kind === 'belt_beacon' &&
      s.node === 'ceres_orbit' &&
      s.arrival_turn <= v.turn,
  );
  const upkeepPm =
    c.hazard_key === 'belt_debris_shower'
      ? hasBeacon
        ? 1150
        : 1450
      : c.hazard_key === 'vapor_outgassing'
        ? 1100
        : 1000;
  for (const s of c.structures) {
    if (s.owner !== v.viewer || s.build_left !== 0) continue;
    const rule = byKind.get(s.kind);
    if (!rule) continue;
    let out = rule.output;
    if (s.kind === 'solar_array') {
      out = scale(out, Math.trunc((200 * v.own.perks.solar_permille) / 1000));
    } else if (s.kind === 'solar_concentrator') {
      out = scale(out, v.own.perks.solar_permille);
    } else if (s.kind === 'brine_extractor') {
      out = scale(out, brinePm);
    }
    net = add(net, out);
    const up = { ...rule.upkeep };
    up.energy = Math.trunc((up.energy * upkeepPm) / 1000);
    net = sub(net, up);
  }
  return net;
}

/** Expected Europa-local net per turn (JovianDim zero solar and active tidal/radiation multipliers). */
export function projectedEuropaNet(v: PlayerViewMsg, rules: RulesMsg): Stock {
  let net = zeroStock();
  const e = v.outer_surfaces?.europa;
  if (!e) return net;
  const byKind = new Map(rules.buildings.map((b) => [b.kind, b]));
  const tidalPm = e.hazard_key === 'tidal_flex' ? 1350 : 1000;
  const radiolysisPm = e.hazard_key === 'radiation_storm' ? 1400 : 1000;
  const hasRelay = v.satellites.some(
    (s) =>
      s.owner === v.viewer &&
      s.kind === 'jovian_relay' &&
      s.node === 'jovian_flyby' &&
      s.arrival_turn <= v.turn,
  );
  const hasRadiotrophic = v.own.astrobiology.unlocked_techs.includes('radiotrophic_shielding');
  let upkeepPm =
    e.hazard_key === 'radiation_storm' ? 1550 : e.hazard_key === 'tidal_flex' ? 1100 : 1000;
  if (e.hazard_key === 'radiation_storm') {
    if (hasRelay) upkeepPm -= 300;
    if (hasRadiotrophic) upkeepPm -= 200;
    upkeepPm = Math.max(1000, upkeepPm);
  }
  for (const s of e.structures) {
    if (s.owner !== v.viewer || s.build_left !== 0) continue;
    const rule = byKind.get(s.kind);
    if (!rule) continue;
    let out = rule.output;
    if (s.kind === 'tidal_harness') {
      out = scale(out, tidalPm);
    } else if (s.kind === 'radiolysis_collector') {
      out = scale(out, radiolysisPm);
    }
    net = add(net, out);
    const up = { ...rule.upkeep };
    if (s.kind !== 'ice_vault_habitat') {
      up.energy = Math.trunc((up.energy * upkeepPm) / 1000);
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
  const ceres = v.outer_surfaces?.ceres;
  if (ceres) {
    const brinePm = ceres.hazard_key === 'vapor_outgassing' ? 1350 : 1000;
    for (const s of ceres.structures) {
      if (s.owner !== v.viewer || s.build_left !== 0) continue;
      const rule = byKind.get(s.kind);
      if (!rule) continue;
      const out = s.kind === 'brine_extractor' ? scale(rule.output, brinePm) : rule.output;
      for (const k of RESOURCE_KEYS) {
        if (k === 'oxygen' || k === 'water' || k === 'food' || k === 'energy') continue;
        net[k] += out[k] - rule.upkeep[k];
      }
    }
  }
  const europa = v.outer_surfaces?.europa;
  if (europa) {
    const radiolysisPm = europa.hazard_key === 'radiation_storm' ? 1400 : 1000;
    for (const s of europa.structures) {
      if (s.owner !== v.viewer || s.build_left !== 0) continue;
      const rule = byKind.get(s.kind);
      if (!rule) continue;
      const out =
        s.kind === 'radiolysis_collector' ? scale(rule.output, radiolysisPm) : rule.output;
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

  const ceres: LayerAlertKey[] = [];
  const cSurf = v.outer_surfaces?.ceres;
  if (cSurf) {
    if (v.own.outer_surfaces?.ceres?.in_shortage) ceres.push('shortage');
    if (cSurf.hazard_key !== 'calm') ceres.push('storm');
    if (
      lastEvents.some(
        (e) =>
          e.type === 'surface_construction_completed' &&
          e.layer === 'ceres' &&
          e.player === v.viewer,
      )
    ) {
      ceres.push('completed');
    }
  }

  const europa: LayerAlertKey[] = [];
  const eSurf = v.outer_surfaces?.europa;
  if (eSurf) {
    if (v.own.outer_surfaces?.europa?.in_shortage) europa.push('shortage');
    if (eSurf.hazard_key === 'radiation_storm') europa.push('storm');
    if (
      lastEvents.some(
        (e) =>
          e.type === 'surface_construction_completed' &&
          e.layer === 'europa' &&
          e.player === v.viewer,
      )
    ) {
      europa.push('completed');
    }
  }

  const pluto: LayerAlertKey[] = [];
  if (v.own.outer_surfaces?.pluto?.in_shortage) pluto.push('shortage');
  if (v.outer_surfaces?.pluto?.hazard_key === 'atmo_freeze_out') pluto.push('storm');
  if (
    lastEvents.some(
      (e) => e.type === 'surface_goal_completed' && e.layer === 'pluto' && e.player === v.viewer,
    )
  ) {
    pluto.push('completed');
  }
  return { moon, mars, titan, ceres, europa, pluto };
}
