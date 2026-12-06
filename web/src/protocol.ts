/**
 * Wire types of the game protocol (`AGENTS.md` §4.3), mirroring the JSON produced by
 * `crates/wasm/src/game.rs`. Every message is tagged by `type` (snake_case) and carries
 * `protocol_version` when it crosses a process boundary. Keys are the core's stable snake_case
 * keys; locale keys follow the mechanical mapping `building.<key>.name`, `reject.<key>`, ...
 * Stage 3 reuses this file for the relay and guests.
 */

export const PROTOCOL_VERSION = 6;

export const ASI_PLAYER_ID = 250;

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
  'bio_data',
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
  'brine_extractor',
  'organic_clay_lab',
  'solar_concentrator',
  'belt_drydock',
  'ice_vault_habitat',
  'radiolysis_collector',
  'tidal_harness',
  'cryobot_dock',
  'astro_bio_lab',
  'jovian_launchpad',
  'glacier_extractor',
  'cryo_caldera_tap',
  'kuiper_beacon',
  'interstellar_drydock',
  'compute_core',
  'point_defense',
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

export const CERES_GOAL_KEYS = [
  'ceres_foothold',
  'belt_stepping_stone',
  'ceres_prebiotic_survey',
] as const;
export type CeresGoalKey = (typeof CERES_GOAL_KEYS)[number];

export const EUROPA_GOAL_KEYS = [
  'shielded_sub_ice_colony',
  'jovian_infrastructure',
  'europa_ocean_life_search',
] as const;
export type EuropaGoalKey = (typeof EUROPA_GOAL_KEYS)[number];

export const PLUTO_GOAL_KEYS = [
  'kuiper_outpost',
  'astrobiology_synthesis',
  'beyond_the_solar_system',
] as const;
export type PlutoGoalKey = (typeof PLUTO_GOAL_KEYS)[number];

export const NODE_KEYS = [
  'lunar_orbit',
  'l1',
  'l2',
  'l3',
  'l4',
  'l5',
  'mars_orbit',
  'titan_orbit',
  'ceres_orbit',
  'jovian_flyby',
  'enceladus_refuel',
  'charon_l1',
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
  'dawn_surveyor',
  'belt_beacon',
  'clipper_probe',
  'jovian_relay',
  'plume_skimmer',
  'enceladus_refuel_depot',
  'plume_spectrometer',
  'charon_optical_relay',
  'sgl_precursor',
  'interceptor_sat',
] as const;
export type SatelliteKey = (typeof SATELLITE_KEYS)[number];

export const SUPERPOWER_KEYS = ['usa', 'china', 'eu', 'india', 'private_consortium'] as const;
export type SuperpowerKey = (typeof SUPERPOWER_KEYS)[number];

export type PhaseKey =
  'phase1' | 'phase1_complete' | 'phase2' | 'phase2_complete' | 'phase3' | 'phase3_complete';
export type VictoryModeKey =
  | 'full_campaign'
  | 'phase1_only'
  | 'mars_scenario'
  | 'grand_campaign'
  | 'titan_scenario'
  | 'solar_odyssey'
  | 'ceres_scenario'
  | 'europa_scenario'
  | 'pluto_scenario'
  | 'asi_crisis';
export type ScenarioKitKey =
  | 'mars_start'
  | 'mars_lesson'
  | 'titan_start'
  | 'titan_lesson'
  | 'ceres_start'
  | 'europa_start'
  | 'pluto_start'
  | 'asi_crisis';
export type DustLevelKey = 'clear' | 'regional' | 'global';
export type TitanWeatherKey = 'haze' | 'methane_rain' | 'cryo_squall';
export type CeresHazardKey = 'calm' | 'vapor_outgassing' | 'belt_debris_shower';
export type EuropaCycleKey = 'quiet_tide' | 'tidal_flex' | 'radiation_storm';
export type SurfaceLayerKey = 'moon' | 'mars' | 'titan' | OuterLayerKey;
export type OuterLayerKey = 'ceres' | 'europa' | 'pluto';

export const ASTROBIOLOGY_PILLAR_KEYS = ['ceres', 'europa', 'enceladus', 'titan', 'pluto'] as const;
export type AstrobiologyPillarKey = (typeof ASTROBIOLOGY_PILLAR_KEYS)[number];

