//! Climate model tables. Placeholder balance values.

/// Anomaly at the start of the game.
pub const ANOMALY_START: i64 = 100;
/// The anomaly never exceeds this.
pub const ANOMALY_MAX: i64 = 6000;
/// Anomaly values at which disaster levels 1, 2, 3 begin.
pub const THRESHOLDS: [i64; 3] = [600, 1500, 3000];
/// Credits income reduction (permille) per disaster level.
pub const PENALTY_PER_LEVEL: i64 = 150;
/// Extra reduction range (permille, exclusive upper bound) drawn once when a level is crossed.
pub const SEVERITY_MAX: i32 = 100;
/// Cargo deliveries are reduced by the climate penalty from this level on.
pub const CARGO_PENALTY_LEVEL: u8 = 2;

/// Warming added every turn before shade (also the global shade needed to hold the anomaly steady).
pub const fn warming(turn: u32) -> i64 {
    let w = 4 + (turn / 2) as i64;
    if w > 60 {
        60
    } else {
        w
    }
}

/// Consecutive turns a player's shade share must stay at 100 % for goal 3.
pub const SHIELD_HOLD_TURNS: u8 = 3;
/// Consecutive turns of positive life-support balance without Earth cargo for goal 1.
pub const CLOSED_LOOP_TURNS: u8 = 5;
