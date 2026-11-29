//! Mars climate tables: deterministic dust storms and terraforming atmosphere milestones.
//! Placeholder balance values: tune with the sim CLI.

/// Number of turns with a Mars colony before dust storms may begin.
pub const DUST_GRACE_TURNS: u32 = 6;

/// Minimum clear turns after a dust storm ends before another can start.
pub const DUST_COOLDOWN_TURNS: u8 = 5;

/// Chance (permille) per eligible turn for a dust storm to begin.
pub const DUST_START_CHANCE_PM: u32 = 180;

/// Chance (permille) that a triggered storm is `Global` rather than `Regional`.
pub const DUST_GLOBAL_CHANCE_PM: u32 = 350;

/// Duration range (turns, inclusive) of a `Regional` dust storm.
pub const DUST_REGIONAL_RANGE: (i32, i32) = (3, 5);

/// Duration range (turns, inclusive) of a `Global` dust storm.
pub const DUST_GLOBAL_RANGE: (i32, i32) = (2, 4);

/// Mars `SolarArray` output multiplier (permille) during `Clear`, `Regional`, `Global`.
pub const DUST_SOLAR_PERMILLE: [i64; 3] = [1000, 500, 250];

/// Atmosphere added each turn per operational `AtmoProcessor`.
pub const ATMO_PER_PROCESSOR: i64 = 6;

/// Atmosphere added each turn per active `OrbitalMirror` at `MarsOrbit`.
pub const ATMO_PER_MIRROR: i64 = 2;

/// Global atmosphere milestones that emit `Event::MarsAtmosphereMilestone`.
pub const MARS_ATMO_MILESTONES: [i64; 3] = [60, 120, 240];

/// Per-player atmosphere contribution needed for `MarsGoalId::Terraforming`.
pub const MARS_ATMO_PLAYER_TARGET: i64 = 90;

/// Global Mars atmosphere threshold required alongside the personal contribution.
pub const fn mars_atmo_global_target(players: usize) -> i64 {
    let extra = if players > 1 { (players - 1) as i64 } else { 0 };
    90 + 35 * extra
}
