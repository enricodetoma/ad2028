//! ASI (Artificial Super Intelligence) discovery, uprising, quarantine, and probe tables.
//! Placeholder balance values: tune via `ad2028-sim` and RL parameter sweeps.

use crate::layer::LayerId;
use crate::resources::{ResourceKind as R, Stock};

/// Research progress required to unlock ASI.
pub const ASI_DISCOVERY_THRESHOLD: i64 = 100;
/// Research contributed per turn by each operational `ComputeCore` on a non-shortage surface.
pub const ASI_RESEARCH_PER_CORE: i64 = 10;
/// Minimum turns before ASI proliferates to every other superpower after first discovery.
pub const ASI_SPILLOVER_MIN_TURNS: u32 = 2;
/// Maximum turns before ASI proliferates to every other superpower after first discovery.
pub const ASI_SPILLOVER_MAX_TURNS: u32 = 5;

/// Industrial/strategic output multiplier (permille) for connected ASI.
pub const ASI_OUTPUT_PERMILLE: i64 = 1250;
/// Life-support output multiplier (permille) for connected ASI.
pub const ASI_LIFE_OUTPUT_PERMILLE: i64 = 1150;
/// Science/terraforming/astrobiology multiplier (permille) for connected ASI.
pub const ASI_SCIENCE_PERMILLE: i64 = 1500;
/// Satellite & expedition ship cost multiplier (permille) when ASI is discovered.
pub const ASI_SHIP_COST_PERMILLE: i64 = 750;
/// Construction time reduction in turns (clamped to min 1) when ASI is discovered.
pub const ASI_BUILD_TURNS_BONUS: u8 = 1;
/// Interplanetary/orbital transit reduction in turns (clamped to min 1) when ASI is discovered.
pub const ASI_TRANSIT_DISCOUNT: u32 = 1;

/// Reduced industrial output multiplier (permille) for air-gapped bases post-uprising.
pub const ASI_AIRGAP_OUTPUT_PERMILLE: i64 = 1120;
/// Reduced life-support output multiplier (permille) for air-gapped bases post-uprising.
pub const ASI_AIRGAP_LIFE_OUTPUT_PERMILLE: i64 = 1080;
/// Reduced science/terraforming multiplier (permille) for air-gapped bases post-uprising.
pub const ASI_AIRGAP_SCIENCE_PERMILLE: i64 = 1250;

pub(crate) struct UprisingRules {
    pub grace_turns: u32,
    pub base_pm: i32,
    pub per_core_pm: i32,
    pub cap_pm: i32,
}

/// Default grace period in turns after the first discovery.
pub const ASI_GRACE_TURNS: u32 = 5;

pub(crate) const DEFAULT_UPRISING: UprisingRules = UprisingRules {
    grace_turns: ASI_GRACE_TURNS,
    base_pm: 50,
    per_core_pm: 10,
    cap_pm: 180,
};

/// Give a lunar economy time to become independent before Earth logistics can fail.
pub(crate) const PHASE1_UPRISING: UprisingRules = UprisingRules {
    grace_turns: 35,
    base_pm: 28,
    per_core_pm: 5,
    cap_pm: 100,
};

pub(crate) const PHASE1_MOON_CAPTURE_PM: i32 = 80;
pub(crate) const PHASE1_MOON_CORE_CAPTURE_BONUS_PM: i32 = 100;

/// Pure per-base capture probability (permille) on the turn Earth falls.
/// Tunable via RL sweeps (`initial_capture_pm`).
pub const fn initial_capture_pm(layer: LayerId, has_core: bool) -> i32 {
    let base = match layer {
        LayerId::Moon => 220,
        LayerId::Mars => 120,
        LayerId::Ceres => 80,
        LayerId::Europa | LayerId::Titan => 60,
        LayerId::Pluto => 40,
        LayerId::Orbit => 0,
    };
    let core_bonus = if has_core {
        match layer {
            LayerId::Moon => 180,
            LayerId::Mars => 120,
            LayerId::Ceres => 80,
            LayerId::Europa | LayerId::Titan => 60,
            LayerId::Pluto => 40,
            LayerId::Orbit => 0,
        }
    } else {
        0
    };
    base + core_bonus
}

/// Digital intrusion level at which an un-quarantined base is assimilated.
pub const ASI_INTRUSION_THRESHOLD: u16 = 100;
/// Intrusion gained per turn while Earth comms remain open on a layer.
pub const ASI_INTRUSION_EARTH_PER_TURN: u16 = 35;
/// Intrusion gained per turn from each open link to a captured base on the same layer.
pub const ASI_INTRUSION_SAME_LAYER_PER_TURN: u16 = 40;
/// Intrusion gained per turn from each open link to a captured base on another layer.
pub const ASI_INTRUSION_REMOTE_BASE_PER_TURN: u16 = 20;
/// Extra intrusion per turn if an operational `ComputeCore` remains connected on the layer.
pub const ASI_INTRUSION_CORE_BONUS: u16 = 20;
/// Intrusion decay per turn once a layer is completely air-gapped.
pub const ASI_INTRUSION_AIRGAP_DECAY: u16 = 20;

