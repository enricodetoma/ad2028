//! Europa magnetospheric radiation, tidal flexing cycles, and ocean life-search tables.

/// Turns with a Europa colony before magnetospheric / tidal cycles begin.
pub const EUROPA_CYCLE_GRACE_TURNS: u32 = 5;

/// Minimum `QuietTide` cooldown turns after an active cycle ends.
pub const EUROPA_CYCLE_COOLDOWN_TURNS: u8 = 4;

/// Chance (permille) per eligible turn for a cycle event to start.
pub const EUROPA_CYCLE_START_CHANCE_PM: u32 = 220;

/// Chance (permille) that a cycle event is `RadiationStorm` rather than `TidalFlex`.
pub const EUROPA_STORM_CHANCE_PM: u32 = 450;

/// Duration range (turns, inclusive) of `TidalFlex`.
pub const EUROPA_TIDAL_FLEX_RANGE: (i32, i32) = (3, 4);

/// Duration range (turns, inclusive) of `RadiationStorm`.
pub const EUROPA_RADIATION_STORM_RANGE: (i32, i32) = (2, 4);

/// `TidalHarness` yield multiplier (permille) during `QuietTide`, `TidalFlex`, `RadiationStorm`.
pub const EUROPA_TIDAL_PERMILLE: [i64; 3] = [1000, 1350, 1000];

/// `RadiolysisCollector` yield multiplier (permille) during `QuietTide`, `TidalFlex`, `RadiationStorm`.
pub const EUROPA_RADIOLYSIS_PERMILLE: [i64; 3] = [1000, 1000, 1400];

/// Surface `Energy` upkeep multiplier (permille) on unshielded structures during `QuietTide`, `TidalFlex`, `RadiationStorm`.
pub const EUROPA_UPKEEP_PERMILLE: [i64; 3] = [1000, 1100, 1550];

/// Upkeep multiplier reduction (permille points) granted by an active `JovianRelay` at `JovianFlyby`.
pub const EUROPA_RELAY_SHIELD_REDUCTION_PM: i64 = 300;

/// Upkeep multiplier reduction (permille points) granted by `RadiotrophicShielding` tech.
pub const EUROPA_RADIOTROPHIC_REDUCTION_PM: i64 = 200;

/// Optical/radar science added per operational `CryobotDock` each turn.
pub const EUROPA_SCIENCE_PER_CRYOBOT: i64 = 6;

/// Science added per operational `AstroBioLab` each turn.
pub const EUROPA_SCIENCE_PER_BIOLAB: i64 = 8;

/// Science added per active `ClipperProbe` at `JovianFlyby` each turn.
pub const EUROPA_SCIENCE_PER_CLIPPER: i64 = 4;

/// Per-player ocean science threshold required for `EuropaGoalId::EuropaOceanLifeSearch` & Pillar 2.
pub const EUROPA_SCIENCE_PLAYER_TARGET: i64 = 500;

/// Global Europa ocean science threshold required alongside the personal contribution.
pub const fn europa_science_global_target(players: usize) -> i64 {
    let extra = if players > 1 { (players - 1) as i64 } else { 0 };
    500 + 240 * extra
}
