/**
 * Wire types of the game protocol (`AGENTS.md` §4.3), mirroring the JSON produced by
 * `crates/wasm/src/game.rs`. Every message is tagged by `type` (snake_case) and carries
 * `protocol_version` when it crosses a process boundary. Keys are the core's stable snake_case
 * keys; locale keys follow the mechanical mapping `building.<key>.name`, `reject.<key>`, ...
 * Stage 3 reuses this file for the relay and guests.
 */

export const PROTOCOL_VERSION = 3;

export const RESOURCE_KEYS = [
  'oxygen',
  'water',
  'food',
  'energy',
  'credits',
  'minerals',
  'propellant',
  'helium3',
  'hydrocarbons',
] as const;
export type ResourceKey = (typeof RESOURCE_KEYS)[number];
export type Stock = Record<ResourceKey, number>;

export const LIFE_SUPPORT_KEYS = ['oxygen', 'water', 'food', 'energy'] as const;

export const BUILDING_KEYS = [
  'base',
  'outpost',
  'habitat',
  'solar_array',
  'ice_miner',
  'electrolyzer',
  'greenhouse',
  'regolith_mine',
  'he3_extractor',
  'factory',
  'launchpad',
  'mass_driver',
  'shipyard',
  'moxie_plant',
  'sabatier_plant',
  'geothermal_plant',
  'reactor',
  'mars_launchpad',
  'atmo_processor',
  'methane_harvester',
  'tholin_refinery',
  'cryo_turbine',
  'rtg_array',
  'aero_hub',
  'ocean_drill',
  'titan_spaceport',
] as const;
export type BuildingKey = (typeof BUILDING_KEYS)[number];

export const GOAL_KEYS = [
  'closed_loop',
  'mass_driver',
  'solar_shield',
  'cislunar_shipyard',
] as const;
export type GoalKey = (typeof GOAL_KEYS)[number];

export const MARS_GOAL_KEYS = ['foothold', 'propellant_link', 'terraforming'] as const;
export type MarsGoalKey = (typeof MARS_GOAL_KEYS)[number];

export const TITAN_GOAL_KEYS = ['cryo_foothold', 'hydrocarbon_hub', 'subsurface_ocean'] as const;
export type TitanGoalKey = (typeof TITAN_GOAL_KEYS)[number];

export const NODE_KEYS = [
  'lunar_orbit',
  'l1',
  'l2',
  'l3',
  'l4',
  'l5',
  'mars_orbit',
  'titan_orbit',
] as const;
export type NodeKey = (typeof NODE_KEYS)[number];

export const SATELLITE_KEYS = [
  'solar_shade',
  'relay_power',
  'shipyard_module',
  'orbital_mirror',
  'mars_comms',
  'radar_orbiter',
  'saturn_depot',
] as const;
export type SatelliteKey = (typeof SATELLITE_KEYS)[number];

export const SUPERPOWER_KEYS = ['usa', 'china', 'eu', 'india', 'private_consortium'] as const;
export type SuperpowerKey = (typeof SUPERPOWER_KEYS)[number];

export type PhaseKey =
  'phase1' | 'phase1_complete' | 'phase2' | 'phase2_complete' | 'phase3' | 'phase3_complete';
export type VictoryModeKey =
  'full_campaign' | 'phase1_only' | 'mars_scenario' | 'grand_campaign' | 'titan_scenario';
export type ScenarioKitKey = 'mars_start' | 'mars_lesson' | 'titan_start' | 'titan_lesson';
export type DustLevelKey = 'clear' | 'regional' | 'global';
export type TitanWeatherKey = 'haze' | 'methane_rain' | 'cryo_squall';
export type SurfaceLayerKey = 'moon' | 'mars' | 'titan';

export type RelationKey = 'peace' | 'war' | 'alliance';
export type TreatyKey = 'peace' | 'alliance';

export const REJECT_KEYS = [
  'too_many_orders',
  'off_map',
  'not_buildable',
  'occupied',
  'duplicate_target',
  'out_of_range',
  'cannot_afford',
  'not_yours',
  'not_allowed_here',
  'not_orderable',
  'cannot_demolish_base',
  'no_launcher',
  'no_factory',
  'no_shipyard',
  'launcher_busy',
  'slots_full',
  'cargo_pending',
  'lost_contest',
  'bad_target',
  'not_at_war',
  'no_proposal',
  'not_ready',
  'squall_blocked',
] as const;
export type RejectKey = (typeof REJECT_KEYS)[number];

