//! Core rules tables. Placeholder balance values: tune with the sim CLI.
//! Buildings, orbit, climate and superpowers have their own files in this directory.

use crate::ids::{PlayerId, TeamId};
use crate::resources::{ResourceKind, Stock};

/// Save/rules version; bumped whenever rules or state layout change. Mismatches are refused.
pub const RULES_VERSION: u32 = 18;

/// Reserved seat id for the rogue ASI faction once the uprising triggers.
pub const ASI_PLAYER_ID: PlayerId = PlayerId(250);
/// Reserved team id for the rogue ASI faction.
pub const ASI_TEAM_ID: TeamId = TeamId(250);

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
    .with(ResourceKind::Minerals, 240)
    .with(ResourceKind::Propellant, 50);

/// A structure must be within this many hexes of a structure the player already owns.
/// Must stay at most `VISION_RADIUS - TITAN_SQUALL_VISION_PENALTY` so order rejections never reveal hidden hexes.
pub const BUILD_MAX_RANGE: u32 = 3;

/// Hexes around each own structure that a player sees.
pub const VISION_RADIUS: u32 = 4;

// Order rejections must never reveal hexes the player cannot see, even during a Titan CryoSquall.
const _: () = assert!(
    BUILD_MAX_RANGE <= VISION_RADIUS - crate::data::titan_climate::TITAN_SQUALL_VISION_PENALTY
);
const _: () = assert!(
    BUILD_MAX_RANGE <= VISION_RADIUS - crate::data::ceres_climate::CERES_OUTGASSING_VISION_PENALTY
);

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

/// The four life-support resources whose shortage hurts production and whose balance drives self-sufficiency.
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

/// What launching the colony ship to Mars costs (before Pioneer and superpower discounts).
pub const MARS_SHIP_COST: Stock = Stock::ZERO
    .with(ResourceKind::Propellant, 180)
    .with(ResourceKind::Minerals, 180);

/// Colony ship cost multiplier (permille) for Martian Pioneers.
pub const MARS_PIONEER_SHIP_PERMILLE: i64 = 750;

/// Turns of flight from the cislunar shipyard to Mars (before Pioneer discount).
pub const MARS_TRANSIT_TURNS: u32 = 6;

/// Transit time reduction (turns) for Martian Pioneers.
pub const MARS_PIONEER_TRANSIT_DISCOUNT: u32 = 2;

/// Building on Mars costs this many permille of the base price (supply lines are long).
pub const MARS_COST_PERMILLE: i64 = 1500;

/// Minimum effective Mars construction multiplier (permille) after perks and `MarsComms` satellites.
pub const MARS_COST_FLOOR_PERMILLE: i64 = 1000;

/// Initial Mars-local life-support buffer seeded when a player's colony ship arrives.
pub const MARS_LANDING_LIFE_SUPPORT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 36)
    .with(ResourceKind::Water, 36)
    .with(ResourceKind::Food, 36)
    .with(ResourceKind::Energy, 36);

/// Extra Mars-local life-support buffer granted to Martian Pioneers upon arrival.
pub const MARS_PIONEER_LANDING_BONUS: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 18)
    .with(ResourceKind::Water, 18)
    .with(ResourceKind::Food, 18)
    .with(ResourceKind::Energy, 18);

/// Per-turn output of a founded Mars colony centre (strategic + baseline power).
pub const MARS_COLONY_OUTPUT: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 14)
    .with(ResourceKind::Minerals, 4)
    .with(ResourceKind::Energy, 3);

/// Per-turn life-support upkeep of a founded Mars colony centre.
pub const MARS_COLONY_UPKEEP: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 2)
    .with(ResourceKind::Water, 2)
    .with(ResourceKind::Food, 2);

/// Cost of sending an emergency Mars supply pod from a lunar launcher.
pub const MARS_SUPPLY_COST: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 100)
    .with(ResourceKind::Propellant, 30);

/// Life-support resources delivered to Mars by one supply pod.
pub const MARS_SUPPLY_CONTENT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 50)
    .with(ResourceKind::Water, 50)
    .with(ResourceKind::Food, 50)
    .with(ResourceKind::Energy, 40);

