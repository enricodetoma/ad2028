//! Core rules tables. Placeholder balance values: tune with the sim CLI.

use crate::resources::{ResourceKind, Stock};
use crate::state::StructureKind;

/// Save/rules version; bumped whenever rules or state layout change. Mismatches are refused.
pub const RULES_VERSION: u32 = 1;

/// PRNG stream selector for the in-game generator (the map uses `STREAM_MAPGEN`).
pub const STREAM_GAME: u64 = 0x4144_4741;

/// No stockpile can exceed this.
pub const STOCK_CAP: i64 = 1_000_000_000;

/// What every player starts with.
pub const STARTING_STOCK: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 100)
    .with(ResourceKind::Water, 100)
    .with(ResourceKind::Food, 100)
    .with(ResourceKind::Energy, 100)
    .with(ResourceKind::Credits, 500)
    .with(ResourceKind::Minerals, 200)
    .with(ResourceKind::Propellant, 50);

/// Cost of an outpost.
pub const OUTPOST_COST: Stock = Stock::ZERO
    .with(ResourceKind::Minerals, 40)
    .with(ResourceKind::Credits, 30);

/// An outpost must be within this many hexes of a structure the player already owns.
pub const OUTPOST_MAX_RANGE: u32 = 3;

/// Orders beyond this many per player per turn are rejected.
pub const MAX_ORDERS_PER_TURN: usize = 32;

/// Per-turn income of one structure.
pub const fn income_of(kind: StructureKind) -> Stock {
    match kind {
        StructureKind::Base => Stock::ZERO
            .with(ResourceKind::Credits, 20)
            .with(ResourceKind::Minerals, 5)
            .with(ResourceKind::Energy, 10),
        StructureKind::Outpost => Stock::ZERO.with(ResourceKind::Minerals, 3),
    }
}