/** Keyed error codes the engine can return (`game.*`, `save.*`, `map_gen.*`, `protocol.*`). */
export type ErrorCode =
  | 'game.invalid_config'
  | 'game.too_many_players'
  | 'game.unknown_player'
  | 'game.not_a_human_seat'
  | 'game.bad_orders'
  | 'game.resolve_failed'
  | 'game.stale_turn'
  | 'game.not_started'
  | 'map_gen.invalid_radius'
  | 'map_gen.invalid_player_count'
  | 'map_gen.no_valid_starts'
  | 'save.bad_format'
  | 'save.version_mismatch'
  | 'save.setup_failed'
  | 'save.replay_failed'
  | 'save.hash_mismatch'
  | 'protocol.version_mismatch';

export type Order =
  | { type: 'build'; kind: BuildingKey; q: number; r: number }
  | { type: 'demolish'; q: number; r: number }
  | { type: 'demolish_mars'; q: number; r: number }
  | { type: 'demolish_titan'; q: number; r: number }
  | { type: 'request_cargo' }
  | { type: 'send_mars_supply' }
  | { type: 'send_titan_supply' }
  | { type: 'launch_colony_ship' }
  | { type: 'launch_titan_expedition' }
  | { type: 'build_mars'; kind: BuildingKey; q: number; r: number }
  | { type: 'build_titan'; kind: BuildingKey; q: number; r: number }
  | { type: 'launch'; kind: SatelliteKey; to: NodeKey }
  | { type: 'propose_treaty'; to: number; kind: TreatyKey }
  | { type: 'accept_treaty'; from: number }
  | { type: 'declare_war'; on: number }
  | { type: 'sabotage'; satellite: number }
  | { type: 'gift_credits'; to: number; amount: number };

export type SeatConfig = 'human' | 'easy' | 'normal' | 'hard';

export interface GameConfig {
  /** Decimal string: a u64 does not fit a JS number. */
  seed: string;
  radius: number;
  players: number;
  seats?: SeatConfig[];
  superpowers?: (SuperpowerKey | null)[];
  /** Lobby team per seat (`null` = alone); teammates share vision and the Mars unlock. */
  teams?: (number | null)[];
  victory_mode?: VictoryModeKey;
  kit?: ScenarioKitKey;
}

export interface StructureMsg {
  kind: BuildingKey;
  owner: number;
  q: number;
  r: number;
  build_left: number;
}

export interface SatelliteMsg {
  id: number;
  owner: number;
  kind: SatelliteKey;
  node: NodeKey;
  arrival_turn: number;
}

export interface RivalMsg {
  id: number;
  team: number;
  superpower: SuperpowerKey;
  phase: PhaseKey;
  goals_done: Record<GoalKey, number | null>;
  mars_goals_done: Record<MarsGoalKey, number | null>;
  titan_goals_done: Record<TitanGoalKey, number | null>;
}

export interface PlayerViewMsg {
  type: 'player_view';
  protocol_version: number;
  viewer: number;
  team: number;
  turn: number;
  victory_mode: VictoryModeKey;
  radius: number;
  /** Five numbers per tile: terrain, light, deposit kind + 1, deposit amount, elevation. Terrain 255 = unknown. */
  tiles: number[];
  /** One character per tile: '1' when currently visible. */
  visible: string;
  own: {
    superpower: SuperpowerKey;
    /** Superpower multipliers (permille) so the UI prices orders exactly like the core. */
    perks: {
      build_cost_permille: number;
      launch_cost_permille: number;
      cargo_cost_permille: number;
      build_turns_bonus: number;
      solar_permille: number;
      mars_cost_permille: number;
      mars_supply_cost_permille: number;
      mars_build_turns_bonus: number;
      mars_ship_cost: Stock;
      titan_cost_permille: number;
      titan_supply_cost_permille: number;
      titan_build_turns_bonus: number;
      titan_drill_turns_bonus: number;
      titan_ship_cost: Stock;
      titan_supply_cost: Stock;
      titan_supply_delay: number;
      titan_supply_via_mars: boolean;
    };
    stock: Stock;
    phase: PhaseKey;
    goals: {
      done: Record<GoalKey, number | null>;
      closed_loop_streak: number;
      shield_streak: number;
    };
    cargo_due: number[];
    last_cargo_turn: number | null;
    last_net: Stock;
    in_shortage: boolean;
    shade: number;
    mars_arrival: number | null;
    mars_life_stock: Stock;
    mars_last_net: Stock;
    mars_in_shortage: boolean;
    mars_supply_due: number[];
    last_mars_supply_turn: number | null;
    mars_goals: {
      done: Record<MarsGoalKey, number | null>;
      foothold_streak: number;
      propellant_exported: number;
      atmo_contributed: number;
    };
    mars_foothold: { streak: number; done: number | null };
    titan_arrival: number | null;
    titan_life_stock: Stock;
    titan_last_net: Stock;
    titan_in_shortage: boolean;
    titan_supply_due: number[];
    last_titan_supply_turn: number | null;
    titan_goals: {
      done: Record<TitanGoalKey, number | null>;
      foothold_streak: number;
      propellant_exported: number;
      ocean_science: number;
    };
    titan_foothold: { streak: number; done: number | null };
    quota: number;
    share_permille: number;
  };
  structures: StructureMsg[];
  satellites: SatelliteMsg[];
  rivals: RivalMsg[];
  climate: { anomaly: number; level: number; penalty_permille: number; thresholds: number[] };
  pioneers: number[];
  mars_winners: number[];
  titan_pioneers: number[];
  titan_winners: number[];
  relations: { a: number; b: number; relation: RelationKey }[];
  proposals: { from: number; to: number; kind: TreatyKey; turn: number }[];
  /** The Mars layer: present once this player's (or teammate's) colony ship has arrived. */
  mars: MarsLayerMsg | null;
  /** The Titan layer: present once this player's (or teammate's) expedition has arrived. */
  titan: TitanLayerMsg | null;
}