/// Turns between ordering `SendMarsSupply` on the Moon and delivery on Mars.
pub const MARS_SUPPLY_DELAY: u32 = 3;

/// Maximum Mars supply pods simultaneously in flight per player.
pub const MAX_MARS_SUPPLY_PENDING: usize = 2;

/// Turns a Mars colony must stay self-sufficient (positive local balances, no shortage, no supply drop)
/// for `MarsGoalId::Foothold`.
pub const MARS_FOOTHOLD_TURNS: u8 = 4;

/// Propellant exported to Moon/orbit per operational `MarsLaunchpad` (with operational `SabatierPlant`).
pub const MARS_LAUNCHPAD_EXPORT: i64 = 12;

/// Cumulative propellant export needed for `MarsGoalId::PropellantLink`.
pub const MARS_PROPELLANT_EXPORT_TARGET: i64 = 100;

/// Lunar Helium-3 consumed per turn by one operational Mars or Titan `Reactor`.
pub const REACTOR_HE3_UPKEEP: i64 = 2;

/// What launching the expedition ship to Titan costs (before Saturnian Pioneer and superpower discounts).
pub const TITAN_SHIP_COST: Stock = Stock::ZERO
    .with(ResourceKind::Propellant, 200)
    .with(ResourceKind::Minerals, 200)
    .with(ResourceKind::Helium3, 10);

/// Titan expedition ship cost multiplier (permille) for Saturnian Pioneers.
pub const TITAN_PIONEER_SHIP_PERMILLE: i64 = 750;

/// Turns of flight from Mars/cislunar staging to Titan (before Pioneer discount).
pub const TITAN_TRANSIT_TURNS: u32 = 8;

/// Transit time reduction (turns) for Saturnian Pioneers.
pub const TITAN_PIONEER_TRANSIT_DISCOUNT: u32 = 2;

/// Building on Titan costs this many permille of the base price (outer-system logistics).
pub const TITAN_COST_PERMILLE: i64 = 1750;

/// Minimum effective Titan construction multiplier (permille) after perks and `SaturnDepot` satellites.
pub const TITAN_COST_FLOOR_PERMILLE: i64 = 1100;

/// Initial Titan-local life-support buffer seeded when a player's expedition arrives.
pub const TITAN_LANDING_LIFE_SUPPORT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 40)
    .with(ResourceKind::Water, 40)
    .with(ResourceKind::Food, 40)
    .with(ResourceKind::Energy, 44);

/// Extra Titan-local life-support buffer granted to Saturnian Pioneers upon arrival.
pub const TITAN_PIONEER_LANDING_BONUS: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 20)
    .with(ResourceKind::Water, 20)
    .with(ResourceKind::Food, 20)
    .with(ResourceKind::Energy, 20);

/// Per-turn output of a founded Titan colony centre (strategic + baseline RTG power).
pub const TITAN_COLONY_OUTPUT: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 16)
    .with(ResourceKind::Minerals, 4)
    .with(ResourceKind::Energy, 8);

/// Per-turn life-support upkeep of a founded Titan colony centre (Energy is scaled by heating).
pub const TITAN_COLONY_UPKEEP: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 2)
    .with(ResourceKind::Water, 2)
    .with(ResourceKind::Food, 2)
    .with(ResourceKind::Energy, 2);

/// Cost of sending a Titan supply pod from an operational `MarsLaunchpad`.
pub const TITAN_SUPPLY_COST_MARS: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 90)
    .with(ResourceKind::Propellant, 25);

/// Cost of sending a Titan supply pod from a lunar launcher when no `MarsLaunchpad` is available.
pub const TITAN_SUPPLY_COST_MOON: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 140)
    .with(ResourceKind::Propellant, 45);

/// Turns between ordering `SendTitanSupply` from Mars and delivery on Titan.
pub const TITAN_SUPPLY_DELAY_MARS: u32 = 4;

/// Turns between ordering `SendTitanSupply` from the Moon and delivery on Titan.
pub const TITAN_SUPPLY_DELAY_MOON: u32 = 6;

/// Life-support resources delivered to Titan by one supply pod.
pub const TITAN_SUPPLY_CONTENT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 55)
    .with(ResourceKind::Water, 55)
    .with(ResourceKind::Food, 55)
    .with(ResourceKind::Energy, 45);

