//! The complete game state. It only changes through [`crate::turn::resolve_turn`].

use std::collections::BTreeMap;

use crate::asi::{AsiState, PlayerAsiState};
use crate::astrobiology::AstrobiologyProgress;
use crate::ceres_climate::CeresHazard;
use crate::data::ceres_climate as ceres_tables;
use crate::data::climate;
use crate::data::kits::{apply_kit, ScenarioKit, VictoryMode};
use crate::data::mapgen as mk;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::data::superpowers::Superpower;
use crate::data::titan_climate as titan_tables;
use crate::diplomacy::{pair, Proposal, Relation};
use crate::goals::{GoalProgress, MarsGoalProgress, PlayerPhase, TitanGoalProgress};
use crate::hash::Fnv1a64;
use crate::hex::HexCoord;
use crate::ids::{PlayerId, TeamId};
use crate::layer::LayerId;
use crate::map::LunarMap;
use crate::mapgen::{generate, MapGenError, MapParams};
use crate::mars_climate::DustLevel;
use crate::resources::Stock;
use crate::rng::Pcg32;
use crate::titan_climate::TitanWeather;

/// Kind of structure on the map. Codes are stable (saves, hashes, locale keys `building.<name>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum StructureKind {
    /// A player's founding base.
    Base = 0,
    /// A cheap territory-extending outpost.
    Outpost = 1,
    /// Houses crew (consumes life support).
    Habitat = 2,
    /// Produces energy (doubled on eternal light, reduced during Mars dust storms).
    SolarArray = 3,
    /// Mines water ice.
    IceMiner = 4,
    /// Turns water into oxygen and propellant.
    Electrolyzer = 5,
    /// Produces food.
    Greenhouse = 6,
    /// Mines minerals from a mineral deposit.
    RegolithMine = 7,
    /// Extracts helium-3 from a deposit.
    He3Extractor = 8,
    /// Manufactures satellites.
    Factory = 9,
    /// Launches satellites using propellant.
    Launchpad = 10,
    /// Launches satellites cheaply using energy (goal 2).
    MassDriver = 11,
    /// Assembles Mars ship modules.
    Shipyard = 12,
    /// Extracts oxygen from Mars's CO₂ atmosphere.
    MoxiePlant = 13,
    /// Synthesizes rocket propellant from water and Martian CO₂.
    SabatierPlant = 14,
    /// Taps Martian geothermal vents for storm-proof energy.
    GeothermalPlant = 15,
    /// Burns lunar Helium-3 for high-output storm-proof energy on Mars.
    Reactor = 16,
    /// Launches propellant exports from Mars into orbit.
    MarsLaunchpad = 17,
    /// Thickens the Martian atmosphere for terraforming.
    AtmoProcessor = 18,
    /// Extracts liquid methane/ethane (`Hydrocarbons`) from Titan's lakes and seas.
    MethaneHarvester = 19,
    /// Refines `Hydrocarbons` on tholin dunes into structural polymer `Minerals` and `Credits`.
    TholinRefinery = 20,
    /// Generates dense-air wind `Energy` on Titan (output rises during storms).
    CryoTurbine = 21,
    /// Steady storm-proof radioisotope power on Titan (no Helium-3 needed).
    RtgArray = 22,
    /// Rotorcraft survey base on Titan; expands vision and maps the subsurface ocean.
    AeroHub = 23,
    /// Cryovolcanic fracture drill on Titan; extracts `Water` and advances subsurface ocean science.
    OceanDrill = 24,
    /// Refines/exports Titan hydrocarbon `Propellant` and launches `TitanOrbit` satellites.
    TitanSpaceport = 25,
    /// Taps Occator-style subsurface brine domes on Ceres for `Water`, salt `Minerals`, and `BioData`.
    BrineExtractor = 26,
    /// Processes Ernutet-style organic-bearing clays on Ceres for `Food`, `Credits`, and `BioData`.
    OrganicClayLab = 27,
    /// Concentrates weak 2.77 AU Main Belt sunlight into steady `Energy` on Ceres.
    SolarConcentrator = 28,
    /// Low-gravity 0.029 g drydock on Ceres exporting outer-system `Propellant` and launching `CeresOrbit` probes.
    BeltDrydock = 29,
    /// Radiation-shielded sub-ice habitat on Europa (`-35%` RadiationStorm upkeep penalty).
    IceVaultHabitat = 30,
    /// Collects surface H₂O₂ / O₂ produced by Jovian radiolysis of Europa's water ice (`Oxygen`).
    RadiolysisCollector = 31,
    /// Anchored to tidally flexed `LineaeCrack` ridges on Europa (`Energy` surges during `TidalFlex`).
    TidalHarness = 32,
    /// Melts through `PlumeVent` fractures into Europa's subsurface ocean (`Water`, `BioData`, science).
    CryobotDock = 33,
    /// Sub-ice wet laboratory studying Europa's brines and hydrothermal chemistry (`BioData`, science).
    AstroBioLab = 34,
    /// Radiation-hardened launchpad on Europa exporting `Propellant`/`BioData` and launching `JovianFlyby` craft.
    JovianLaunchpad = 35,
    /// Extracts volatile ice at a glacier margin.
    GlacierExtractor = 36,
    /// Produces water, power, and research at cryovolcanic calderas.
    CryoCalderaTap = 37,
    /// Reduces Pluto logistics costs and launches local orbital craft.
    KuiperBeacon = 38,
    /// Builds the interstellar expedition after astrobiology synthesis.
    InterstellarDrydock = 39,
    /// Advances Artificial Super Intelligence (ASI) research on any surface.
    ComputeCore = 40,
    /// Intercepts incoming ASI physical probes targeting this base.
    PointDefense = 41,
}

