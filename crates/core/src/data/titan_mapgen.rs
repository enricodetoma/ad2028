//! Tunables for the Cassini–Huygens Titan surface generator (`crates/core/src/layer.rs`).

/// Salt that makes the Titan map independent of Moon and Mars for the same game seed.
pub const TITAN_SEED_SALT: u64 = 0x5449_5441_4E2D_3230;

/// Radii tried, smallest first, until every player gets a fair colony site.
pub const TITAN_RADII: [u32; 4] = [14, 18, 22, 28];

/// Fraction (permille) of candidate lowland/rim hexes carved into liquid hydrocarbon seas.
pub const TITAN_SEA_CHANCE_PM: u32 = 220;

/// One `Highland` hex in this many gets abundant water-ice bedrock (no deposit already present).
pub const TITAN_ICE_ONE_IN: u32 = 3;
/// Amount range of a Titan water-ice bedrock deposit.
pub const TITAN_ICE_AMOUNT: (i32, i32) = (80, 160);

/// One `Plain` hex in this many gets equatorial tholin dunes.
pub const TITAN_THOLIN_ONE_IN: u32 = 4;
/// Amount range of a tholin dunes deposit.
pub const TITAN_THOLIN_AMOUNT: (i32, i32) = (70, 140);

/// One `Plain` or `Highland` hex in this many gets a cryovolcanic fracture vent.
pub const TITAN_CRYO_VENT_ONE_IN: u32 = 13;
/// Amount range of a cryovolcanic vent deposit.
pub const TITAN_CRYO_VENT_AMOUNT: (i32, i32) = (90, 170);

/// One `HydrocarbonSea` or coastal `Plain` hex in this many hosts a rich `HydrocarbonLake` intake.
pub const TITAN_LAKE_ONE_IN: u32 = 3;
/// Amount range of a liquid hydrocarbon lake deposit.
pub const TITAN_LAKE_AMOUNT: (i32, i32) = (90, 180);

/// Rare exogenous impact `Minerals` pockets near craters (one in this many eligible crater hexes).
pub const TITAN_MINERALS_ONE_IN: u32 = 9;
/// Amount range of a rare Titan impact mineral deposit.
pub const TITAN_MINERAL_AMOUNT: (i32, i32) = (35, 80);

/// Every Titan start site guarantees water-ice bedrock within `BUILD_MAX_RANGE` (3)...
pub const TITAN_START_ICE_RADIUS: u32 = 3;
/// ...holding at least this many water-ice deposits: one `IceMiner` cannot feed a Titan habitat,
/// greenhouse and electrolyser, and starts with a single deposit in reach never reached a positive
/// Water balance (rules 20)...
pub const TITAN_START_ICE_DEPOSITS: usize = 2;
/// ...liquid hydrocarbon lake intake within `BUILD_MAX_RANGE` (3)...
pub const TITAN_START_LAKE_RADIUS: u32 = 3;
/// ...tholin dunes within `BUILD_MAX_RANGE` (3)...
pub const TITAN_START_THOLIN_RADIUS: u32 = 3;
/// ...a cryovolcanic vent within exploration range...
pub const TITAN_START_VENT_RADIUS: u32 = 4;
/// ...and a contested/accessible exogenous mineral pocket within exploration range.
pub const TITAN_START_MINERALS_RADIUS: u32 = 5;
