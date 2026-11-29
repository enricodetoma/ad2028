//! Tunables for the Mars surface generator (`crates/core/src/layer.rs`).

/// Salt that makes the Mars map independent of the lunar one for the same game seed.
pub const MARS_SEED_SALT: u64 = 0x4D41_5253_2D32_3032;

/// Radii tried, smallest first, until every player gets a fair colony site.
pub const MARS_RADII: [u32; 4] = [14, 18, 22, 28];

/// One plain or highland hex in this many gets a subsurface water-ice deposit.
pub const MARS_ICE_ONE_IN: u32 = 6;
/// Amount range of a Martian subsurface ice deposit.
pub const MARS_ICE_AMOUNT: (i32, i32) = (60, 140);

/// One buildable hex in this many gets a geothermal vent.
pub const MARS_GEO_ONE_IN: u32 = 14;
/// Amount range of a geothermal deposit.
pub const MARS_GEO_AMOUNT: (i32, i32) = (80, 160);

/// Amount range for minerals converted from Helium-3 or placed near start sites.
pub const MARS_MINERAL_AMOUNT: (i32, i32) = (40, 100);

/// Every Mars start site guarantees minerals within `BUILD_MAX_RANGE` (3)...
pub const MARS_START_MINERALS_RADIUS: u32 = 3;
/// ...water ice within `BUILD_MAX_RANGE` (3)...
pub const MARS_START_ICE_RADIUS: u32 = 3;
/// ...and a geothermal vent within this exploration distance.
pub const MARS_START_GEO_RADIUS: u32 = 5;
