//! Titan climate tables: deterministic methane weather cycle and subsurface ocean milestones.
//! Placeholder balance values: tune with the sim CLI.

/// Number of turns with a Titan colony before storms may begin.
pub const TITAN_WEATHER_GRACE_TURNS: u32 = 5;

/// Minimum `Haze` turns after a storm ends before another weather shift can start.
pub const TITAN_WEATHER_COOLDOWN_TURNS: u8 = 4;

/// Chance (permille) per eligible turn for methane weather to intensify.
pub const TITAN_WEATHER_START_CHANCE_PM: u32 = 220;

/// Chance (permille) that an active weather event is `CryoSquall` rather than `MethaneRain`.
pub const TITAN_SQUALL_CHANCE_PM: u32 = 400;

/// Duration range (turns, inclusive) of `MethaneRain`.
pub const TITAN_RAIN_RANGE: (i32, i32) = (3, 5);

/// Duration range (turns, inclusive) of `CryoSquall`.
pub const TITAN_SQUALL_RANGE: (i32, i32) = (2, 4);

/// `CryoTurbine` output multiplier (permille) during `Haze`, `MethaneRain`, `CryoSquall`.
pub const TITAN_TURBINE_PERMILLE: [i64; 3] = [1000, 1400, 1750];

/// `MethaneHarvester` output multiplier (permille) during `Haze`, `MethaneRain`, `CryoSquall`.
pub const TITAN_HARVESTER_PERMILLE: [i64; 3] = [1000, 1250, 1350];

/// Cryogenic heating `Energy` upkeep multiplier (permille) on Titan during `Haze`, `MethaneRain`, `CryoSquall`.
pub const TITAN_HEATING_PERMILLE: [i64; 3] = [1000, 1250, 1600];

/// Vision radius penalty on Titan during `CryoSquall` (cancelled by an active `RadarOrbiter`).
pub const TITAN_SQUALL_VISION_PENALTY: u32 = 1;

/// Extra vision radius around each operational `AeroHub` on Titan.
pub const AERO_HUB_VISION_BONUS: u32 = 2;

/// Subsurface ocean science added each turn per operational `OceanDrill`.
pub const OCEAN_SCIENCE_PER_DRILL: i64 = 8;

/// Subsurface ocean science added each turn per operational `AeroHub`.
pub const OCEAN_SCIENCE_PER_AERO_HUB: i64 = 4;

/// Subsurface ocean science added each turn per active `RadarOrbiter` at `TitanOrbit`.
pub const OCEAN_SCIENCE_PER_RADAR: i64 = 2;

/// Global ocean mapping milestones that emit `Event::TitanOceanMilestone`.
pub const TITAN_OCEAN_MILESTONES: [i64; 3] = [30, 75, 130];

/// Per-player subsurface ocean science contribution needed for `TitanGoalId::SubsurfaceOcean`.
pub const TITAN_OCEAN_PLAYER_TARGET: i64 = 36;

/// Global subsurface ocean mapping threshold required alongside the personal contribution.
pub const fn titan_ocean_global_target(players: usize) -> i64 {
    let extra = if players > 1 { (players - 1) as i64 } else { 0 };
    36 + 15 * extra
}
