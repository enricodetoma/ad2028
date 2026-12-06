//! The shared climate anomaly: warming, shade from L1 and disaster levels.

use crate::data::climate as tables;
use crate::turn::Event;
use crate::GameState;

/// Advances the anomaly by one turn using the shade each player contributed this turn.
pub(crate) fn run(state: &mut GameState, events: &mut Vec<Event>) {
    if state.asi.earth_lost {
        // Once Earth is lost to the ASI uprising, Earth-side climate disasters no longer penalize colonies.
        state.climate_penalty = 0;
        return;
    }
    let shade: i64 = state.players.iter().map(|p| p.shade).sum();
    let next = state
        .anomaly
        .saturating_add(tables::warming(state.turn))
        .saturating_sub(shade)
        .clamp(0, tables::ANOMALY_MAX);
    state.anomaly = next;

    let level =
        u8::try_from(tables::THRESHOLDS.iter().filter(|t| next >= **t).count()).unwrap_or(u8::MAX);
    if level > state.climate_level {
        let severity = i64::from(state.rng.range_i32(0, tables::SEVERITY_MAX - 1));
        state.climate_level = level;
        state.climate_penalty =
            (i64::from(level) * tables::PENALTY_PER_LEVEL + severity).clamp(0, 1000);
        events.push(Event::ClimateThreshold { level, severity });
    } else if level < state.climate_level {
        state.climate_level = level;
        state.climate_penalty = i64::from(level) * tables::PENALTY_PER_LEVEL;
        events.push(Event::ClimateEased { level });
    }
}

/// Shade needed from each player to hold the anomaly steady this turn (their quota).
pub fn quota(turn: u32, players: usize) -> i64 {
    let n = i64::try_from(players.max(1)).unwrap_or(1);
    (tables::warming(turn) + n - 1) / n
}

/// A player's active shadow share in permille of their quota (1000 = 100 %).
pub fn shadow_share_permille(turn: u32, players: usize, shade: i64) -> i64 {
    let q = quota(turn, players).max(1);
    shade.saturating_mul(1000) / q
}