impl StructureKind {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Stable snake_case key; locale keys are `building.<key>.name` / `.desc`.
    pub const fn key(self) -> &'static str {
        match self {
            StructureKind::Base => "base",
            StructureKind::Outpost => "outpost",
            StructureKind::Habitat => "habitat",
            StructureKind::SolarArray => "solar_array",
            StructureKind::IceMiner => "ice_miner",
            StructureKind::Electrolyzer => "electrolyzer",
            StructureKind::Greenhouse => "greenhouse",
            StructureKind::RegolithMine => "regolith_mine",
            StructureKind::He3Extractor => "he3_extractor",
            StructureKind::Factory => "factory",
            StructureKind::Launchpad => "launchpad",
            StructureKind::MassDriver => "mass_driver",
            StructureKind::Shipyard => "shipyard",
            StructureKind::MoxiePlant => "moxie_plant",
            StructureKind::SabatierPlant => "sabatier_plant",
            StructureKind::GeothermalPlant => "geothermal_plant",
            StructureKind::Reactor => "reactor",
            StructureKind::MarsLaunchpad => "mars_launchpad",
            StructureKind::AtmoProcessor => "atmo_processor",
            StructureKind::MethaneHarvester => "methane_harvester",
            StructureKind::TholinRefinery => "tholin_refinery",
            StructureKind::CryoTurbine => "cryo_turbine",
            StructureKind::RtgArray => "rtg_array",
            StructureKind::AeroHub => "aero_hub",
            StructureKind::OceanDrill => "ocean_drill",
            StructureKind::TitanSpaceport => "titan_spaceport",
            StructureKind::BrineExtractor => "brine_extractor",
            StructureKind::OrganicClayLab => "organic_clay_lab",
            StructureKind::SolarConcentrator => "solar_concentrator",
            StructureKind::BeltDrydock => "belt_drydock",
            StructureKind::IceVaultHabitat => "ice_vault_habitat",
            StructureKind::RadiolysisCollector => "radiolysis_collector",
            StructureKind::TidalHarness => "tidal_harness",
            StructureKind::CryobotDock => "cryobot_dock",
            StructureKind::AstroBioLab => "astro_bio_lab",
            StructureKind::JovianLaunchpad => "jovian_launchpad",
            StructureKind::GlacierExtractor => "glacier_extractor",
            StructureKind::CryoCalderaTap => "cryo_caldera_tap",
            StructureKind::KuiperBeacon => "kuiper_beacon",
            StructureKind::InterstellarDrydock => "interstellar_drydock",
            StructureKind::ComputeCore => "compute_core",
            StructureKind::PointDefense => "point_defense",
        }
    }

    /// Kind from its code.
    pub fn from_code(c: u8) -> Option<StructureKind> {
        crate::data::buildings::ALL
            .iter()
            .copied()
            .find(|k| k.code() == c)
    }
}

/// A structure on a planetary surface (Moon or Mars).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Structure {
    /// What it is.
    pub kind: StructureKind,
    /// Who owns it.
    pub owner: PlayerId,
    /// Where it stands.
    pub coord: HexCoord,
    /// Turns of construction left; the structure works only at 0.
    pub build_left: u8,
}

impl Structure {
    /// Whether construction is finished.
    pub const fn operational(&self) -> bool {
        self.build_left == 0
    }
}

/// A satellite, either in flight or on station.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Satellite {
    /// Owner.
    pub owner: PlayerId,
    /// What it is.
    pub kind: SatelliteKind,
    /// Destination node (it occupies a slot from launch).
    pub node: OrbitalNode,
    /// First turn on which it counts as arrived.
    pub arrival_turn: u32,
}

/// Authoritative per-planet state for unified outer-system surfaces (`Ceres`, `Europa`, `Pluto`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceMapState {
    /// Hex surface map.
    pub map: LunarMap,
    /// Colony site of each player whose expedition has arrived.
    pub colonies: BTreeMap<PlayerId, HexCoord>,
    /// Structures standing on this surface, keyed by coordinate.
    pub structures: BTreeMap<HexCoord, Structure>,
    /// Current surface hazard/cycle code (0 = calm/baseline).
    pub hazard_level: u8,
    /// Remaining turns of the active hazard/cycle event.
    pub hazard_turns_left: u8,
    /// Minimum calm turns before the next hazard transition.
    pub hazard_cooldown: u8,
    /// Total turns this surface has been active for at least one player.
    pub active_turns: u32,
    /// Shared global science/progress meter for this body.
    pub global_metric: i64,
}

impl SurfaceMapState {
    /// Creates an empty surface map state with default hazard counters.
    pub fn new(map: LunarMap) -> Self {
        Self {
            map,
            colonies: BTreeMap::new(),
            structures: BTreeMap::new(),
            hazard_level: 0,
            hazard_turns_left: 0,
            hazard_cooldown: 0,
            active_turns: 0,
            global_metric: 0,
        }
    }

    /// Mixes this surface's state into a deterministic hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u64(self.map.state_hash());
        for (p, c) in &self.colonies {
            h.write_u8(p.0);
            c.hash_into(h);
        }
        for s in self.structures.values() {
            h.write_u8(s.kind.code());
            h.write_u8(s.owner.0);
            h.write_u8(s.build_left);
            s.coord.hash_into(h);
        }
        h.write_u8(self.hazard_level);
        h.write_u8(self.hazard_turns_left);
        h.write_u8(self.hazard_cooldown);
        h.write_u32(self.active_turns);
        h.write_i64(self.global_metric);
    }
}

/// Per-player state for one unified outer-system surface (`Ceres`, `Europa`, `Pluto`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PlayerSurfaceState {
    /// Turn on which the expedition reaches this surface, once launched.
    pub arrival: Option<u32>,
    /// Surface-local life-support buffer (`Oxygen`, `Water`, `Food`, `Energy`).
    pub life_stock: Stock,
    /// Net production minus upkeep of the last resolved turn.
    pub last_net: Stock,
    /// Whether life support ran dry on the last resolved turn.
    pub in_shortage: bool,
    /// Delivery turns of supply pods in flight, ascending.
    pub supply_due: Vec<u32>,
    /// Last turn a supply pod arrived.
    pub last_supply_turn: Option<u32>,
    /// Hexes ever seen on this surface, indexed like `map.tiles()`.
    pub explored: Vec<bool>,
    /// Turn each of the 3 surface goals was completed.
    pub goal_done: [Option<u32>; 3],
    /// Consecutive self-sufficient turns without supply pods.
    pub foothold_streak: u8,
    /// Cumulative surface logistics export or propulsion contribution.
    pub export_total: i64,
    /// Cumulative surface astrobiology/science contribution.
    pub science_total: i64,
    /// Whether the colony has survived the surface's signature hazard without shortage.
    pub survived_hazard: bool,
}