/// Maximum Titan supply pods simultaneously in flight per player.
pub const MAX_TITAN_SUPPLY_PENDING: usize = 2;

/// Turns a Titan colony must stay self-sufficient (positive local balances, no shortage, no supply drop)
/// for `TitanGoalId::CryoFoothold`.
pub const TITAN_FOOTHOLD_TURNS: u8 = 4;

/// Propellant exported per operational `TitanSpaceport` (when Hydrocarbons upkeep is met and sky is not in `CryoSquall`).
pub const TITAN_SPACEPORT_EXPORT: i64 = 12;

/// Cumulative hydrocarbon propellant export needed for `TitanGoalId::HydrocarbonHub`.
pub const TITAN_PROPELLANT_EXPORT_TARGET: i64 = 56;

/// Building on Ceres costs this many permille of base price (Main Belt logistics).
pub const CERES_COST_PERMILLE: i64 = 1550;

/// Minimum effective Ceres construction multiplier (permille) after perks and `BeltBeacon` satellites.
pub const CERES_COST_FLOOR_PERMILLE: i64 = 1000;

/// What launching an expedition to Ceres costs (before superpower and staging discounts).
pub const CERES_SHIP_COST: Stock = Stock::ZERO
    .with(ResourceKind::Propellant, 190)
    .with(ResourceKind::Minerals, 170)
    .with(ResourceKind::Helium3, 6);

/// Turns of flight from Mars/cislunar staging to Ceres.
pub const CERES_TRANSIT_TURNS: u32 = 6;

/// Initial Ceres-local life-support buffer seeded when an expedition arrives.
pub const CERES_LANDING_LIFE_SUPPORT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 38)
    .with(ResourceKind::Water, 38)
    .with(ResourceKind::Food, 38)
    .with(ResourceKind::Energy, 40);

/// Per-turn output of a founded Ceres colony centre.
pub const CERES_COLONY_OUTPUT: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 15)
    .with(ResourceKind::Minerals, 5)
    .with(ResourceKind::Energy, 6);

/// Per-turn life-support upkeep of a founded Ceres colony centre.
pub const CERES_COLONY_UPKEEP: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 2)
    .with(ResourceKind::Water, 2)
    .with(ResourceKind::Food, 2)
    .with(ResourceKind::Energy, 2);

/// Cost of sending a Ceres supply pod from Mars `MarsLaunchpad` or lunar launcher.
pub const CERES_SUPPLY_COST_MARS: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 85)
    .with(ResourceKind::Propellant, 22);

/// Cost of sending a Ceres supply pod from a lunar launcher when no `MarsLaunchpad` is available.
pub const CERES_SUPPLY_COST_MOON: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 125)
    .with(ResourceKind::Propellant, 38);

/// Turns between ordering `SendSupply(Ceres)` from Mars and delivery.
pub const CERES_SUPPLY_DELAY_MARS: u32 = 3;

/// Turns between ordering `SendSupply(Ceres)` from the Moon and delivery.
pub const CERES_SUPPLY_DELAY_MOON: u32 = 5;

/// Life-support resources delivered to Ceres by one supply pod.
pub const CERES_SUPPLY_CONTENT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 50)
    .with(ResourceKind::Water, 50)
    .with(ResourceKind::Food, 50)
    .with(ResourceKind::Energy, 42);

/// Maximum Ceres supply pods simultaneously in flight per player.
pub const MAX_CERES_SUPPLY_PENDING: usize = 2;

/// Turns a Ceres colony must stay self-sufficient for `CeresGoalId::CeresFoothold`.
pub const CERES_FOOTHOLD_TURNS: u8 = 4;

/// Propellant exported per operational `BeltDrydock` on Ceres.
pub const CERES_DRYDOCK_EXPORT: i64 = 10;

/// Cumulative propellant export needed for `CeresGoalId::BeltSteppingStone`.
pub const CERES_EXPORT_TARGET: i64 = 50;

/// Food and Water upkeep multiplier (permille) on outer worlds once `BioRegenEcology` is unlocked.
pub const BIO_REGEN_UPKEEP_PERMILLE: i64 = 900;

