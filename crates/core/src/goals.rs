//! The four Phase 1 completion goals and the per-player phase state.

use crate::hash::Fnv1a64;

/// A completion goal. Codes are stable (locale keys `goal.<name>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum GoalId {
    /// Oxygen, water, food and energy positive for several turns without Earth cargo.
    ClosedLoop = 0,
    /// An operational electromagnetic catapult.
    MassDriver = 1,
    /// Active shadow share at 100 % of the quota, held for several turns.
    SolarShield = 2,
    /// The Mars colony ship frame assembled in lunar orbit or at L2.
    CislunarShipyard = 3,
}

impl GoalId {
    /// Number of goals.
    pub const COUNT: usize = 4;

    /// All goals in code order.
    pub const ALL: [GoalId; Self::COUNT] = [
        GoalId::ClosedLoop,
        GoalId::MassDriver,
        GoalId::SolarShield,
        GoalId::CislunarShipyard,
    ];

    /// Stable snake_case key; locale keys are `goal.<key>.name` / `.desc`.
    pub const fn key(self) -> &'static str {
        match self {
            GoalId::ClosedLoop => "closed_loop",
            GoalId::MassDriver => "mass_driver",
            GoalId::SolarShield => "solar_shield",
            GoalId::CislunarShipyard => "cislunar_shipyard",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Where a player stands in the campaign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PlayerPhase {
    /// Working on the four goals.
    Phase1 = 0,
    /// All four goals done; Mars content unlocks later.
    Phase1Complete = 1,
    /// The colony ship has left for Mars (stub: no Mars map yet, see `docs/extending.md`).
    Phase2 = 2,
}

impl PlayerPhase {
    /// Stable snake_case key; locale keys are `phase.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            PlayerPhase::Phase1 => "phase1",
            PlayerPhase::Phase1Complete => "phase1_complete",
            PlayerPhase::Phase2 => "phase2",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Progress towards the goals. Completed goals latch (they stay done).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct GoalProgress {
    /// Consecutive turns of positive life-support balance without cargo arrivals.
    pub closed_loop_streak: u8,
    /// Consecutive turns with shade share at 100 % or more.
    pub shield_streak: u8,
    /// Turn on which each goal was completed.
    pub done: [Option<u32>; GoalId::COUNT],
}

impl GoalProgress {
    /// Whether a goal is completed.
    pub fn is_done(&self, goal: GoalId) -> bool {
        self.done.get(goal as usize).is_some_and(|d| d.is_some())
    }

    /// Whether all four goals are completed.
    pub fn all_done(&self) -> bool {
        self.done.iter().all(|d| d.is_some())
    }

    /// Marks a goal done on `turn` (no effect if already done). Returns whether it changed.
    pub fn complete(&mut self, goal: GoalId, turn: u32) -> bool {
        match self.done.get_mut(goal as usize) {
            Some(slot) if slot.is_none() => {
                *slot = Some(turn);
                true
            }
            _ => false,
        }
    }

    /// Mixes the progress into a state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u8(self.closed_loop_streak);
        h.write_u8(self.shield_streak);
        for d in &self.done {
            h.write_u32(d.map_or(0, |t| t));
        }
    }
}

use crate::climate::shadow_share_permille;
use crate::data::climate as tables;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::state::{GameState, StructureKind};
use crate::turn::Event;

/// Evaluates the four goals at the end of a turn and handles the phase transition.
///
/// Completed goals latch. Players that finish the fourth goal on the same turn as the first
/// finisher all receive the Martian Pioneer flag (simultaneous finishers tie).
pub(crate) fn evaluate(state: &mut GameState, events: &mut Vec<Event>) {
    let turn = state.turn;
    let n_players = state.players.len();
    let mut finishers = Vec::new();
    for pi in 0..state.players.len() {
        let Some(id) = state.players.get(pi).map(|p| p.id) else {
            continue;
        };
        let md = state
            .structures
            .values()
            .any(|s| s.owner == id && s.kind == StructureKind::MassDriver && s.operational());
        let modules = state
            .satellites
            .values()
            .filter(|s| {
                s.owner == id
                    && s.kind == SatelliteKind::ShipyardModule
                    && s.arrival_turn <= turn
                    && matches!(s.node, OrbitalNode::LunarOrbit | OrbitalNode::L2)
            })
            .count();
        let has_foothold = [
            StructureKind::SolarArray,
            StructureKind::IceMiner,
            StructureKind::Greenhouse,
        ]
        .iter()
        .all(|k| {
            state
                .mars_structures
                .values()
                .any(|s| s.owner == id && s.kind == *k && s.operational())
        });
        let Some(p) = state.players.get_mut(pi) else {
            continue;
        };
        if p.phase == PlayerPhase::Phase2 {
            // Phase 2 goal: keep a working solar array, ice miner and greenhouse on Mars for a few turns.
            if p.mars_foothold.is_none() {
                p.mars_streak = if has_foothold && !p.in_shortage {
                    p.mars_streak.saturating_add(1)
                } else {
                    0
                };
                if p.mars_streak >= rules::MARS_FOOTHOLD_TURNS {
                    p.mars_foothold = Some(turn);
                    events.push(Event::MarsFootholdEstablished { player: id });
                }
            }
            continue;
        }
        if p.phase != PlayerPhase::Phase1 {
            continue;
        }
        // Goal 1: positive balances, no shortage, no cargo arrival this turn.
        let positive = rules::LIFE_SUPPORT.iter().all(|k| p.last_net.get(*k) > 0);
        let cond = positive && !p.in_shortage && p.last_cargo_turn != Some(turn);
        p.goals.closed_loop_streak = if cond {
            p.goals.closed_loop_streak.saturating_add(1)
        } else {
            0
        };
        // Goal 3: shade share at 100 % held for several turns.
        let share = shadow_share_permille(turn, n_players, p.shade);
        p.goals.shield_streak = if share >= 1000 {
            p.goals.shield_streak.saturating_add(1)
        } else {
            0
        };

        let mut newly = Vec::new();
        if p.goals.closed_loop_streak >= tables::CLOSED_LOOP_TURNS
            && p.goals.complete(GoalId::ClosedLoop, turn)
        {
            newly.push(GoalId::ClosedLoop);
        }
        if md && p.goals.complete(GoalId::MassDriver, turn) {
            newly.push(GoalId::MassDriver);
        }
        if p.goals.shield_streak >= tables::SHIELD_HOLD_TURNS
            && p.goals.complete(GoalId::SolarShield, turn)
        {
            newly.push(GoalId::SolarShield);
        }
        if u32::try_from(modules).unwrap_or(0) >= orbit::SHIPYARD_MODULES_REQUIRED
            && p.goals.complete(GoalId::CislunarShipyard, turn)
        {
            newly.push(GoalId::CislunarShipyard);
        }
        for goal in newly {
            events.push(Event::GoalCompleted { player: id, goal });
        }
        if p.goals.all_done() {
            p.phase = PlayerPhase::Phase1Complete;
            events.push(Event::Phase1Completed { player: id });
            finishers.push(id);
        }
    }
    let _ = finishers;
    // The Mars unlock belongs to a *team*: it is granted when every member has completed Phase 1.
    // Teams that complete on the same turn all receive it; solo players are teams of one.
    if state.pioneers.is_empty() {
        let mut teams: Vec<_> = state.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        for team in teams {
            let members: Vec<_> = state.players.iter().filter(|p| p.team == team).collect();
            if !members.is_empty()
                && members
                    .iter()
                    .all(|p| p.phase == PlayerPhase::Phase1Complete)
            {
                for m in members {
                    state.pioneers.push(m.id);
                    events.push(Event::MartianPioneer { player: m.id });
                }
            }
        }
        state.pioneers.sort();
    }
}