impl PlayerSurfaceState {
    /// Mixes per-player surface state into a deterministic hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u32(self.arrival.unwrap_or(0));
        self.life_stock.hash_into(h);
        self.last_net.hash_into(h);
        h.write_u8(u8::from(self.in_shortage));
        for d in &self.supply_due {
            h.write_u32(*d);
        }
        h.write_u32(self.last_supply_turn.unwrap_or(0));
        for e in &self.explored {
            h.write_u8(u8::from(*e));
        }
        for g in &self.goal_done {
            h.write_u32(g.unwrap_or(0));
        }
        h.write_u8(self.foothold_streak);
        h.write_i64(self.export_total);
        h.write_i64(self.science_total);
        h.write_u8(u8::from(self.survived_hazard));
    }
}

/// Per-player state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    /// Seat id.
    pub id: PlayerId,
    /// Team (each player alone in the launch mode).
    pub team: TeamId,
    /// Chosen superpower.
    pub superpower: Superpower,
    /// Strategic and lunar stockpile.
    pub stock: Stock,
    /// Campaign phase.
    pub phase: PlayerPhase,
    /// Phase 1 goal progress.
    pub goals: GoalProgress,
    /// Delivery turns of Earth cargo in flight, ascending.
    pub cargo_due: Vec<u32>,
    /// Last turn an Earth cargo arrived.
    pub last_cargo_turn: Option<u32>,
    /// Net production minus upkeep of the last resolved turn on the Moon/orbit ledger.
    pub last_net: Stock,
    /// Whether a lunar life-support resource ran dry on the last resolved turn.
    pub in_shortage: bool,
    /// Active shade the player contributed on the last resolved turn.
    pub shade: i64,
    /// Turn on which the colony ship reaches Mars, once launched.
    pub mars_arrival: Option<u32>,
    /// Mars-local life-support buffer (`Oxygen`, `Water`, `Food`, `Energy`).
    pub mars_life_stock: Stock,
    /// Net Mars production minus upkeep of the last resolved turn.
    pub mars_last_net: Stock,
    /// Whether Mars life support ran dry on the last resolved turn.
    pub mars_in_shortage: bool,
    /// Delivery turns of Mars supply pods in flight, ascending.
    pub mars_supply_due: Vec<u32>,
    /// Last turn a Mars supply pod arrived.
    pub last_mars_supply_turn: Option<u32>,
    /// Phase 2 (Mars) goal progress.
    pub mars_goals: MarsGoalProgress,
    /// Hexes ever seen on the Moon, indexed like `map.tiles()`.
    pub explored: Vec<bool>,
    /// Hexes ever seen on Mars, indexed like `mars.tiles()`.
    pub mars_explored: Vec<bool>,
    /// Turn on which the Titan expedition reaches Titan, once launched.
    pub titan_arrival: Option<u32>,
    /// Titan-local life-support buffer (`Oxygen`, `Water`, `Food`, `Energy`).
    pub titan_life_stock: Stock,
    /// Net Titan production minus upkeep of the last resolved turn.
    pub titan_last_net: Stock,
    /// Whether Titan life support ran dry on the last resolved turn.
    pub titan_in_shortage: bool,
    /// Delivery turns of Titan supply pods in flight, ascending.
    pub titan_supply_due: Vec<u32>,
    /// Last turn a Titan supply pod arrived.
    pub last_titan_supply_turn: Option<u32>,
    /// Phase 3 (Titan) goal progress.
    pub titan_goals: TitanGoalProgress,
    /// Hexes ever seen on Titan, indexed like `titan.tiles()`.
    pub titan_explored: Vec<bool>,
    /// Astrobiology search progress and unlocked interstellar technologies.
    pub astrobiology: AstrobiologyProgress,
    /// Unified outer-system surface states (`Ceres`, `Europa`, `Pluto`).
    pub outer_surfaces: BTreeMap<LayerId, PlayerSurfaceState>,
    /// ASI discovery, quarantine, and base-integrity state.
    pub asi: PlayerAsiState,
}

/// Parameters for a new game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSetup {
    /// Master seed.
    pub seed: u64,
    /// Lunar map radius.
    pub radius: u32,
    /// Number of players.
    pub players: u8,
    /// Superpower per seat; `None` assigns them round-robin by seat.
    pub superpowers: [Option<Superpower>; rules::MAX_PLAYERS],
    /// Lobby team per seat; seats with the same number are permanent teammates, `None` stands alone.
    pub teams: [Option<u8>; rules::MAX_PLAYERS],
    /// Victory condition for the match.
    pub victory_mode: VictoryMode,
    /// Optional deterministic scenario starting kit (ADR 0006).
    pub kit: Option<ScenarioKit>,
    /// Whether the ASI discovery and uprising crisis mechanic is enabled.
    pub asi_enabled: bool,
}