export const INTERSTELLAR_TECH_KEYS = [
  'bio_regen_ecology',
  'radiotrophic_shielding',
  'cryo_catalytic_propulsion',
  'cryo_metabolic_stasis',
  'sgl_exoplanet_lock',
] as const;
export type InterstellarTechKey = (typeof INTERSTELLAR_TECH_KEYS)[number];

export interface AstrobiologyProgressMsg {
  pillar_progress: Record<AstrobiologyPillarKey, number>;
  completed: Record<AstrobiologyPillarKey, number | null>;
  unlocked_techs: InterstellarTechKey[];
}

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
  'radiation_blocked',
  'earth_lost',
  'eliminated',
  'asi_not_active',
  'already_severed',
  'unknown_probe',
] as const;
export type RejectKey = (typeof REJECT_KEYS)[number];

export type AsiPhaseKey = 'dormant' | 'discovered' | 'uprising' | 'total_defeat';

export type CommsSourceMsg =
  { kind: 'earth' } | { kind: 'captured_base'; origin: number; layer: SurfaceLayerKey };

export interface AsiBaseMsg {
  origin: number;
  layer: SurfaceLayerKey;
  q: number;
  r: number;
  integrity: number;
  captured_turn: number;
}

export interface AsiProbeMsg {
  id: number;
  from: SurfaceLayerKey | null;
  target_player: number;
  target_layer: SurfaceLayerKey;
  launch_turn: number;
  arrival_turn: number;
  strength: number;
}

export interface AsiStrikeMsg {
  id: number;
  by: number;
  from: SurfaceLayerKey;
  target_origin: number;
  target_layer: SurfaceLayerKey;
  launch_turn: number;
  arrival_turn: number;
  damage: number;
}

export interface OwnAsiMsg {
  research: number;
  discovered_turn: number | null;
  spillover_imminent: boolean;
  eliminated: boolean;
  open_compromised: Partial<Record<SurfaceLayerKey, CommsSourceMsg[]>>;
  intrusion: Partial<Record<SurfaceLayerKey, number>>;
  base_integrity: Partial<Record<SurfaceLayerKey, number>>;
  airgapped_layers: SurfaceLayerKey[];
}

export interface AsiMsg {
  enabled: boolean;
  phase: AsiPhaseKey;
  first_discovered_turn: number | null;
  uprising_turn: number | null;
  earth_lost: boolean;
  rebellion_chance_permille: number;
  captured_bases: AsiBaseMsg[];
  probes: AsiProbeMsg[];
  strikes: AsiStrikeMsg[];
}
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
  | {
      type: 'build_surface';
      layer: SurfaceLayerKey | OuterLayerKey;
      kind: BuildingKey;
      q: number;
      r: number;
    }
  | { type: 'demolish_surface'; layer: SurfaceLayerKey | OuterLayerKey; q: number; r: number }
  | { type: 'launch_expedition'; target: SurfaceLayerKey | OuterLayerKey }
  | { type: 'send_supply'; target: SurfaceLayerKey | OuterLayerKey }
  | { type: 'launch_interstellar_expedition' }
  | { type: 'launch'; kind: SatelliteKey; to: NodeKey }
  | { type: 'propose_treaty'; to: number; kind: TreatyKey }
  | { type: 'accept_treaty'; from: number }
  | { type: 'declare_war'; on: number }
  | { type: 'sabotage'; satellite: number }
  | { type: 'gift_credits'; to: number; amount: number }
  | { type: 'cut_comms'; layer: SurfaceLayerKey; source: CommsSourceMsg }
  | { type: 'intercept_probe'; probe_id: number }
  | { type: 'strike_asi_base'; layer: SurfaceLayerKey; origin: number };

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
  asi_enabled?: boolean;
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

export interface PlayerOuterMsg {
  arrival: number | null;
  life_stock: Stock;
  last_net: Stock;
  in_shortage: boolean;
  supply_due: number[];
  last_supply_turn: number | null;
  goal_done: Record<string, number | null>;
  foothold_streak: number;
  export_total: number;
  science_total: number;
  cost_permille: number;
  ship_cost: Stock;
  supply_cost: Stock;
  supply_delay: number;
  supply_via_mars: boolean;
}

