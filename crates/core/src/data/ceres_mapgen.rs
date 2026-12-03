//! Tunables for the NASA Dawn Ceres surface generator (`crates/core/src/layer.rs`).

/// Salt that makes the Ceres map independent of Moon, Mars, and Titan for the same game seed.
pub const CERES_SEED_SALT: u64 = 0x4345_5245_532D_3230;

/// Radii tried, smallest first, until every player gets a fair colony site.
pub const CERES_RADII: [u32; 4] = [10, 12, 16, 20];

/// One `Plain` or `Highland` hex in this many gets a `WaterIce` pocket.
pub const CERES_ICE_ONE_IN: u32 = 6;
/// Amount range of a Ceres water-ice deposit.
pub const CERES_ICE_AMOUNT: (i32, i32) = (60, 130);

/// One `Plain` or `CraterFloor` hex in this many hosts an Occator-style `BrineFacula` dome.
pub const CERES_BRINE_ONE_IN: u32 = 7;
/// Amount range of a Ceres brine facula deposit.
pub const CERES_BRINE_AMOUNT: (i32, i32) = (70, 140);

/// One `Plain` or `Highland` hex in this many hosts Ernutet-style `OrganicClay`.
pub const CERES_CLAY_ONE_IN: u32 = 8;
/// Amount range of a Ceres organic-clay deposit.
pub const CERES_CLAY_AMOUNT: (i32, i32) = (65, 130);

/// Every Ceres start site guarantees `WaterIce` within `BUILD_MAX_RANGE` (3)...
pub const CERES_START_ICE_RADIUS: u32 = 3;
/// ...`Minerals` within `BUILD_MAX_RANGE` (3)...
pub const CERES_START_MINERALS_RADIUS: u32 = 3;
/// ...`BrineFacula` within `BUILD_MAX_RANGE` (3)...
pub const CERES_START_BRINE_RADIUS: u32 = 3;
/// ...and `OrganicClay` within `BUILD_MAX_RANGE` (3).
pub const CERES_START_CLAY_RADIUS: u32 = 3;