impl GameSetup {
    /// Default-size game with automatic superpowers and full campaign victory.
    pub const fn standard(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
            victory_mode: VictoryMode::FullCampaign,
            kit: None,
            asi_enabled: false,
        }
    }

    /// Returns a copy with `asi_enabled` toggled.
    pub const fn with_asi(mut self, enabled: bool) -> GameSetup {
        self.asi_enabled = enabled;
        self
    }

    /// Standalone Mars scenario starting directly on Mars with balanced lunar infrastructure.
    pub const fn mars_scenario(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
            victory_mode: VictoryMode::MarsScenario,
            kit: Some(ScenarioKit::MarsStart),
            asi_enabled: false,
        }
    }

    /// Full three-phase campaign (Moon → Mars → Titan).
    pub const fn grand_campaign(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
            victory_mode: VictoryMode::GrandCampaign,
            kit: None,
            asi_enabled: false,
        }
    }

    /// Standalone Titan scenario starting directly on Titan with mature Moon and Mars bases.
    pub const fn titan_scenario(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
            victory_mode: VictoryMode::TitanScenario,
            kit: Some(ScenarioKit::TitanStart),
            asi_enabled: false,
        }
    }

    /// Full Solar Odyssey campaign (Moon -> Mars -> Ceres -> Europa -> Enceladus -> Titan -> Pluto).
    pub const fn solar_odyssey(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
            victory_mode: VictoryMode::SolarOdyssey,
            kit: None,
            asi_enabled: false,
        }
    }

    /// Standalone Ceres scenario starting directly on Ceres with mature Moon and Mars bases.
    pub const fn ceres_scenario(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
            victory_mode: VictoryMode::CeresScenario,
            kit: Some(ScenarioKit::CeresStart),
            asi_enabled: false,
        }
    }

    /// Standalone Europa scenario starting directly on Europa with mature inner/Ceres infrastructure.
    pub const fn europa_scenario(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
            victory_mode: VictoryMode::EuropaScenario,
            kit: Some(ScenarioKit::EuropaStart),
            asi_enabled: false,
        }
    }

    /// Standalone ASI Discovery & Uprising crisis scenario.
    pub const fn asi_crisis(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
            victory_mode: VictoryMode::AsiCrisis,
            kit: Some(ScenarioKit::AsiCrisis),
            asi_enabled: true,
        }
    }

    /// Effective starting kit (`MarsScenario`/`TitanScenario`/`CeresScenario`/`EuropaScenario`/`AsiCrisis` default to their start kits if `kit` is `None`).
    pub const fn effective_kit(&self) -> Option<ScenarioKit> {
        match (self.kit, self.victory_mode) {
            (Some(k), _) => Some(k),
            (None, VictoryMode::MarsScenario) => Some(ScenarioKit::MarsStart),
            (None, VictoryMode::TitanScenario) => Some(ScenarioKit::TitanStart),
            (None, VictoryMode::CeresScenario) => Some(ScenarioKit::CeresStart),
            (None, VictoryMode::EuropaScenario) => Some(ScenarioKit::EuropaStart),
            (None, VictoryMode::PlutoScenario) => Some(ScenarioKit::PlutoStart),
            (None, VictoryMode::AsiCrisis) => Some(ScenarioKit::AsiCrisis),
            (None, _) => None,
        }
    }
}

/// Why a game could not be created. Codes, not text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    /// Map generation failed.
    Map(MapGenError),
    /// More players than `MAX_PLAYERS`.
    TooManyPlayers,
}

/// The authoritative game state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub(crate) turn: u32,
    pub(crate) victory_mode: VictoryMode,
    pub(crate) kit: Option<ScenarioKit>,
    pub(crate) players: Vec<PlayerState>,
    pub(crate) structures: BTreeMap<HexCoord, Structure>,
    pub(crate) satellites: BTreeMap<u32, Satellite>,
    pub(crate) next_satellite: u32,
    pub(crate) anomaly: i64,
    pub(crate) climate_level: u8,
    pub(crate) climate_penalty: i64,
    pub(crate) pioneers: Vec<PlayerId>,
    pub(crate) mars_winners: Vec<PlayerId>,
    pub(crate) titan_pioneers: Vec<PlayerId>,
    pub(crate) titan_winners: Vec<PlayerId>,
    pub(crate) relations: BTreeMap<(TeamId, TeamId), Relation>,
    pub(crate) proposals: Vec<Proposal>,
    pub(crate) map: LunarMap,
    /// The Mars surface, generated from the seed; `None` if no fair map existed.
    pub(crate) mars: Option<LunarMap>,
    /// Colony of each player whose ship has arrived on Mars.
    pub(crate) mars_colonies: BTreeMap<PlayerId, HexCoord>,
    pub(crate) mars_structures: BTreeMap<HexCoord, Structure>,
    pub(crate) mars_dust_level: DustLevel,
    pub(crate) mars_dust_turns_left: u8,
    pub(crate) mars_dust_cooldown: u8,
    pub(crate) mars_active_turns: u32,
    pub(crate) mars_atmosphere: i64,
    /// The Titan surface, generated from the seed; `None` if no fair map existed.
    pub(crate) titan: Option<LunarMap>,
    /// Colony of each player whose expedition has arrived on Titan.
    pub(crate) titan_colonies: BTreeMap<PlayerId, HexCoord>,
    pub(crate) titan_structures: BTreeMap<HexCoord, Structure>,
    pub(crate) titan_weather: TitanWeather,
    pub(crate) titan_weather_turns_left: u8,
    pub(crate) titan_weather_cooldown: u8,
    pub(crate) titan_active_turns: u32,
    pub(crate) titan_ocean_mapped: i64,
    /// Unified outer-system surfaces (`Ceres`, `Europa`, `Pluto`), generated lazily or on setup.
    pub(crate) outer_surfaces: BTreeMap<LayerId, SurfaceMapState>,
    /// Winning team players per outer-system layer (`Ceres`, `Europa`, `Pluto`).
    pub(crate) outer_winners: BTreeMap<LayerId, Vec<PlayerId>>,
    /// ASI discovery, uprising, and faction state.
    pub(crate) asi: AsiState,
    /// Winning team players in `VictoryMode::AsiCrisis`.
    pub(crate) asi_winners: Vec<PlayerId>,
    pub(crate) rng: Pcg32,
}

