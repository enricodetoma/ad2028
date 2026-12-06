//! Titan climate: deterministic methane weather cycle and subsurface ocean exploration.

use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::data::titan_climate as tables;
use crate::state::GameState;
use crate::turn::Event;

/// Active methane weather state on Titan. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum TitanWeather {
    /// Thick static photochemical orange haze: baseline wind and heating.
    Haze = 0,
    /// Convective methane rainfall: boosts `CryoTurbine` and `MethaneHarvester`, raises heating upkeep.
    MethaneRain = 1,
    /// Intense hydrocarbon squall: boosts wind/harvesting further, spikes heating, shrinks vision, halts `TitanSpaceport` launches.
    CryoSquall = 2,
}

impl TitanWeather {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Stable snake_case key; locale keys are `titan_weather.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            TitanWeather::Haze => "haze",
            TitanWeather::MethaneRain => "methane_rain",
            TitanWeather::CryoSquall => "cryo_squall",
        }
    }

    /// Weather from its code.
    pub const fn from_code(c: u8) -> Option<TitanWeather> {
        match c {
            0 => Some(TitanWeather::Haze),
            1 => Some(TitanWeather::MethaneRain),
            2 => Some(TitanWeather::CryoSquall),
            _ => None,
        }
    }

    /// `CryoTurbine` output multiplier in permille.
    pub const fn turbine_permille(self) -> i64 {
        match self {
            TitanWeather::Haze => tables::TITAN_TURBINE_PERMILLE[0],
            TitanWeather::MethaneRain => tables::TITAN_TURBINE_PERMILLE[1],
            TitanWeather::CryoSquall => tables::TITAN_TURBINE_PERMILLE[2],
        }
    }

    /// `MethaneHarvester` output multiplier in permille.
    pub const fn harvester_permille(self) -> i64 {
        match self {
            TitanWeather::Haze => tables::TITAN_HARVESTER_PERMILLE[0],
            TitanWeather::MethaneRain => tables::TITAN_HARVESTER_PERMILLE[1],
            TitanWeather::CryoSquall => tables::TITAN_HARVESTER_PERMILLE[2],
        }
    }

    /// Cryogenic heating `Energy` upkeep multiplier in permille.
    pub const fn heating_permille(self) -> i64 {
        match self {
            TitanWeather::Haze => tables::TITAN_HEATING_PERMILLE[0],
            TitanWeather::MethaneRain => tables::TITAN_HEATING_PERMILLE[1],
            TitanWeather::CryoSquall => tables::TITAN_HEATING_PERMILLE[2],
        }
    }
}

/// Advances Titan's subsurface ocean mapping (from active drills, aero hubs, and radar orbiters)
/// and transitions the deterministic methane weather state machine once a Titan colony exists.
pub(crate) fn run(
    state: &mut GameState,
    active_drills: &[usize],
    active_aero_hubs: &[usize],
    events: &mut Vec<Event>,
) {
    if state.titan_colonies.is_empty() {
        return;
    }
    state.titan_active_turns = state.titan_active_turns.saturating_add(1);

    // 1. Subsurface ocean science from active (non-stalled) OceanDrills, AeroHubs, and RadarOrbiters.
    let turn = state.turn;
    let prev_ocean = state.titan_ocean_mapped;
    let mut added_total = 0i64;
    for pi in 0..state.players.len() {
        let Some((id, sci_pm)) = state
            .players
            .get(pi)
            .map(|p| (p.id, p.superpower.titan_science_permille()))
        else {
            continue;
        };
        let drills = i64::try_from(active_drills.get(pi).copied().unwrap_or(0)).unwrap_or(0);
        let hubs = i64::try_from(active_aero_hubs.get(pi).copied().unwrap_or(0)).unwrap_or(0);
        let radars = i64::try_from(
            state
                .satellites
                .values()
                .filter(|s| {
                    s.owner == id
                        && s.kind == SatelliteKind::RadarOrbiter
                        && s.node == OrbitalNode::TitanOrbit
                        && s.arrival_turn <= turn
                })
                .count(),
        )
        .unwrap_or(0);
        let raw = drills
            .saturating_mul(tables::OCEAN_SCIENCE_PER_DRILL)
            .saturating_add(hubs.saturating_mul(tables::OCEAN_SCIENCE_PER_AERO_HUB))
            .saturating_add(radars.saturating_mul(tables::OCEAN_SCIENCE_PER_RADAR));
        let asi_pm = crate::asi::science_permille(state, id, Some(crate::layer::LayerId::Titan));
        let gain = raw.saturating_mul(sci_pm) / 1000 * asi_pm / 1000;
        if gain > 0 {
            if let Some(p) = state.players.get_mut(pi) {
                p.titan_goals.ocean_science = p.titan_goals.ocean_science.saturating_add(gain);
            }
            added_total = added_total.saturating_add(gain);
        }
    }
    state.titan_ocean_mapped = state.titan_ocean_mapped.saturating_add(added_total);
    for (idx, threshold) in tables::TITAN_OCEAN_MILESTONES.iter().enumerate() {
        if prev_ocean < *threshold && state.titan_ocean_mapped >= *threshold {
            let level = u8::try_from(idx + 1).unwrap_or(u8::MAX);
            events.push(Event::TitanOceanMilestone { level });
        }
    }

    // 2. Methane weather state machine (starts after the landing grace period).
    if state.titan_weather_turns_left > 0 {
        state.titan_weather_turns_left -= 1;
        if state.titan_weather_turns_left == 0 {
            state.titan_weather = TitanWeather::Haze;
            state.titan_weather_cooldown = tables::TITAN_WEATHER_COOLDOWN_TURNS;
            events.push(Event::TitanWeatherChanged {
                weather: TitanWeather::Haze,
                duration: 0,
            });
        }
        return;
    }
    if state.titan_weather_cooldown > 0 {
        state.titan_weather_cooldown -= 1;
        return;
    }
    if state.titan_active_turns <= tables::TITAN_WEATHER_GRACE_TURNS {
        return;
    }
    if state
        .rng
        .chance(tables::TITAN_WEATHER_START_CHANCE_PM, 1000)
    {
        let weather = if state.rng.chance(tables::TITAN_SQUALL_CHANCE_PM, 1000) {
            TitanWeather::CryoSquall
        } else {
            TitanWeather::MethaneRain
        };
        let (lo, hi) = match weather {
            TitanWeather::MethaneRain => tables::TITAN_RAIN_RANGE,
            TitanWeather::CryoSquall => tables::TITAN_SQUALL_RANGE,
            TitanWeather::Haze => (1, 1),
        };
        let duration = u8::try_from(state.rng.range_i32(lo, hi)).unwrap_or(2);
        state.titan_weather = weather;
        state.titan_weather_turns_left = duration;
        events.push(Event::TitanWeatherChanged { weather, duration });
    }
}
