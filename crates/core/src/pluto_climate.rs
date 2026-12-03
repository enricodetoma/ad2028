//! Deterministic Pluto surface climate and freeze-out cycles.

use crate::data::odyssey as data;
use crate::layer::LayerId;
use crate::state::GameState;
use crate::turn::Event;

/// Active climate state on Pluto. Codes are stable in replay and wire messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PlutoCycle {
    /// Baseline temperature.
    QuiescentFreeze = 0,
    /// Volatile ice motion boosts extraction.
    GlacierConvection = 1,
    /// Atmospheric collapse increases heating needs.
    AtmoFreezeOut = 2,
}

impl PlutoCycle {
    pub(crate) const fn code(self) -> u8 {
        self as u8
    }

    /// Maps a wire code to the climate state.
    pub const fn from_code(code: u8) -> Self {
        match code {
            1 => Self::GlacierConvection,
            2 => Self::AtmoFreezeOut,
            _ => Self::QuiescentFreeze,
        }
    }

    /// Stable climate localization key suffix.
    pub const fn key(self) -> &'static str {
        match self {
            Self::QuiescentFreeze => "quiescent_freeze",
            Self::GlacierConvection => "glacier_convection",
            Self::AtmoFreezeOut => "atmo_freeze_out",
        }
    }
}

pub(crate) fn pluto_cycle(state: &GameState) -> PlutoCycle {
    state
        .outer_surface(LayerId::Pluto)
        .map_or(PlutoCycle::QuiescentFreeze, |surface| {
            PlutoCycle::from_code(surface.hazard_level)
        })
}

pub(crate) fn advance_pluto_cycle(state: &mut GameState, events: &mut Vec<Event>) {
    let Some(s) = state
        .outer_surface_mut(LayerId::Pluto)
        .filter(|s| !s.colonies.is_empty())
    else {
        return;
    };
    s.active_turns = s.active_turns.saturating_add(1);
    if s.hazard_turns_left > 0 {
        s.hazard_turns_left -= 1;
        if s.hazard_turns_left == 0 {
            s.hazard_cooldown = data::PLUTO_CYCLE_INTERVAL;
            s.hazard_level = PlutoCycle::QuiescentFreeze.code();
            events.push(Event::SurfaceHazardChanged {
                layer: LayerId::Pluto,
                hazard: s.hazard_level,
                duration: 0,
            });
        }
    } else if s.hazard_cooldown > 0 {
        s.hazard_cooldown -= 1;
    } else if s.active_turns >= data::PLUTO_CYCLE_GRACE {
        let freeze = state.rng.chance(1, 2);
        if let Some(s) = state.outer_surface_mut(LayerId::Pluto) {
            let hazard = if freeze {
                PlutoCycle::AtmoFreezeOut
            } else {
                PlutoCycle::GlacierConvection
            };
            s.hazard_level = hazard.code();
            s.hazard_turns_left = data::PLUTO_CYCLE_DURATION;
            events.push(Event::SurfaceHazardChanged {
                layer: LayerId::Pluto,
                hazard: hazard.code(),
                duration: s.hazard_turns_left,
            });
        }
    }
}
