//! Europa magnetospheric radiation belts, tidal flexing cycles, and Astrobiology Pillar 2 telemetry.

use crate::astrobiology::AstrobiologyPillar;
use crate::data::europa_climate as tables;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::layer::LayerId;
use crate::state::GameState;
use crate::turn::Event;

/// Active magnetospheric / tidal state on Europa. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum EuropaCycle {
    /// Baseline Jovian magnetospheric background.
    QuietTide = 0,
    /// Orbital resonance tidal flexing: boosts `TidalHarness` power output and slightly warms vents.
    TidalFlex = 1,
    /// Intense Io plasma torus radiation surge: boosts `RadiolysisCollector`, spikes unshielded upkeep,
    /// and halts `JovianLaunchpad` launches unless mitigated by `RadiotrophicShielding`.
    RadiationStorm = 2,
}

impl EuropaCycle {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Cycle state from its stable code.
    pub const fn from_code(c: u8) -> Option<EuropaCycle> {
        match c {
            0 => Some(EuropaCycle::QuietTide),
            1 => Some(EuropaCycle::TidalFlex),
            2 => Some(EuropaCycle::RadiationStorm),
            _ => None,
        }
    }

    /// Stable snake_case key; locale keys are `europa_cycle.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            EuropaCycle::QuietTide => "quiet_tide",
            EuropaCycle::TidalFlex => "tidal_flex",
            EuropaCycle::RadiationStorm => "radiation_storm",
        }
    }

    /// `TidalHarness` output multiplier in permille.
    pub const fn tidal_permille(self) -> i64 {
        match self {
            EuropaCycle::QuietTide => tables::EUROPA_TIDAL_PERMILLE[0],
            EuropaCycle::TidalFlex => tables::EUROPA_TIDAL_PERMILLE[1],
            EuropaCycle::RadiationStorm => tables::EUROPA_TIDAL_PERMILLE[2],
        }
    }

    /// `RadiolysisCollector` output multiplier in permille.
    pub const fn radiolysis_permille(self) -> i64 {
        match self {
            EuropaCycle::QuietTide => tables::EUROPA_RADIOLYSIS_PERMILLE[0],
            EuropaCycle::TidalFlex => tables::EUROPA_RADIOLYSIS_PERMILLE[1],
            EuropaCycle::RadiationStorm => tables::EUROPA_RADIOLYSIS_PERMILLE[2],
        }
    }

    /// Surface `Energy` upkeep multiplier (permille) for unshielded Europa structures.
    pub const fn upkeep_permille(self, has_relay: bool, has_radiotrophic: bool) -> i64 {
        let base = match self {
            EuropaCycle::QuietTide => tables::EUROPA_UPKEEP_PERMILLE[0],
            EuropaCycle::TidalFlex => tables::EUROPA_UPKEEP_PERMILLE[1],
            EuropaCycle::RadiationStorm => tables::EUROPA_UPKEEP_PERMILLE[2],
        };
        if !matches!(self, EuropaCycle::RadiationStorm) {
            return base;
        }
        let mut cut = 0i64;
        if has_relay {
            cut += tables::EUROPA_RELAY_SHIELD_REDUCTION_PM;
        }
        if has_radiotrophic {
            cut += tables::EUROPA_RADIOTROPHIC_REDUCTION_PM;
        }
        let reduced = base - cut;
        if reduced < 1000 {
            1000
        } else {
            reduced
        }
    }
}

/// Advances Europa ocean bio-science and transitions the deterministic radiation/tidal cycle.
pub(crate) fn run(
    state: &mut GameState,
    active_cryobots: &[usize],
    active_biolabs: &[usize],
    events: &mut Vec<Event>,
) {
    let has_colonies = state
        .outer_surface(LayerId::Europa)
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
            .map(|p| (p.id, p.superpower.europa_science_permille()))
        else {
            continue;
        };
        let cryobots = i64::try_from(active_cryobots.get(pi).copied().unwrap_or(0)).unwrap_or(0);
        let biolabs = i64::try_from(active_biolabs.get(pi).copied().unwrap_or(0)).unwrap_or(0);
        let clippers = i64::try_from(
            state
                .satellites
                .values()
                .filter(|s| {
                    s.owner == id
                        && s.kind == SatelliteKind::ClipperProbe
                        && s.node == OrbitalNode::JovianFlyby
                        && s.arrival_turn <= turn
                })
                .count(),
        )
        .unwrap_or(0);
        let raw = cryobots
            .saturating_mul(tables::EUROPA_SCIENCE_PER_CRYOBOT)
            .saturating_add(biolabs.saturating_mul(tables::EUROPA_SCIENCE_PER_BIOLAB))
            .saturating_add(clippers.saturating_mul(tables::EUROPA_SCIENCE_PER_CLIPPER));
        let asi_pm = crate::asi::science_permille(state, id, Some(LayerId::Europa));
        let gain = raw.saturating_mul(sci_pm) / 1000 * asi_pm / 1000;
        if gain > 0 {
            if let Some(p) = state.players.get_mut(pi) {
                if let Some(slot) = p
                    .astrobiology
                    .pillar_progress
                    .get_mut(usize::from(AstrobiologyPillar::Europa.code()))
                {
                    *slot = slot.saturating_add(gain);
                }
                if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Europa) {
                    ps.science_total = ps.science_total.saturating_add(gain);
                }
            }
            added_total = added_total.saturating_add(gain);
        }
    }

    let active_turns;
    let hazard_turns_left;
    let hazard_cooldown;
    {
        let Some(surf) = state.outer_surface_mut(LayerId::Europa) else {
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
        if let Some(surf) = state.outer_surface_mut(LayerId::Europa) {
            surf.hazard_turns_left = next_left;
            if next_left == 0 {
                surf.hazard_level = EuropaCycle::QuietTide.code();
                surf.hazard_cooldown = tables::EUROPA_CYCLE_COOLDOWN_TURNS;
                events.push(Event::SurfaceHazardChanged {
                    layer: LayerId::Europa,
                    hazard: EuropaCycle::QuietTide.code(),
                    duration: 0,
                });
            }
        }
    } else if hazard_cooldown > 0 {
        if let Some(surf) = state.outer_surface_mut(LayerId::Europa) {
            surf.hazard_cooldown -= 1;
        }
    } else if active_turns > tables::EUROPA_CYCLE_GRACE_TURNS
        && state.rng.chance(tables::EUROPA_CYCLE_START_CHANCE_PM, 1000)
    {
        let cycle = if state.rng.chance(tables::EUROPA_STORM_CHANCE_PM, 1000) {
            EuropaCycle::RadiationStorm
        } else {
            EuropaCycle::TidalFlex
        };
        let range = match cycle {
            EuropaCycle::QuietTide => (0, 0),
            EuropaCycle::TidalFlex => tables::EUROPA_TIDAL_FLEX_RANGE,
            EuropaCycle::RadiationStorm => tables::EUROPA_RADIATION_STORM_RANGE,
        };
        let duration = u8::try_from(state.rng.range_i32(range.0, range.1)).unwrap_or(3);
        if let Some(surf) = state.outer_surface_mut(LayerId::Europa) {
            surf.hazard_level = cycle.code();
            surf.hazard_turns_left = duration;
        }
        events.push(Event::SurfaceHazardChanged {
            layer: LayerId::Europa,
            hazard: cycle.code(),
            duration,
        });
    }
}