/// Building on Europa costs this many permille of base price (Jovian radiation shielding).
pub const EUROPA_COST_PERMILLE: i64 = 1650;

/// Minimum effective Europa construction multiplier (permille) after perks and `JovianRelay` satellites.
pub const EUROPA_COST_FLOOR_PERMILLE: i64 = 1050;

/// What launching an expedition to Europa costs (before Ceres staging and superpower discounts).
pub const EUROPA_SHIP_COST: Stock = Stock::ZERO
    .with(ResourceKind::Propellant, 210)
    .with(ResourceKind::Minerals, 190)
    .with(ResourceKind::Helium3, 8);

/// Turns of flight to Europa before Ceres `BeltDrydock` staging discount.
pub const EUROPA_TRANSIT_TURNS: u32 = 7;

/// Propellant cost multiplier (permille) on `EUROPA_SHIP_COST` when staging through an active Ceres `BeltDrydock`.
pub const CERES_STAGING_EUROPA_PROPELLANT_PM: i64 = 750;

/// Transit time discount (turns) on Europa expeditions when an active Ceres `BeltDrydock` exists.
pub const CERES_STAGING_EUROPA_TRANSIT_DISCOUNT: u32 = 1;

/// Initial Europa-local life-support buffer seeded when an expedition arrives.
pub const EUROPA_LANDING_LIFE_SUPPORT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 40)
    .with(ResourceKind::Water, 40)
    .with(ResourceKind::Food, 40)
    .with(ResourceKind::Energy, 44);

/// Per-turn output of a founded Europa sub-ice colony centre.
pub const EUROPA_COLONY_OUTPUT: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 16)
    .with(ResourceKind::Minerals, 4)
    .with(ResourceKind::Energy, 8);

/// Per-turn life-support upkeep of a founded Europa sub-ice colony centre.
pub const EUROPA_COLONY_UPKEEP: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 2)
    .with(ResourceKind::Water, 2)
    .with(ResourceKind::Food, 2)
    .with(ResourceKind::Energy, 2);

/// Cost of sending a Europa supply pod staged from a Ceres `BeltDrydock`.
pub const EUROPA_SUPPLY_COST_CERES: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 80)
    .with(ResourceKind::Propellant, 20);

/// Cost of sending a Europa supply pod staged from a Mars `MarsLaunchpad`.
pub const EUROPA_SUPPLY_COST_MARS: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 100)
    .with(ResourceKind::Propellant, 28);

/// Cost of sending a Europa supply pod from a lunar launcher when no outer launcher is available.
pub const EUROPA_SUPPLY_COST_MOON: Stock = Stock::ZERO
    .with(ResourceKind::Credits, 140)
    .with(ResourceKind::Propellant, 42);

/// Turns between ordering `SendSupply(Europa)` from Ceres and delivery.
pub const EUROPA_SUPPLY_DELAY_CERES: u32 = 2;

/// Turns between ordering `SendSupply(Europa)` from Mars and delivery.
pub const EUROPA_SUPPLY_DELAY_MARS: u32 = 4;

/// Turns between ordering `SendSupply(Europa)` from the Moon and delivery.
pub const EUROPA_SUPPLY_DELAY_MOON: u32 = 6;

/// Life-support resources delivered to Europa by one supply pod.
pub const EUROPA_SUPPLY_CONTENT: Stock = Stock::ZERO
    .with(ResourceKind::Oxygen, 55)
    .with(ResourceKind::Water, 55)
    .with(ResourceKind::Food, 55)
    .with(ResourceKind::Energy, 48);

/// Maximum Europa supply pods simultaneously in flight per player.
pub const MAX_EUROPA_SUPPLY_PENDING: usize = 2;

/// Turns a Europa colony must stay self-sufficient for `EuropaGoalId::ShieldedSubIceColony`.
pub const EUROPA_FOOTHOLD_TURNS: u8 = 8;

/// Propellant exported per operational `JovianLaunchpad` on Europa (when unblocked by storm).
pub const EUROPA_LAUNCHPAD_EXPORT: i64 = 8;

/// Cumulative propellant export needed for `EuropaGoalId::JovianInfrastructure`.
pub const EUROPA_EXPORT_TARGET: i64 = 240;
