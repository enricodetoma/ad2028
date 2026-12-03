//! Tunables for the NASA Galileo / Europa Clipper surface generator (`crates/core/src/layer.rs`).

/// Salt that makes the Europa map independent of Moon, Mars, Titan, and Ceres for the same seed.
pub const EUROPA_SEED_SALT: u64 = 0x4555_524F_5041_3230;

/// Radii tried, smallest first, until every player gets a fair colony site.
pub const EUROPA_RADII: [u32; 4] = [10, 12, 16, 20];

/// Chance (permille) for an eligible interior `CraterFloor`/`Plain` hex to become disrupted `ChaosIce`.
pub const EUROPA_CHAOS_CHANCE_PM: u32 = 280;

/// One buildable hex in this many gets a tidally flexed `LineaeCrack`.
pub const EUROPA_LINEAE_ONE_IN: u32 = 6;
/// Amount range of a `LineaeCrack` tidal/salt deposit.
pub const EUROPA_LINEAE_AMOUNT: (i32, i32) = (75, 145);

/// One `Plain` or `Highland` hex in this many gets a `WaterIce` bedrock pocket.
pub const EUROPA_ICE_ONE_IN: u32 = 5;
/// Amount range of a Europa water-ice deposit.
pub const EUROPA_ICE_AMOUNT: (i32, i32) = (65, 130);

/// One fractured/chaos margin hex in this many hosts a water-vapor `PlumeVent`.
pub const EUROPA_PLUME_ONE_IN: u32 = 9;
/// Amount range of a Europa `PlumeVent` deposit.
pub const EUROPA_PLUME_AMOUNT: (i32, i32) = (70, 135);

/// Rare impact silicate mineral pockets (`1` in N eligible crater rims).
pub const EUROPA_MINERALS_ONE_IN: u32 = 7;
/// Amount range of a Europa silicate `Minerals` pocket.
pub const EUROPA_MINERAL_AMOUNT: (i32, i32) = (45, 95);

/// Every Europa start site guarantees `LineaeCrack` within `BUILD_MAX_RANGE` (3)...
pub const EUROPA_START_LINEAE_RADIUS: u32 = 3;
/// ...`WaterIce` within `BUILD_MAX_RANGE` (3)...
pub const EUROPA_START_ICE_RADIUS: u32 = 3;
/// ...`PlumeVent` within `BUILD_MAX_RANGE` (3)...
pub const EUROPA_START_PLUME_RADIUS: u32 = 3;
/// ...and `Minerals` within `BUILD_MAX_RANGE` (3).
pub const EUROPA_START_MINERALS_RADIUS: u32 = 3;
