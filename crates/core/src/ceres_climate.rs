//! Ceres hazard cycle (transient water-vapor outgassing & Main Belt debris showers) and prebiotic survey.

use crate::astrobiology::AstrobiologyPillar;
use crate::data::ceres_climate as tables;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::layer::LayerId;
use crate::state::GameState;
use crate::turn::Event;

/// Active surface hazard on Ceres. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum CeresHazard {
    /// Clear Main Belt vacuum: baseline extraction and upkeep.
    Calm = 0,
    /// Transient subsurface water-vapor outgassing: boosts `BrineExtractor`, trims vision unless `DawnSurveyor` is active.
    VaporOutgassing = 1,
    /// Main Belt micrometeoroid debris flux: spikes surface `Energy` upkeep unless `BeltBeacon` is active.
    BeltDebrisShower = 2,
}

impl CeresHazard {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Hazard from its stable code.
    pub const fn from_code(c: u8) -> Option<CeresHazard> {
        match c {
            0 => Some(CeresHazard::Calm),
            1 => Some(CeresHazard::VaporOutgassing),
            2 => Some(CeresHazard::BeltDebrisShower),
            _ => None,
        }
    }

    /// Stable snake_case key; locale keys are `ceres_hazard.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            CeresHazard::Calm => "calm",
            CeresHazard::VaporOutgassing => "vapor_outgassing",
            CeresHazard::BeltDebrisShower => "belt_debris_shower",
        }
    }

    /// `BrineExtractor` yield multiplier in permille.
    pub const fn brine_permille(self) -> i64 {
        match self {
            CeresHazard::Calm => tables::CERES_BRINE_PERMILLE[0],
            CeresHazard::VaporOutgassing => tables::CERES_BRINE_PERMILLE[1],
            CeresHazard::BeltDebrisShower => tables::CERES_BRINE_PERMILLE[2],
        }
    }

    /// Surface `Energy` upkeep multiplier in permille.
    pub const fn upkeep_permille(self, has_beacon: bool) -> i64 {
        match self {
            CeresHazard::Calm => tables::CERES_UPKEEP_PERMILLE[0],
            CeresHazard::VaporOutgassing => tables::CERES_UPKEEP_PERMILLE[1],
            CeresHazard::BeltDebrisShower => {
                if has_beacon {
                    tables::CERES_DEBRIS_BEACON_PERMILLE
                } else {
                    tables::CERES_UPKEEP_PERMILLE[2]
                }
            }
        }
    }
}

/// Advances Ceres prebiotic science and transitions the deterministic hazard state machine.
pub(crate) fn run(
    state: &mut GameState,
    active_brine: &[usize],
    active_clay: &[usize],
    events: &mut Vec<Event>,
) {
    let has_colonies = state
        .outer_surface(LayerId::Ceres)
        .is_some_and(|s| !s.colonies.is_empty());
    if !has_colonies {
        return;
    }

    let turn = state.turn;
    let mut added_total = 0i64;
    for pi in 0..state.players.len() {
        let Some((id, sci_pm)) = state
            .players
            .get(pi)
            .map(|p| (p.id, p.superpower.ceres_science_permille()))
        else {
            continue;
        };
        let brine = i64::try_from(active_brine.get(pi).copied().unwrap_or(0)).unwrap_or(0);
        let clay = i64::try_from(active_clay.get(pi).copied().unwrap_or(0)).unwrap_or(0);
        let dawns = i64::try_from(
            state
                .satellites
                .values()
                .filter(|s| {
                    s.owner == id
                        && s.kind == SatelliteKind::DawnSurveyor
                        && s.node == OrbitalNode::CeresOrbit
                        && s.arrival_turn <= turn
                })
                .count(),
        )
        .unwrap_or(0);
        let raw = brine
            .saturating_mul(tables::CERES_SCIENCE_PER_BRINE)
            .saturating_add(clay.saturating_mul(tables::CERES_SCIENCE_PER_CLAY))
            .saturating_add(dawns.saturating_mul(tables::CERES_SCIENCE_PER_DAWN));
        let asi_pm = crate::asi::science_permille(state, id, Some(LayerId::Ceres));
        let gain = raw.saturating_mul(sci_pm) / 1000 * asi_pm / 1000;
        if gain > 0 {
            if let Some(p) = state.players.get_mut(pi) {
                if let Some(slot) = p
                    .astrobiology
                    .pillar_progress
                    .get_mut(usize::from(AstrobiologyPillar::Ceres.code()))
                {
                    *slot = slot.saturating_add(gain);
                }
                if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Ceres) {
                    ps.science_total = ps.science_total.saturating_add(gain);
                }
            }
            added_total = added_total.saturating_add(gain);
        }
    }

    // Track hazard state transitions deterministically using GameState::rng.
    let active_turns;
    let hazard_turns_left;
    let hazard_cooldown;
    {
        let Some(surf) = state.outer_surface_mut(LayerId::Ceres) else {
            return;
        };
        surf.active_turns = surf.active_turns.saturating_add(1);
        surf.global_metric = surf.global_metric.saturating_add(added_total);
        active_turns = surf.active_turns;
        hazard_turns_left = surf.hazard_turns_left;
        hazard_cooldown = surf.hazard_cooldown;
    }

    if hazard_turns_left > 0 {
        let next_left = hazard_turns_left - 1;
        if let Some(surf) = state.outer_surface_mut(LayerId::Ceres) {
            surf.hazard_turns_left = next_left;
            if next_left == 0 {
                surf.hazard_level = CeresHazard::Calm.code();
                surf.hazard_cooldown = tables::CERES_HAZARD_COOLDOWN_TURNS;
                events.push(Event::SurfaceHazardChanged {
                    layer: LayerId::Ceres,
                    hazard: CeresHazard::Calm.code(),
                    duration: 0,
                });
            }
        }
    } else if hazard_cooldown > 0 {
        if let Some(surf) = state.outer_surface_mut(LayerId::Ceres) {
            surf.hazard_cooldown -= 1;
        }
    } else if active_turns > tables::CERES_HAZARD_GRACE_TURNS
        && state.rng.chance(tables::CERES_HAZARD_START_CHANCE_PM, 1000)
    {
        let hazard = if state.rng.chance(tables::CERES_DEBRIS_CHANCE_PM, 1000) {
            CeresHazard::BeltDebrisShower
        } else {
            CeresHazard::VaporOutgassing
        };
        let range = match hazard {
            CeresHazard::Calm => (0, 0),
            CeresHazard::VaporOutgassing => tables::CERES_OUTGASSING_RANGE,
            CeresHazard::BeltDebrisShower => tables::CERES_DEBRIS_RANGE,
        };
        let duration = u8::try_from(state.rng.range_i32(range.0, range.1)).unwrap_or(3);
        if let Some(surf) = state.outer_surface_mut(LayerId::Ceres) {
            surf.hazard_level = hazard.code();
            surf.hazard_turns_left = duration;
        }
        events.push(Event::SurfaceHazardChanged {
            layer: LayerId::Ceres,
            hazard: hazard.code(),
            duration,
        });
    }
}
