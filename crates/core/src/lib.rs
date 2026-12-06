//! Deterministic simulation core of A.D. 2028.
//!
//! Hard rules (see `AGENTS.md` §4):
//! * integer / fixed-point math only, no floating point;
//! * a single seeded PRNG owned by the game state, no clock, no I/O;
//! * no user-facing text: only stable ids and codes;
//! * no iteration over unordered collections where order affects results.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod asi;
mod asi_ai;
pub mod astrobiology;
pub mod ceres_climate;
pub mod climate;
pub mod data;
pub mod diplomacy;
pub mod economy;
pub mod europa_climate;
pub mod fixed;
pub mod goals;
pub mod hash;
pub mod hex;
pub mod ids;
pub mod layer;
pub mod map;
pub mod mapgen;
pub mod mars_climate;
mod odyssey;
pub mod orders;
pub mod pluto_climate;
pub mod resources;
pub mod rng;
pub mod save;
pub mod state;
pub mod titan_climate;
pub mod turn;
pub mod view;

#[cfg(test)]
mod tests;

pub use asi::{
    AsiBaseState, AsiFactionState, AsiPhase, AsiProbe, AsiState, AsiStrike, CommsSource,
    PlayerAsiState,
};
pub use astrobiology::{AstrobiologyPillar, AstrobiologyProgress, InterstellarTech};
pub use ceres_climate::CeresHazard;
pub use data::kits::{ScenarioKit, VictoryMode};
pub use data::orbit::{OrbitalNode, SatelliteKind};
pub use data::superpowers::Superpower;
pub use diplomacy::{Proposal, Relation, TreatyKind};
pub use europa_climate::EuropaCycle;
pub use fixed::Permille;
pub use goals::{
    CeresGoalId, EuropaGoalId, GoalId, GoalProgress, MarsGoalId, MarsGoalProgress, PlayerPhase,
    TitanGoalId, TitanGoalProgress,
};
pub use hash::Fnv1a64;
pub use hex::{HexCoord, HexDir};
pub use ids::{PlayerId, TeamId};
pub use layer::LayerId;
pub use map::{Crater, Deposit, DepositKind, Light, LunarMap, StartSite, Terrain, Tile};
pub use mapgen::{generate, MapGenError, MapParams};
pub use mars_climate::DustLevel;
pub use orders::{Order, OrderPhase, RejectReason, Submission};
pub use pluto_climate::PlutoCycle;
pub use resources::{ResourceKind, Stock};
pub use rng::Pcg32;
pub use save::{Game, SaveError};
pub use state::{
    GameSetup, GameState, PlayerState, PlayerSurfaceState, Satellite, SetupError, Structure,
    StructureKind, SurfaceMapState,
};
pub use titan_climate::TitanWeather;
pub use turn::{resolve_turn, Event, TurnError, TurnReport};
pub use view::{
    visible_events, AsiView, MarsView, OuterSurfaceView, OwnAsiView, OwnView, PlayerOuterView,
    PlayerView, RivalView, TitanView, VisibleEvent,
};
