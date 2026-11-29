//! The complete game state. It only changes through [`crate::turn::resolve_turn`].

use std::collections::BTreeMap;

use crate::data::mapgen as mk;
use crate::data::rules;
use crate::hash::Fnv1a64;
use crate::hex::HexCoord;
use crate::ids::{PlayerId, TeamId};
use crate::map::LunarMap;
use crate::mapgen::{generate, MapGenError, MapParams};
use crate::resources::Stock;
use crate::rng::Pcg32;

/// Kind of structure on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum StructureKind {
    /// A player's founding base.
    Base = 0,
    /// An expansion outpost.
    Outpost = 1,
}

impl StructureKind {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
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
}

/// Per-player state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    /// Seat id.
    pub id: PlayerId,
    /// Team (each player alone in the launch mode).
    pub team: TeamId,
    /// Stockpile.
    pub stock: Stock,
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
}

impl GameSetup {
    /// Default-size game.
    pub const fn standard(seed: u64, players: u8) -> GameSetup {
        GameSetup {
            seed,
            radius: mk::DEFAULT_RADIUS,
            players,
        }
    }
}

/// Why a game could not be created. Codes, not text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    /// Map generation failed.
    Map(MapGenError),
}

/// The authoritative game state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub(crate) turn: u32,
    pub(crate) players: Vec<PlayerState>,
    pub(crate) structures: BTreeMap<HexCoord, Structure>,
    pub(crate) map: LunarMap,
    pub(crate) rng: Pcg32,
}

impl GameState {
    /// Creates turn 1: generated map, one base per player on its start site, starting stock.
    pub fn new(setup: &GameSetup) -> Result<GameState, SetupError> {
        let map = generate(&MapParams {
            seed: setup.seed,
            radius: setup.radius,
            players: setup.players,
        })
        .map_err(SetupError::Map)?;

        let players = map
            .starts()
            .iter()
            .map(|s| PlayerState {
                id: s.player,
                team: s.player.solo_team(),
                stock: rules::STARTING_STOCK,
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
                    },
                )
            })
            .collect();

        Ok(GameState {
            turn: 1,
            players,
            structures,
            map,
            rng: Pcg32::new(setup.seed, rules::STREAM_GAME),
        })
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

    /// The lunar map.
    pub fn map(&self) -> &LunarMap {
        &self.map
    }

    /// Hash of the whole state, including rules version and PRNG position.
    pub fn state_hash(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_u32(rules::RULES_VERSION);
        h.write_u32(self.turn);
        h.write_u64(self.map.state_hash());
        self.rng.hash_into(&mut h);
        for p in &self.players {
            h.write_u8(p.id.0);
            h.write_u8(p.team.0);
            p.stock.hash_into(&mut h);
        }
        for s in self.structures.values() {
            h.write_u8(s.kind.code());
            h.write_u8(s.owner.0);
            s.coord.hash_into(&mut h);
        }
        h.finish()
    }
}
