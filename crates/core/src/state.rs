//! The complete game state. It only changes through [`crate::turn::resolve_turn`].

use std::collections::BTreeMap;

use crate::data::climate;
use crate::data::mapgen as mk;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::data::superpowers::Superpower;
use crate::diplomacy::{pair, Proposal, Relation};
use crate::goals::{GoalProgress, PlayerPhase};
use crate::hash::Fnv1a64;
use crate::hex::HexCoord;
use crate::ids::{PlayerId, TeamId};
use crate::map::LunarMap;
use crate::mapgen::{generate, MapGenError, MapParams};
use crate::resources::Stock;
use crate::rng::Pcg32;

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
    /// Produces energy (doubled on eternal light).
    SolarArray = 3,
    /// Mines water ice (built on a deposit in a crater floor).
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

/// A structure on the lunar surface.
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

/// Per-player state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    /// Seat id.
    pub id: PlayerId,
    /// Team (each player alone in the launch mode).
    pub team: TeamId,
    /// Chosen superpower.
    pub superpower: Superpower,
    /// Stockpile.
    pub stock: Stock,
    /// Campaign phase.
    pub phase: PlayerPhase,
    /// Goal progress.
    pub goals: GoalProgress,
    /// Delivery turns of Earth cargo in flight, ascending.
    pub cargo_due: Vec<u32>,
    /// Last turn an Earth cargo arrived.
    pub last_cargo_turn: Option<u32>,
    /// Net production minus upkeep of the last resolved turn (before clamping).
    pub last_net: Stock,
    /// Whether a life-support resource ran dry on the last resolved turn.
    pub in_shortage: bool,
    /// Active shade the player contributed on the last resolved turn.
    pub shade: i64,
    /// Turn on which the colony ship reaches Mars, once launched.
    pub mars_arrival: Option<u32>,
    /// Consecutive turns the Mars foothold conditions held.
    pub mars_streak: u8,
    /// Turn on which the Mars foothold (the Phase 2 goal) was established.
    pub mars_foothold: Option<u32>,
    /// Hexes ever seen, indexed like the map tiles.
    pub explored: Vec<bool>,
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
}

impl GameSetup {
    /// Default-size game with automatic superpowers.
    pub const fn standard(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
            superpowers: [None; rules::MAX_PLAYERS],
            teams: [None; rules::MAX_PLAYERS],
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
    pub(crate) players: Vec<PlayerState>,
    pub(crate) structures: BTreeMap<HexCoord, Structure>,
    pub(crate) satellites: BTreeMap<u32, Satellite>,
    pub(crate) next_satellite: u32,
    pub(crate) anomaly: i64,
    pub(crate) climate_level: u8,
    pub(crate) climate_penalty: i64,
    pub(crate) pioneers: Vec<PlayerId>,
    pub(crate) relations: BTreeMap<(TeamId, TeamId), Relation>,
    pub(crate) proposals: Vec<Proposal>,
    pub(crate) map: LunarMap,
    /// The Mars surface (stub layer), generated from the seed; `None` if no fair map existed.
    pub(crate) mars: Option<LunarMap>,
    /// Colony of each player whose ship has arrived on Mars.
    pub(crate) mars_colonies: BTreeMap<PlayerId, HexCoord>,
    pub(crate) mars_structures: BTreeMap<HexCoord, Structure>,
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

        let tiles = map.len();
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
                    mars_streak: 0,
                    mars_foothold: None,
                    explored: vec![false; tiles],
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

        let mut state = GameState {
            turn: 1,
            players,
            structures,
            satellites: BTreeMap::new(),
            next_satellite: 0,
            anomaly: climate::ANOMALY_START,
            climate_level: 0,
            climate_penalty: 0,
            pioneers: Vec::new(),
            relations: BTreeMap::new(),
            proposals: Vec::new(),
            mars: crate::layer::generate_mars(setup.seed, setup.players),
            mars_colonies: BTreeMap::new(),
            mars_structures: BTreeMap::new(),
            map,
            rng: Pcg32::new(setup.seed, rules::STREAM_GAME),
        };
        state.update_vision();
        Ok(state)
    }

    /// Marks every hex within vision of an own structure as explored.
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
            if let Some(p) = self.players.get_mut(pi) {
                for i in seen {
                    if let Some(slot) = p.explored.get_mut(i) {
                        *slot = true;
                    }
                }
            }
        }
    }

    /// Current turn number (starts at 1).
    pub fn turn(&self) -> u32 {
        self.turn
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

    /// The lunar map.
    pub fn map(&self) -> &LunarMap {
        &self.map
    }

    /// The Mars surface (stub layer), if one could be generated for this game.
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

    /// Hash of the whole state, including rules version and PRNG position.
    pub fn state_hash(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_u32(rules::RULES_VERSION);
        h.write_u32(self.turn);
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
            h.write_u32(p.last_cargo_turn.map_or(0, |t| t));
            p.last_net.hash_into(&mut h);
            h.write_u8(u8::from(p.in_shortage));
            h.write_i64(p.shade);
            h.write_u32(p.mars_arrival.map_or(0, |t| t));
            h.write_u8(p.mars_streak);
            h.write_u32(p.mars_foothold.map_or(0, |t| t));
            for e in &p.explored {
                h.write_u8(u8::from(*e));
            }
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
        h.finish()
    }
}
