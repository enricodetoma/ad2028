//! Core rules tables. Placeholder balance values: tune with the sim CLI.
//! Buildings, orbit, climate and superpowers have their own files in this directory.

use crate::resources::{ResourceKind, Stock};

/// Save/rules version; bumped whenever rules or state layout change. Mismatches are refused.
pub const RULES_VERSION: u32 = 8;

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

/// A structure must be within this many hexes of a structure the player already owns.
/// Must stay at most `VISION_RADIUS` so order rejections never reveal hidden hexes.
pub const BUILD_MAX_RANGE: u32 = 3;

/// Hexes around each own structure that a player sees.
pub const VISION_RADIUS: u32 = 4;

// Order rejections must never reveal hexes the player cannot see.
const _: () = assert!(BUILD_MAX_RANGE <= VISION_RADIUS);

/// Orders beyond this many per player per turn are rejected.
pub const MAX_ORDERS_PER_TURN: usize = 32;

/// Refund on demolition is `cost / DEMOLISH_REFUND_DIVISOR`.
pub const DEMOLISH_REFUND_DIVISOR: i64 = 2;

/// Price of one Earth cargo delivery (before superpower scaling).
pub const CARGO_COST: Stock = Stock::ZERO.with(ResourceKind::Credits, 80);
/// What one delivery brings (before the climate reduction).
pub const CARGO_CONTENT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 40)
    .with(ResourceKind::Water, 40)
    .with(ResourceKind::Food, 40);
/// Turns between a cargo order and its delivery.
pub const CARGO_DELAY: u32 = 2;
/// At most this many deliveries may be in flight per player.
pub const MAX_CARGO_PENDING: usize = 2;

/// The four life-support resources whose shortage hurts production and whose balance drives goal 1.
pub const LIFE_SUPPORT: [ResourceKind; 4] = [
    ResourceKind::Oxygen,
    ResourceKind::Water,
    ResourceKind::Food,
    ResourceKind::Energy,
];

/// Maximum players supported (superpower override array size).
pub const MAX_PLAYERS: usize = 8;

/// Price of sabotaging one enemy satellite.
pub const SABOTAGE_COST: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 150)
    .with(ResourceKind::Propellant, 20);

/// A treaty proposal stays open this many turns.
pub const PROPOSAL_TTL: u32 = 3;

/// Largest Credits gift in one order.
pub const MAX_GIFT: i64 = 100_000;

/// Team id given to a player without a lobby team (`200 + seat`): never collides with lobby teams.
pub const SOLO_TEAM_BASE: u8 = 200;

/// What launching the colony ship to Mars costs (Phase 2 entry stub).
pub const MARS_SHIP_COST: Stock = Stock::ZERO
    .with(ResourceKind::Propellant, 200)
    .with(ResourceKind::Minerals, 200);

/// Turns of flight from the cislunar shipyard to Mars.
pub const MARS_TRANSIT_TURNS: u32 = 6;

/// Building on Mars costs this many permille of the lunar price (supply lines are long).
pub const MARS_COST_PERMILLE: i64 = 1500;

/// Turns a Mars colony must keep a working solar array, ice miner and greenhouse (without a shortage)
/// to establish its foothold, the Phase 2 goal.
pub const MARS_FOOTHOLD_TURNS: u8 = 3;
