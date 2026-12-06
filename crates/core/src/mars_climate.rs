//! Mars climate: deterministic dust storms and terraforming atmosphere progress.

use crate::data::mars_climate as tables;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::state::{GameState, StructureKind};
use crate::turn::Event;

/// Intensity of a Martian dust storm. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum DustLevel {
    /// Clear sky: full solar output.
    Clear = 0,
    /// Regional storm: Mars solar output halved.
    Regional = 1,
    /// Planet-encircling global storm: Mars solar output at 25 % and launch exports halved.
    Global = 2,
}

impl DustLevel {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Stable snake_case key; locale keys are `mars_dust.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            DustLevel::Clear => "clear",
            DustLevel::Regional => "regional",
            DustLevel::Global => "global",
        }
    }

    /// Dust level from its code.
    pub const fn from_code(c: u8) -> Option<DustLevel> {
        match c {
            0 => Some(DustLevel::Clear),
            1 => Some(DustLevel::Regional),
            2 => Some(DustLevel::Global),
            _ => None,
        }
    }

    /// Mars `SolarArray` output multiplier in permille.
    pub const fn solar_permille(self) -> i64 {
        match self {
            DustLevel::Clear => tables::DUST_SOLAR_PERMILLE[0],
            DustLevel::Regional => tables::DUST_SOLAR_PERMILLE[1],
            DustLevel::Global => tables::DUST_SOLAR_PERMILLE[2],
        }
    }
}

/// Advances Mars dust storms and terraforming atmosphere once at least one Mars colony exists.
pub(crate) fn run(state: &mut GameState, events: &mut Vec<Event>) {
    if state.mars_colonies.is_empty() {
        return;
    }
    state.mars_active_turns = state.mars_active_turns.saturating_add(1);

    // 1. Atmosphere generation from operational AtmoProcessors and OrbitalMirrors at MarsOrbit.
    let turn = state.turn;
    let prev_atmo = state.mars_atmosphere;
    let mut added_total = 0i64;
    for pi in 0..state.players.len() {
        let Some((id, atmo_pm)) = state
            .players
            .get(pi)
            .map(|p| (p.id, p.superpower.mars_atmo_permille()))
        else {
            continue;
        };
        let processors = i64::try_from(
            state
                .mars_structures
                .values()
                .filter(|s| {
                    s.owner == id && s.kind == StructureKind::AtmoProcessor && s.operational()
                })
                .count(),
        )
        .unwrap_or(0);
        let mirrors = i64::try_from(
            state
                .satellites
                .values()
                .filter(|s| {
                    s.owner == id
                        && s.kind == SatelliteKind::OrbitalMirror
                        && s.node == OrbitalNode::MarsOrbit
                        && s.arrival_turn <= turn
                })
                .count(),
        )
        .unwrap_or(0);
        let raw_gain = processors
            .saturating_mul(tables::ATMO_PER_PROCESSOR)
            .saturating_mul(atmo_pm)
            / 1000
            + mirrors.saturating_mul(tables::ATMO_PER_MIRROR);
        let asi_pm = crate::asi::science_permille(state, id, Some(crate::layer::LayerId::Mars));
        let gain = raw_gain.saturating_mul(asi_pm) / 1000;
        if gain > 0 {
            if let Some(p) = state.players.get_mut(pi) {
                p.mars_goals.atmo_contributed = p.mars_goals.atmo_contributed.saturating_add(gain);
            }
            added_total = added_total.saturating_add(gain);
        }
    }
    state.mars_atmosphere = state.mars_atmosphere.saturating_add(added_total);
    for (idx, threshold) in tables::MARS_ATMO_MILESTONES.iter().enumerate() {
        if prev_atmo < *threshold && state.mars_atmosphere >= *threshold {
            let level = u8::try_from(idx + 1).unwrap_or(u8::MAX);
            events.push(Event::MarsAtmosphereMilestone { level });
        }
    }

    // 2. Dust storm state machine (starts after the landing grace period).
    if state.mars_dust_turns_left > 0 {
        state.mars_dust_turns_left -= 1;
        if state.mars_dust_turns_left == 0 {
            state.mars_dust_level = DustLevel::Clear;
            state.mars_dust_cooldown = tables::DUST_COOLDOWN_TURNS;
            events.push(Event::MarsDustStormEnded);
        }
        return;
    }
    if state.mars_dust_cooldown > 0 {
        state.mars_dust_cooldown -= 1;
        return;
    }
    if state.mars_active_turns <= tables::DUST_GRACE_TURNS {
        return;
    }
    if state.rng.chance(tables::DUST_START_CHANCE_PM, 1000) {
        let level = if state.rng.chance(tables::DUST_GLOBAL_CHANCE_PM, 1000) {
            DustLevel::Global
        } else {
            DustLevel::Regional
        };
        let (lo, hi) = match level {
            DustLevel::Regional => tables::DUST_REGIONAL_RANGE,
            DustLevel::Global => tables::DUST_GLOBAL_RANGE,
            DustLevel::Clear => (1, 1),
        };
        let duration = u8::try_from(state.rng.range_i32(lo, hi)).unwrap_or(2);
        state.mars_dust_level = level;
        state.mars_dust_turns_left = duration;
        events.push(Event::MarsDustStormStarted { level, duration });
    }
}