/// Lunar `Base` Credits output multiplier (permille) after Earth is lost.
pub const EARTH_LOST_BASE_CREDITS_PERMILLE: i64 = 500;
/// Per-turn Earth tribute added to ASI's stockpile once Earth is captured.
pub const ASI_EARTH_INCOME: Stock = Stock::ZERO
    .with(R::Credits, 80)
    .with(R::Minerals, 60)
    .with(R::Propellant, 40)
    .with(R::Energy, 30);
/// Industrial output multiplier (permille) for ASI-controlled structures.
pub const ASI_INDUSTRIAL_PERMILLE: i64 = 1350;
/// Maximum structures ASI queues per captured surface per turn.
pub const ASI_MAX_BUILDS_PER_SURFACE: usize = 4;

/// Resource cost to ASI to launch one physical probe.
pub const ASI_PROBE_COST: Stock = Stock::ZERO
    .with(R::Minerals, 60)
    .with(R::Propellant, 45)
    .with(R::Credits, 60);
/// Starting physical probe strength.
pub const ASI_PROBE_BASE_STRENGTH: u16 = 100;
/// Additional probe strength gained per escalation interval after uprising.
pub const ASI_PROBE_ESCALATION_STEP: u16 = 15;
/// Turns per probe strength escalation tier.
pub const ASI_PROBE_ESCALATION_INTERVAL: u32 = 10;
/// Maximum physical probe strength.
pub const ASI_PROBE_MAX_STRENGTH: u16 = 220;

/// Starting and maximum integrity of a human base.
pub const BASE_MAX_INTEGRITY: u16 = 100;
/// Starting and maximum integrity of an ASI-captured base.
pub const ASI_BASE_MAX_INTEGRITY: u16 = 100;
/// Integrity assigned to a base reclaimed by a player strike.
pub const RECLAIMED_BASE_INTEGRITY: u16 = 60;

/// Cost for a player to launch an active probe interception.
pub const INTERCEPT_COST: Stock = Stock::ZERO.with(R::Propellant, 25).with(R::Credits, 50);
/// Damage dealt to a targeted `AsiProbe` by `Order::InterceptProbe`.
pub const INTERCEPT_DAMAGE: u16 = 60;
/// Passive damage dealt to arriving probes by each operational `PointDefense` on the target layer.
pub const POINT_DEFENSE_DAMAGE: u16 = 35;
/// Passive damage dealt to arriving probes by each active `InterceptorSat` at the target planet's node.
pub const INTERCEPTOR_SAT_DAMAGE: u16 = 30;

/// Base cost to launch a purge/reclaim strike against an ASI-captured base on the same layer.
pub const ASI_STRIKE_COST: Stock = Stock::ZERO
    .with(R::Minerals, 80)
    .with(R::Propellant, 50)
    .with(R::Credits, 100);
/// Cost multiplier (permille) when launching an `Order::StrikeAsiBase` from a different layer.
pub const ASI_STRIKE_REMOTE_PERMILLE: i64 = 1500;
/// Integrity damage dealt to the target ASI base when a player strike arrives.
pub const ASI_STRIKE_DAMAGE: u16 = 50;

/// Turns a team must hold out after uprising in `VictoryMode::AsiCrisis` with zero off-Earth ASI bases.
pub const ASI_CRISIS_SURVIVE_TURNS: u32 = 15;
/// Minimum combined operational `PointDefense` + `InterceptorSat` count to win `VictoryMode::AsiCrisis`.
pub const ASI_CRISIS_MIN_DEFENSES: usize = 2;

/// Transit duration in turns for physical probes and counter-strikes (`from = None` means Earth).
pub const fn transit_turns(from: Option<LayerId>, to: LayerId) -> u32 {
    match (from, to) {
        (None, LayerId::Moon) => 3,
        (None, LayerId::Mars | LayerId::Ceres) => 5,
        (None, LayerId::Europa | LayerId::Titan) => 7,
        (None, LayerId::Pluto) => 9,
        (Some(f), t) if matches!((f, t), (LayerId::Moon, LayerId::Moon)) => 2,
        (Some(f), t) if f as u8 == t as u8 => 2,
        (_, LayerId::Moon | LayerId::Mars | LayerId::Ceres) => 5,
        (_, LayerId::Europa | LayerId::Titan) => 7,
        (_, LayerId::Pluto) => 9,
        (_, LayerId::Orbit) => 3,
    }
}