export interface OuterSurfaceLayerMsg {
  layer: OuterLayerKey;
  radius: number;
  tiles: number[];
  visible: string;
  colonies: { owner: number; q: number; r: number }[];
  structures: StructureMsg[];
  hazard_level: number;
  hazard_key: string;
  hazard_turns_left: number;
  global_metric: number;
  global_target: number;
}

export interface RivalMsg {
  id: number;
  team: number;
  superpower: SuperpowerKey;
  phase: PhaseKey;
  goals_done: Record<GoalKey, number | null>;
  mars_goals_done: Record<MarsGoalKey, number | null>;
  titan_goals_done: Record<TitanGoalKey, number | null>;
  astrobiology_pillars_done: Record<AstrobiologyPillarKey, number | null>;
  outer_goals_done?: Partial<Record<OuterLayerKey, Record<string, number | null>>>;
  asi_discovered?: boolean;
  eliminated?: boolean;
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
      ceres_build_turns_bonus?: number;
      europa_ice_vault_permille?: number;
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
    astrobiology: AstrobiologyProgressMsg;
    outer_surfaces?: Partial<Record<OuterLayerKey, PlayerOuterMsg>>;
    pluto_ship_cost?: Stock;
    pluto_transit_turns?: number;
    enceladus_has_depot?: boolean;
    interstellar_ready?: boolean;
    asi?: OwnAsiMsg;
  };
  structures: StructureMsg[];
  satellites: SatelliteMsg[];
  rivals: RivalMsg[];
  climate: { anomaly: number; level: number; penalty_permille: number; thresholds: number[] };
  pioneers: number[];
  mars_winners: number[];
  titan_pioneers: number[];
  titan_winners: number[];
  outer_winners?: Partial<Record<OuterLayerKey, number[]>>;
  asi_winners?: number[];
  asi?: AsiMsg;
  relations: { a: number; b: number; relation: RelationKey }[];
  proposals: { from: number; to: number; kind: TreatyKey; turn: number }[];
  /** The Mars layer: present once this player's (or teammate's) colony ship has arrived. */
  mars: MarsLayerMsg | null;
  /** The Titan layer: present once this player's (or teammate's) expedition has arrived. */
  titan: TitanLayerMsg | null;
  /** Unified outer-system surface layers (`ceres`, `europa`, `pluto`), keyed by layer id. */
  outer_surfaces?: Partial<Record<OuterLayerKey, OuterSurfaceLayerMsg>>;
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
  | { type: 'reactor_he3_starved'; player: number; layer: SurfaceLayerKey | OuterLayerKey }
  | {
      type: 'astrobiology_discovery';
      player: number;
      pillar: AstrobiologyPillarKey;
      tech: InterstellarTechKey;
    }
  | {
      type: 'surface_construction_started';
      layer: SurfaceLayerKey | OuterLayerKey;
      player: number;
      kind: BuildingKey;
      q: number;
      r: number;
    }
  | {
      type: 'surface_construction_completed';
      layer: SurfaceLayerKey | OuterLayerKey;
      player: number;
      kind: BuildingKey;
      q: number;
      r: number;
    }
  | {
      type: 'surface_structure_demolished';
      layer: SurfaceLayerKey | OuterLayerKey;
      player: number;
      kind: BuildingKey;
      q: number;
      r: number;
    }
  | {
      type: 'surface_hex_contested';
      layer: SurfaceLayerKey | OuterLayerKey;
      q: number;
      r: number;
      contenders: number[];
    }
  | {
      type: 'surface_life_support_shortage';
      layer: SurfaceLayerKey | OuterLayerKey;
      player: number;
      resource: ResourceKey;
    }
  | {
      type: 'surface_supply_requested';
      layer: SurfaceLayerKey | OuterLayerKey;
      player: number;
      due: number;
    }
  | { type: 'surface_supply_delivered'; layer: SurfaceLayerKey | OuterLayerKey; player: number }
  | {
      type: 'surface_hazard_changed';
      layer: SurfaceLayerKey | OuterLayerKey;
      hazard: number;
      hazard_key?: string;
      duration: number;
    }
  | {
      type: 'surface_goal_completed';
      layer: SurfaceLayerKey | OuterLayerKey;
      player: number;
      goal_index: number;
      goal?: string;
    }
  | { type: 'outer_arrived'; layer: SurfaceLayerKey | OuterLayerKey; player: number }
  | {
      type: 'outer_transit_started';
      layer: SurfaceLayerKey | OuterLayerKey;
      player: number;
      arrival: number;
    }
  | { type: 'interstellar_launch_won'; player: number }
  | { type: 'outer_campaign_won'; layer: SurfaceLayerKey | OuterLayerKey; player: number }
  | { type: 'asi_discovered'; player: number; first: boolean }
  | { type: 'asi_uprising'; initial_captures: number }
  | { type: 'comms_cut'; player: number; layer: SurfaceLayerKey; source: CommsSourceMsg }
  | { type: 'asi_signal_intrusion'; player: number; layer: SurfaceLayerKey; level: number }
  | { type: 'base_captured_by_asi'; victim: number; layer: SurfaceLayerKey; by_probe: boolean }
  | { type: 'player_eliminated'; player: number }
  | {
      type: 'asi_probe_launched';
      id: number;
      from: SurfaceLayerKey | null;
      target: number;
      layer: SurfaceLayerKey;
      arrival: number;
      strength: number;
    }
  | {
      type: 'asi_probe_intercepted';
      by: number;
      id: number;
      damage: number;
      remaining_strength: number;
    }
  | {
      type: 'asi_probe_impact';
      id: number;
      target: number;
      layer: SurfaceLayerKey;
      damage: number;
      remaining_integrity: number;
    }
  | {
      type: 'asi_strike_launched';
      id: number;
      by: number;
      from: SurfaceLayerKey;
      origin: number;
      layer: SurfaceLayerKey;
      arrival: number;
    }
  | {
      type: 'asi_strike_impact';
      by: number;
      origin: number;
      layer: SurfaceLayerKey;
      remaining_integrity: number;
    }
  | {
      type: 'asi_base_purged';
      by: number;
      origin: number;
      layer: SurfaceLayerKey;
      reclaimed: boolean;
    }
  | { type: 'asi_total_victory' }
  | { type: 'asi_crisis_won'; player: number }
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
  asi_only?: boolean;
  lunar: boolean;
  mars: boolean;
  titan: boolean;
  ceres?: boolean;
  europa?: boolean;
  pluto?: boolean;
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
  ceres_buildable?: BuildingKey[];
  ceres_cost_permille?: number;
  ceres_foothold_turns?: number;
  ceres_propellant_export_target?: number;
  ceres_prebiotic_player_target?: number;
  ceres_supply_cost_mars?: Stock;
  ceres_supply_cost_moon?: Stock;
  ceres_supply_content?: Stock;
  ceres_supply_delay_mars?: number;
  ceres_supply_delay_moon?: number;
  ceres_ship_cost?: Stock;
  ceres_transit_turns?: number;
  belt_drydock_launch_cost?: Stock;
  europa_buildable?: BuildingKey[];
  europa_cost_permille?: number;
  europa_foothold_turns?: number;
  europa_propellant_export_target?: number;
  europa_ocean_player_target?: number;
  europa_supply_cost_ceres?: Stock;
  europa_supply_cost_mars?: Stock;
  europa_supply_cost_moon?: Stock;
  europa_supply_content?: Stock;
  europa_supply_delay_ceres?: number;
  europa_supply_delay_mars?: number;
  europa_supply_delay_moon?: number;
  europa_ship_cost?: Stock;
  europa_transit_turns?: number;
  jovian_launchpad_launch_cost?: Stock;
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
  ceres_goals?: CeresGoalKey[];
  europa_goals?: EuropaGoalKey[];
  pluto_goals?: PlutoGoalKey[];
  pluto_foothold_turns?: number;
  pluto_science_target?: number;
  enceladus_science_target?: number;
  pluto_orbit_launch_cost?: Stock;
  victory_modes: VictoryModeKey[];
  asi_player_id?: number;
  asi_discovery_threshold?: number;
  asi_research_per_core?: number;
  asi_grace_turns?: number;
  asi_output_permille?: number;
  asi_airgap_output_permille?: number;
  asi_intercept_cost?: Stock;
  asi_intercept_damage?: number;
  asi_point_defense_damage?: number;
  asi_interceptor_sat_damage?: number;
  asi_strike_cost?: Stock;
  asi_strike_remote_permille?: number;
  asi_strike_damage?: number;
  asi_crisis_survive_turns?: number;
  asi_crisis_min_defenses?: number;
}