export interface MarsLayerMsg {
  layer: 'mars';
  radius: number;
  /** Five numbers per tile, like `PlayerViewMsg.tiles` (terrain 255 = unknown). */
  tiles: number[];
  /** One character per tile: '1' when currently visible. */
  visible: string;
  colonies: { owner: number; q: number; r: number }[];
  structures: StructureMsg[];
  dust_level: DustLevelKey;
  dust_turns_left: number;
  atmosphere: number;
  atmo_global_target: number;
}

export interface TitanLayerMsg {
  layer: 'titan';
  radius: number;
  /** Five numbers per tile, like `PlayerViewMsg.tiles` (terrain 255 = unknown). */
  tiles: number[];
  /** One character per tile: '1' when currently visible. */
  visible: string;
  colonies: { owner: number; q: number; r: number }[];
  structures: StructureMsg[];
  weather: TitanWeatherKey;
  weather_turns_left: number;
  ocean_mapped: number;
  ocean_global_target: number;
  heating_permille: number;
  turbine_permille: number;
  harvester_permille: number;
}

export type GameEvent =
  | { type: 'order_rejected'; player: number; index: number; reason: RejectKey }
  | { type: 'hex_contested'; q: number; r: number; contenders: number[] }
  | { type: 'mars_hex_contested'; q: number; r: number; contenders: number[] }
  | { type: 'titan_hex_contested'; q: number; r: number; contenders: number[] }
  | { type: 'slot_contested'; node: NodeKey; contenders: number[] }
  | { type: 'construction_started'; player: number; kind: BuildingKey; q: number; r: number }
  | { type: 'construction_completed'; player: number; kind: BuildingKey; q: number; r: number }
  | { type: 'structure_demolished'; player: number; kind: BuildingKey; q: number; r: number }
  | { type: 'cargo_requested'; player: number; due: number }
  | { type: 'cargo_delivered'; player: number; permille: number }
  | {
      type: 'satellite_launched';
      player: number;
      id: number;
      kind: SatelliteKey;
      node: NodeKey;
      arrival: number;
    }
  | { type: 'satellite_arrived'; player: number; id: number; kind: SatelliteKey; node: NodeKey }
  | { type: 'life_support_shortage'; player: number; resource: ResourceKey }
  | { type: 'mars_life_support_shortage'; player: number; resource: ResourceKey }
  | { type: 'titan_life_support_shortage'; player: number; resource: ResourceKey }
  | { type: 'climate_threshold'; level: number; severity: number }
  | { type: 'climate_eased'; level: number }
  | { type: 'goal_completed'; player: number; goal: GoalKey }
  | { type: 'phase1_completed'; player: number }
  | { type: 'martian_pioneer'; player: number }
  | { type: 'treaty_proposed'; from: number; to: number; kind: TreatyKey }
  | { type: 'treaty_concluded'; a: number; b: number; kind: TreatyKey }
  | { type: 'war_declared'; by: number; on: number }
  | { type: 'satellite_destroyed'; by: number; owner: number; id: number; node: NodeKey }
  | { type: 'gift_sent'; from: number; to: number; amount: number }
  | { type: 'mars_transit_started'; player: number; arrival: number }
  | { type: 'mars_arrived'; player: number }
  | { type: 'mars_construction_started'; player: number; kind: BuildingKey; q: number; r: number }
  | { type: 'mars_construction_completed'; player: number; kind: BuildingKey; q: number; r: number }
  | { type: 'mars_structure_demolished'; player: number; kind: BuildingKey; q: number; r: number }
  | { type: 'mars_supply_requested'; player: number; due: number }
  | { type: 'mars_supply_delivered'; player: number }
  | { type: 'mars_dust_storm_started'; level: DustLevelKey; duration: number }
  | { type: 'mars_dust_storm_ended' }
  | { type: 'mars_atmosphere_milestone'; level: number }
  | { type: 'mars_goal_completed'; player: number; goal: MarsGoalKey }
  | { type: 'mars_foothold_established'; player: number }
  | { type: 'phase2_completed'; player: number }
  | { type: 'mars_campaign_won'; player: number }
  | { type: 'titan_construction_started'; player: number; kind: BuildingKey; q: number; r: number }
  | {
      type: 'titan_construction_completed';
      player: number;
      kind: BuildingKey;
      q: number;
      r: number;
    }
  | { type: 'titan_structure_demolished'; player: number; kind: BuildingKey; q: number; r: number }
  | { type: 'titan_supply_requested'; player: number; due: number }
  | { type: 'titan_supply_delivered'; player: number }
  | { type: 'titan_weather_changed'; weather: TitanWeatherKey; duration: number }
  | { type: 'titan_ocean_milestone'; level: number }
  | { type: 'titan_goal_completed'; player: number; goal: TitanGoalKey }
  | { type: 'titan_foothold_established'; player: number }
  | { type: 'phase3_completed'; player: number }
  | { type: 'saturnian_pioneer'; player: number }
  | { type: 'titan_campaign_won'; player: number }
  | { type: 'titan_transit_started'; player: number; arrival: number }
  | { type: 'titan_arrived'; player: number }
  | { type: 'reactor_he3_starved'; player: number; layer: SurfaceLayerKey }
  | { type: 'turn_advanced'; turn: number };