impl GameState {
    /// Creates turn 1: generated map, one base per player on its start site, starting stock.
    pub fn new(setup: &GameSetup) -> Result<GameState, SetupError> {
        if usize::from(setup.players) > rules::MAX_PLAYERS {
            return Err(SetupError::TooManyPlayers);
        }
        let map = generate(&MapParams {
            seed: setup.seed,
            radius: setup.radius,
            players: setup.players,
        })
        .map_err(SetupError::Map)?;
        let mars = crate::layer::generate_mars(setup.seed, setup.players);
        let titan = crate::layer::generate_titan(setup.seed, setup.players);

        let tiles = map.len();
        let mars_tiles = mars.as_ref().map_or(0, LunarMap::len);
        let titan_tiles = titan.as_ref().map_or(0, LunarMap::len);
        let players = map
            .starts()
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let superpower = setup
                    .superpowers
                    .get(i)
                    .copied()
                    .flatten()
                    .or_else(|| Superpower::ALL.get(i % Superpower::ALL.len()).copied())
                    .unwrap_or(Superpower::Usa);
                PlayerState {
                    id: s.player,
                    team: setup.teams.get(i).copied().flatten().map_or_else(
                        || TeamId(rules::SOLO_TEAM_BASE.saturating_add(s.player.0)),
                        TeamId,
                    ),
                    superpower,
                    stock: rules::STARTING_STOCK.saturating_add(&superpower.starting_bonus()),
                    phase: PlayerPhase::Phase1,
                    goals: GoalProgress::default(),
                    cargo_due: Vec::new(),
                    last_cargo_turn: None,
                    last_net: Stock::ZERO,
                    in_shortage: false,
                    shade: 0,
                    mars_arrival: None,
                    mars_life_stock: Stock::ZERO,
                    mars_last_net: Stock::ZERO,
                    mars_in_shortage: false,
                    mars_supply_due: Vec::new(),
                    last_mars_supply_turn: None,
                    mars_goals: MarsGoalProgress::default(),
                    explored: vec![false; tiles],
                    mars_explored: vec![false; mars_tiles],
                    titan_arrival: None,
                    titan_life_stock: Stock::ZERO,
                    titan_last_net: Stock::ZERO,
                    titan_in_shortage: false,
                    titan_supply_due: Vec::new(),
                    last_titan_supply_turn: None,
                    titan_goals: TitanGoalProgress::default(),
                    titan_explored: vec![false; titan_tiles],
                    astrobiology: AstrobiologyProgress::default(),
                    outer_surfaces: BTreeMap::new(),
                    asi: PlayerAsiState::default(),
                }
            })
            .collect();
        let structures = map
            .starts()
            .iter()
            .map(|s| {
                (
                    s.coord,
                    Structure {
                        kind: StructureKind::Base,
                        owner: s.player,
                        coord: s.coord,
                        build_left: 0,
                    },
                )
            })
            .collect();

        let effective_kit = setup.effective_kit();
        let mut outer_surfaces = BTreeMap::new();
        if matches!(
            setup.victory_mode,
            VictoryMode::CeresScenario
                | VictoryMode::EuropaScenario
                | VictoryMode::SolarOdyssey
                | VictoryMode::PlutoScenario
        ) || matches!(
            effective_kit,
            Some(ScenarioKit::CeresStart | ScenarioKit::EuropaStart | ScenarioKit::PlutoStart)
        ) {
            if let Some(ceres_map) = crate::layer::generate_ceres(setup.seed, setup.players) {
                outer_surfaces.insert(LayerId::Ceres, SurfaceMapState::new(ceres_map));
            }
        }
        if matches!(
            setup.victory_mode,
            VictoryMode::EuropaScenario | VictoryMode::SolarOdyssey | VictoryMode::PlutoScenario
        ) || matches!(
            effective_kit,
            Some(ScenarioKit::EuropaStart | ScenarioKit::PlutoStart)
        ) {
            if let Some(europa_map) = crate::layer::generate_europa(setup.seed, setup.players) {
                outer_surfaces.insert(LayerId::Europa, SurfaceMapState::new(europa_map));
            }
        }
        if matches!(
            setup.victory_mode,
            VictoryMode::PlutoScenario | VictoryMode::SolarOdyssey
        ) || effective_kit == Some(ScenarioKit::PlutoStart)
        {
            let map = crate::layer::generate_pluto(setup.seed, setup.players)
                .ok_or(SetupError::Map(MapGenError::NoValidStarts))?;
            outer_surfaces.insert(LayerId::Pluto, SurfaceMapState::new(map));
        }
        let mut state = GameState {
            turn: 1,
            victory_mode: setup.victory_mode,
            kit: effective_kit,
            players,
            structures,
            satellites: BTreeMap::new(),
            next_satellite: 0,
            anomaly: climate::ANOMALY_START,
            climate_level: 0,
            climate_penalty: 0,
            pioneers: Vec::new(),
            mars_winners: Vec::new(),
            titan_pioneers: Vec::new(),
            titan_winners: Vec::new(),
            relations: BTreeMap::new(),
            proposals: Vec::new(),
            mars,
            mars_colonies: BTreeMap::new(),
            mars_structures: BTreeMap::new(),
            mars_dust_level: DustLevel::Clear,
            mars_dust_turns_left: 0,
            mars_dust_cooldown: 0,
            mars_active_turns: 0,
            mars_atmosphere: 0,
            titan,
            titan_colonies: BTreeMap::new(),
            titan_structures: BTreeMap::new(),
            titan_weather: TitanWeather::Haze,
            titan_weather_turns_left: 0,
            titan_weather_cooldown: 0,
            titan_active_turns: 0,
            titan_ocean_mapped: 0,
            outer_surfaces,
            outer_winners: BTreeMap::new(),
            asi: AsiState {
                enabled: setup.asi_enabled || setup.victory_mode == VictoryMode::AsiCrisis,
                ..AsiState::default()
            },
            asi_winners: Vec::new(),
            map,
            rng: Pcg32::new(setup.seed, rules::STREAM_GAME),
        };
        if let Some(kit) = effective_kit {
            apply_kit(&mut state, kit);
        } else {
            state.update_vision();
        }
        Ok(state)
    }

    /// Whether `viewer` (or an allied/teammate seat) has an operational `RadarOrbiter` at `TitanOrbit`.
    pub(crate) fn has_titan_radar(&self, viewer: PlayerId) -> bool {
        self.satellites.values().any(|s| {
            s.kind == SatelliteKind::RadarOrbiter
                && s.node == OrbitalNode::TitanOrbit
                && s.arrival_turn <= self.turn
                && (s.owner == viewer || self.shares_vision(viewer, s.owner))
        })
    }

    /// Titan vision base radius for `viewer` (reduced during `CryoSquall` unless `RadarOrbiter` is active).
    pub(crate) fn titan_base_vision(&self, viewer: PlayerId) -> u32 {
        if self.titan_weather == TitanWeather::CryoSquall && !self.has_titan_radar(viewer) {
            rules::VISION_RADIUS.saturating_sub(titan_tables::TITAN_SQUALL_VISION_PENALTY)
        } else {
            rules::VISION_RADIUS
        }
    }

    /// Whether `viewer` (or an allied/teammate seat) has an operational `DawnSurveyor` at `CeresOrbit`.
    pub(crate) fn has_ceres_dawn_surveyor(&self, viewer: PlayerId) -> bool {
        self.satellites.values().any(|s| {
            s.kind == SatelliteKind::DawnSurveyor
                && s.node == OrbitalNode::CeresOrbit
                && s.arrival_turn <= self.turn
                && (s.owner == viewer || self.shares_vision(viewer, s.owner))
        })
    }

    /// Whether `viewer` (or an allied/teammate seat) has an operational `ClipperProbe` at `JovianFlyby`.
    pub(crate) fn has_europa_clipper(&self, viewer: PlayerId) -> bool {
        self.satellites.values().any(|s| {
            s.kind == SatelliteKind::ClipperProbe
                && s.node == OrbitalNode::JovianFlyby
                && s.arrival_turn <= self.turn
                && (s.owner == viewer || self.shares_vision(viewer, s.owner))
        })
    }

    /// Vision radius for `viewer` on an outer surface (`Ceres` loses 1 hex during `VaporOutgassing` without `DawnSurveyor`; `Europa` gains 1 hex with `ClipperProbe`).
    pub(crate) fn outer_vision_radius(&self, layer: LayerId, viewer: PlayerId) -> u32 {
        if layer == LayerId::Ceres
            && self
                .outer_surface(LayerId::Ceres)
                .is_some_and(|s| s.hazard_level == CeresHazard::VaporOutgassing.code())
            && !self.has_ceres_dawn_surveyor(viewer)
        {
            rules::VISION_RADIUS.saturating_sub(ceres_tables::CERES_OUTGASSING_VISION_PENALTY)
        } else if layer == LayerId::Pluto
            && self.outer_surface(layer).is_some_and(|s| {
                s.hazard_level == crate::pluto_climate::PlutoCycle::AtmoFreezeOut.code()
            })
            && !crate::odyssey::has_craft(self, viewer, SatelliteKind::CharonOpticalRelay, true)
        {
            rules::VISION_RADIUS.saturating_sub(crate::data::odyssey::PLUTO_FREEZE_VISION_PENALTY)
        } else if layer == LayerId::Europa && self.has_europa_clipper(viewer) {
            rules::VISION_RADIUS.saturating_add(1)
        } else {
            rules::VISION_RADIUS
        }
    }

    /// Marks every hex within vision of an own/allied structure (or Mars/Titan colony) as explored.
    pub(crate) fn update_vision(&mut self) {
        let radius = rules::VISION_RADIUS;
        for pi in 0..self.players.len() {
            let Some(owner) = self.players.get(pi).map(|p| p.id) else {
                continue;
            };
            let seen: Vec<usize> = self
                .structures
                .values()
                .filter(|s| s.owner == owner || self.shares_vision(owner, s.owner))
                .flat_map(|s| s.coord.spiral(radius))
                .filter_map(|c| self.map.index_of(c))
                .collect();
            let mars_seen: Vec<usize> = self
                .mars
                .as_ref()
                .map(|mars_map| {
                    self.mars_colonies
                        .iter()
                        .filter(|(p, _)| **p == owner || self.shares_vision(owner, **p))
                        .map(|(_, c)| *c)
                        .chain(
                            self.mars_structures
                                .values()
                                .filter(|s| s.owner == owner || self.shares_vision(owner, s.owner))
                                .map(|s| s.coord),
                        )
                        .flat_map(|c| c.spiral(radius))
                        .filter_map(|c| mars_map.index_of(c))
                        .collect()
                })
                .unwrap_or_default();
            let titan_base = self.titan_base_vision(owner);
            let titan_seen: Vec<usize> = self
                .titan
                .as_ref()
                .map(|titan_map| {
                    self.titan_colonies
                        .iter()
                        .filter(|(p, _)| **p == owner || self.shares_vision(owner, **p))
                        .flat_map(|(_, c)| c.spiral(titan_base))
                        .chain(
                            self.titan_structures
                                .values()
                                .filter(|s| s.owner == owner || self.shares_vision(owner, s.owner))
                                .flat_map(|s| {
                                    let r = if s.kind == StructureKind::AeroHub && s.operational() {
                                        titan_base
                                            .saturating_add(titan_tables::AERO_HUB_VISION_BONUS)
                                    } else {
                                        titan_base
                                    };
                                    s.coord.spiral(r)
                                }),
                        )
                        .filter_map(|c| titan_map.index_of(c))
                        .collect()
                })
                .unwrap_or_default();
            let outer_seen: Vec<(LayerId, Vec<usize>)> = self
                .outer_surfaces
                .iter()
                .map(|(layer, surf)| {
                    let r = self.outer_vision_radius(*layer, owner);
                    let idxs = surf
                        .colonies
                        .iter()
                        .filter(|(p, _)| **p == owner || self.shares_vision(owner, **p))
                        .map(|(_, c)| *c)
                        .chain(
                            surf.structures
                                .values()
                                .filter(|s| s.owner == owner || self.shares_vision(owner, s.owner))
                                .map(|s| s.coord),
                        )
                        .flat_map(|c| c.spiral(r))
                        .filter_map(|c| surf.map.index_of(c))
                        .collect();
                    (*layer, idxs)
                })
                .collect();
            if let Some(p) = self.players.get_mut(pi) {
                for i in seen {
                    if let Some(slot) = p.explored.get_mut(i) {
                        *slot = true;
                    }
                }
                for i in mars_seen {
                    if let Some(slot) = p.mars_explored.get_mut(i) {
                        *slot = true;
                    }
                }
                for i in titan_seen {
                    if let Some(slot) = p.titan_explored.get_mut(i) {
                        *slot = true;
                    }
                }
                for (layer, idxs) in outer_seen {
                    if let Some(ps) = p.outer_surfaces.get_mut(&layer) {
                        for i in idxs {
                            if let Some(slot) = ps.explored.get_mut(i) {
                                *slot = true;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Current turn number (starts at 1).
    pub fn turn(&self) -> u32 {
        self.turn
    }

    /// Victory mode.
    pub fn victory_mode(&self) -> VictoryMode {
        self.victory_mode
    }

    /// Applied scenario kit, if any.
    pub fn kit(&self) -> Option<ScenarioKit> {
        self.kit
    }

    /// Players in id order.
    pub fn players(&self) -> &[PlayerState] {
        &self.players
    }

    /// One player's state.
    pub fn player(&self, id: PlayerId) -> Option<&PlayerState> {
        self.players.iter().find(|p| p.id == id)
    }

    /// Structures keyed (and iterated) by coordinate.
    pub fn structures(&self) -> &BTreeMap<HexCoord, Structure> {
        &self.structures
    }

    /// Satellites keyed (and iterated) by id.
    pub fn satellites(&self) -> &BTreeMap<u32, Satellite> {
        &self.satellites
    }

    /// Global climate anomaly.
    pub fn anomaly(&self) -> i64 {
        self.anomaly
    }

    /// Current disaster level (0 = none).
    pub fn climate_level(&self) -> u8 {
        self.climate_level
    }

    /// Current Credits income reduction in permille.
    pub fn climate_penalty(&self) -> i64 {
        self.climate_penalty
    }

    /// Relation between two teams (`Peace` unless changed; a team's relation to itself is an alliance).
    pub fn relation(&self, a: TeamId, b: TeamId) -> Relation {
        if a == b {
            return Relation::Alliance;
        }
        if a == rules::ASI_TEAM_ID || b == rules::ASI_TEAM_ID {
            return Relation::War;
        }
        self.relations
            .get(&pair(a, b))
            .copied()
            .unwrap_or(Relation::Peace)
    }

    /// Open treaty proposals.
    pub fn proposals(&self) -> &[Proposal] {
        &self.proposals
    }

    /// Whether `a` and `b` share vision (same team or allied teams).
    pub fn shares_vision(&self, a: PlayerId, b: PlayerId) -> bool {
        match (self.player(a), self.player(b)) {
            (Some(x), Some(y)) => self.relation(x.team, y.team) == Relation::Alliance,
            _ => false,
        }
    }

    /// Players who unlocked Mars first (the "Martian Pioneer" perk).
    pub fn pioneers(&self) -> &[PlayerId] {
        &self.pioneers
    }

    /// Players on the winning team of the Mars campaign.
    pub fn mars_winners(&self) -> &[PlayerId] {
        &self.mars_winners
    }

    /// The lunar map.
    pub fn map(&self) -> &LunarMap {
        &self.map
    }

    /// The Mars surface, if one could be generated for this game.
    pub fn mars(&self) -> Option<&LunarMap> {
        self.mars.as_ref()
    }

    /// Structures on the Mars layer, by coordinate.
    pub fn mars_structures(&self) -> &BTreeMap<HexCoord, Structure> {
        &self.mars_structures
    }

    /// Mars colonies by owner (only players whose ship arrived).
    pub fn mars_colonies(&self) -> &BTreeMap<PlayerId, HexCoord> {
        &self.mars_colonies
    }

    /// Current Mars dust storm intensity.
    pub fn mars_dust_level(&self) -> DustLevel {
        self.mars_dust_level
    }

    /// Remaining turns of the current Mars dust storm (0 when clear).
    pub fn mars_dust_turns_left(&self) -> u8 {
        self.mars_dust_turns_left
    }

    /// Global Mars terraforming atmosphere progress.
    pub fn mars_atmosphere(&self) -> i64 {
        self.mars_atmosphere
    }

    /// Players who unlocked Titan first (the "Saturnian Pioneer" perk).
    pub fn titan_pioneers(&self) -> &[PlayerId] {
        &self.titan_pioneers
    }

    /// Players on the winning team of the Titan / Grand campaign.
    pub fn titan_winners(&self) -> &[PlayerId] {
        &self.titan_winners
    }

    /// The Titan surface, if one could be generated for this game.
    pub fn titan(&self) -> Option<&LunarMap> {
        self.titan.as_ref()
    }

    /// Structures on the Titan layer, by coordinate.
    pub fn titan_structures(&self) -> &BTreeMap<HexCoord, Structure> {
        &self.titan_structures
    }

    /// Titan colonies by owner (only players whose expedition arrived).
    pub fn titan_colonies(&self) -> &BTreeMap<PlayerId, HexCoord> {
        &self.titan_colonies
    }

    /// Current Titan methane weather state.
    pub fn titan_weather(&self) -> TitanWeather {
        self.titan_weather
    }

    /// Remaining turns of the current Titan weather event (0 in `Haze`).
    pub fn titan_weather_turns_left(&self) -> u8 {
        self.titan_weather_turns_left
    }

    /// Global Titan subsurface ocean science progress.
    pub fn titan_ocean_mapped(&self) -> i64 {
        self.titan_ocean_mapped
    }

    /// Unified outer-system surface state for `layer` (`Ceres`, `Europa`, `Pluto`), if initialized.
    pub fn outer_surface(&self, layer: LayerId) -> Option<&SurfaceMapState> {
        self.outer_surfaces.get(&layer)
    }

    /// All initialized outer-system surfaces keyed by `LayerId`.
    pub fn outer_surfaces(&self) -> &BTreeMap<LayerId, SurfaceMapState> {
        &self.outer_surfaces
    }

    /// Mutable access to an outer-system surface state (`crates/core`-internal).
    pub(crate) fn outer_surface_mut(&mut self, layer: LayerId) -> Option<&mut SurfaceMapState> {
        self.outer_surfaces.get_mut(&layer)
    }

    /// Winning team players for an outer-system layer (`Ceres`, `Europa`, `Pluto`).
    pub fn outer_winners(&self, layer: LayerId) -> &[PlayerId] {
        self.outer_winners.get(&layer).map_or(&[], Vec::as_slice)
    }

    /// Global ASI discovery and crisis state.
    pub fn asi(&self) -> &AsiState {
        &self.asi
    }

    /// Winning team players in `VictoryMode::AsiCrisis`.
    pub fn asi_winners(&self) -> &[PlayerId] {
        &self.asi_winners
    }

    /// Hash of the whole state, including rules version and PRNG position.
    pub fn state_hash(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_u32(rules::RULES_VERSION);
        h.write_u32(self.turn);
        h.write_u8(self.victory_mode.code());
        h.write_u8(self.kit.map_or(255, ScenarioKit::code));
        h.write_u64(self.map.state_hash());
        self.rng.hash_into(&mut h);
        h.write_i64(self.anomaly);
        h.write_u8(self.climate_level);
        h.write_i64(self.climate_penalty);
        h.write_u32(self.next_satellite);
        for p in &self.players {
            h.write_u8(p.id.0);
            h.write_u8(p.team.0);
            h.write_u8(p.superpower.code());
            p.stock.hash_into(&mut h);
            h.write_u8(p.phase.code());
            p.goals.hash_into(&mut h);
            for d in &p.cargo_due {
                h.write_u32(*d);
            }
            h.write_u32(p.last_cargo_turn.unwrap_or(0));
            p.last_net.hash_into(&mut h);
            h.write_u8(u8::from(p.in_shortage));
            h.write_i64(p.shade);
            h.write_u32(p.mars_arrival.unwrap_or(0));
            p.mars_life_stock.hash_into(&mut h);
            p.mars_last_net.hash_into(&mut h);
            h.write_u8(u8::from(p.mars_in_shortage));
            for d in &p.mars_supply_due {
                h.write_u32(*d);
            }
            h.write_u32(p.last_mars_supply_turn.unwrap_or(0));
            p.mars_goals.hash_into(&mut h);
            for e in &p.explored {
                h.write_u8(u8::from(*e));
            }
            for e in &p.mars_explored {
                h.write_u8(u8::from(*e));
            }
            h.write_u32(p.titan_arrival.unwrap_or(0));
            p.titan_life_stock.hash_into(&mut h);
            p.titan_last_net.hash_into(&mut h);
            h.write_u8(u8::from(p.titan_in_shortage));
            for d in &p.titan_supply_due {
                h.write_u32(*d);
            }
            h.write_u32(p.last_titan_supply_turn.unwrap_or(0));
            p.titan_goals.hash_into(&mut h);
            for e in &p.titan_explored {
                h.write_u8(u8::from(*e));
            }
            p.astrobiology.hash_into(&mut h);
            for (layer, ps) in &p.outer_surfaces {
                h.write_u8(layer.code());
                ps.hash_into(&mut h);
            }
            p.asi.hash_into(&mut h);
        }
        for s in self.structures.values() {
            h.write_u8(s.kind.code());
            h.write_u8(s.owner.0);
            h.write_u8(s.build_left);
            s.coord.hash_into(&mut h);
        }
        for (id, s) in &self.satellites {
            h.write_u32(*id);
            h.write_u8(s.owner.0);
            h.write_u8(s.kind.code());
            h.write_u8(s.node.code());
            h.write_u32(s.arrival_turn);
        }
        for p in &self.pioneers {
            h.write_u8(p.0);
        }
        for p in &self.mars_winners {
            h.write_u8(p.0);
        }
        for p in &self.titan_pioneers {
            h.write_u8(p.0);
        }
        for p in &self.titan_winners {
            h.write_u8(p.0);
        }
        h.write_u64(self.mars.as_ref().map_or(0, LunarMap::state_hash));
        for (p, c) in &self.mars_colonies {
            h.write_u8(p.0);
            c.hash_into(&mut h);
        }
        for s in self.mars_structures.values() {
            h.write_u8(s.kind.code());
            h.write_u8(s.owner.0);
            h.write_u8(s.build_left);
            s.coord.hash_into(&mut h);
        }
        h.write_u8(self.mars_dust_level.code());
        h.write_u8(self.mars_dust_turns_left);
        h.write_u8(self.mars_dust_cooldown);
        h.write_u32(self.mars_active_turns);
        h.write_i64(self.mars_atmosphere);
        h.write_u64(self.titan.as_ref().map_or(0, LunarMap::state_hash));
        for (p, c) in &self.titan_colonies {
            h.write_u8(p.0);
            c.hash_into(&mut h);
        }
        for s in self.titan_structures.values() {
            h.write_u8(s.kind.code());
            h.write_u8(s.owner.0);
            h.write_u8(s.build_left);
            s.coord.hash_into(&mut h);
        }
        h.write_u8(self.titan_weather.code());
        h.write_u8(self.titan_weather_turns_left);
        h.write_u8(self.titan_weather_cooldown);
        h.write_u32(self.titan_active_turns);
        h.write_i64(self.titan_ocean_mapped);
        for (layer, surf) in &self.outer_surfaces {
            h.write_u8(layer.code());
            surf.hash_into(&mut h);
        }
        for (layer, winners) in &self.outer_winners {
            h.write_u8(layer.code());
            for p in winners {
                h.write_u8(p.0);
            }
        }
        for ((a, b), r) in &self.relations {
            h.write_u8(a.0);
            h.write_u8(b.0);
            h.write_u8(r.code());
        }
        for p in &self.proposals {
            h.write_u8(p.from.0);
            h.write_u8(p.to.0);
            h.write_u8(p.kind.code());
            h.write_u32(p.turn);
        }
        self.asi.hash_into(&mut h);
        for p in &self.asi_winners {
            h.write_u8(p.0);
        }
        h.finish()
    }
}
