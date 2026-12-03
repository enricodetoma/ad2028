//! Ceres climate and prebiotic science tables. Placeholder balance values: tune with the sim CLI.

/// Turns with a Ceres colony before Main Belt hazards may begin.
pub const CERES_HAZARD_GRACE_TURNS: u32 = 5;

/// Minimum `Calm` turns after a hazard ends before another hazard can start.
pub const CERES_HAZARD_COOLDOWN_TURNS: u8 = 4;

/// Chance (permille) per eligible turn for a Ceres hazard to start.
pub const CERES_HAZARD_START_CHANCE_PM: u32 = 200;

/// Chance (permille) that a hazard is `BeltDebrisShower` rather than `VaporOutgassing`.
pub const CERES_DEBRIS_CHANCE_PM: u32 = 450;

/// Duration range (turns, inclusive) of `VaporOutgassing`.
pub const CERES_OUTGASSING_RANGE: (i32, i32) = (3, 4);

/// Duration range (turns, inclusive) of `BeltDebrisShower`.
pub const CERES_DEBRIS_RANGE: (i32, i32) = (2, 4);

/// `BrineExtractor` yield multiplier (permille) during `Calm`, `VaporOutgassing`, `BeltDebrisShower`.
pub const CERES_BRINE_PERMILLE: [i64; 3] = [1000, 1350, 1000];

/// Surface `Energy` upkeep multiplier (permille) during `Calm`, `VaporOutgassing`, `BeltDebrisShower`.
pub const CERES_UPKEEP_PERMILLE: [i64; 3] = [1000, 1100, 1450];

/// Reduced `BeltDebrisShower` `Energy` upkeep multiplier (permille) when an active `BeltBeacon` is at `CeresOrbit`.
pub const CERES_DEBRIS_BEACON_PERMILLE: i64 = 1150;

/// Optical vision penalty during `VaporOutgassing` (cancelled by an active `DawnSurveyor` at `CeresOrbit`).
pub const CERES_OUTGASSING_VISION_PENALTY: u32 = 1;

/// Prebiotic science added per operational `BrineExtractor` each turn.
pub const CERES_SCIENCE_PER_BRINE: i64 = 5;

/// Prebiotic science added per operational `OrganicClayLab` each turn.
pub const CERES_SCIENCE_PER_CLAY: i64 = 7;

/// Prebiotic science added per active `DawnSurveyor` at `CeresOrbit` each turn.
pub const CERES_SCIENCE_PER_DAWN: i64 = 3;

/// Per-player prebiotic science contribution needed for `CeresGoalId::CeresPrebioticSurvey` & Pillar 1.
pub const CERES_SCIENCE_PLAYER_TARGET: i64 = 36;

/// Global Ceres prebiotic science threshold required alongside the personal contribution.
pub const fn ceres_science_global_target(players: usize) -> i64 {
    let extra = if players > 1 { (players - 1) as i64 } else { 0 };
    36 + 15 * extra
}