export interface TurnResolvedMsg {
  type: 'turn_resolved';
  protocol_version: number;
  resolved: number;
  turn: number;
  /** Events per human seat id (as a string key), already filtered for that seat. */
  events: Record<string, GameEvent[]>;
}

export interface BuildingRule {
  kind: BuildingKey;
  orderable: boolean;
  lunar: boolean;
  mars: boolean;
  titan: boolean;
  cost: Stock;
  build_turns: number;
  output: Stock;
  upkeep: Stock;
}

export interface RulesMsg {
  type: 'rules';
  protocol_version: number;
  rules_version: number;
  buildings: BuildingRule[];
  satellites: { kind: SatelliteKey; cost: Stock; upkeep: Stock }[];
  nodes: { node: NodeKey; slots: number; transit_turns: number }[];
  build_max_range: number;
  vision_radius: number;
  sabotage_cost: Stock;
  mars_buildable: BuildingKey[];
  mars_cost_permille: number;
  mars_foothold_turns: number;
  mars_propellant_export_target: number;
  mars_atmo_player_target: number;
  mars_supply_cost: Stock;
  mars_supply_content: Stock;
  mars_supply_delay: number;
  mars_ship_cost: Stock;
  mars_transit_turns: number;
  titan_buildable: BuildingKey[];
  titan_cost_permille: number;
  titan_foothold_turns: number;
  titan_propellant_export_target: number;
  titan_ocean_player_target: number;
  titan_supply_cost_mars: Stock;
  titan_supply_cost_moon: Stock;
  titan_supply_content: Stock;
  titan_supply_delay_mars: number;
  titan_supply_delay_moon: number;
  titan_ship_cost: Stock;
  titan_transit_turns: number;
  reactor_he3_upkeep: number;
  max_gift: number;
  proposal_ttl: number;
  cargo_cost: Stock;
  cargo_content: Stock;
  cargo_delay: number;
  launchpad_cost: Stock;
  mass_driver_cost: Stock;
  titan_spaceport_launch_cost: Stock;
  shade_per_satellite: number;
  shipyard_modules_required: number;
  closed_loop_turns: number;
  shield_hold_turns: number;
  resources: ResourceKey[];
  superpowers: SuperpowerKey[];
  goals: GoalKey[];
  mars_goals: MarsGoalKey[];
  titan_goals: TitanGoalKey[];
  victory_modes: VictoryModeKey[];
}
