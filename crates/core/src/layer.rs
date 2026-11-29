//! Map layers (`AGENTS.md` §9): the world is a set of layers with ids, not one hard-coded map.
//!
//! * `Moon` is the lunar surface (`GameState::map`), `Orbit` the orbital nodes, `Mars` the second
//!   surface that appears when a player's colony ship arrives.
//! * A layer owns its map and its own state; the turn pipeline of one layer does not know the others.
//!   Mars today is a *stub*: a surface generated deterministically from the game seed with the same
//!   generator (so it looks lunar), a colony site per player, and nothing to build yet. The point is
//!   that adding it touched the generator call, the state, the view and the UI, and not the lunar
//!   rules. A Mars-specific generator and rules are future work (`docs/extending.md`).

use crate::map::LunarMap;
use crate::mapgen::{generate, MapParams};

/// A map layer. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum LayerId {
    /// The lunar surface.
    Moon = 0,
    /// Orbit and the Lagrange points.
    Orbit = 1,
    /// The Mars surface (stub).
    Mars = 2,
}

impl LayerId {
    /// All layers in code order.
    pub const ALL: [LayerId; 3] = [LayerId::Moon, LayerId::Orbit, LayerId::Mars];

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Stable snake_case key; locale keys are `layer.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            LayerId::Moon => "moon",
            LayerId::Orbit => "orbit",
            LayerId::Mars => "mars",
        }
    }

    /// Whether the layer is a hex surface (has a map of tiles).
    pub const fn is_surface(self) -> bool {
        matches!(self, LayerId::Moon | LayerId::Mars)
    }
}

/// Salt that makes the Mars map independent of the lunar one for the same game seed.
pub const MARS_SEED_SALT: u64 = 0x4D41_5253_2D32_3032;

/// Radii tried, smallest first, until every player gets a fair colony site.
pub const MARS_RADII: [u32; 4] = [14, 18, 22, 28];

/// Generates the Mars surface for a game, or `None` if no radius gave fair sites for every player.
pub fn generate_mars(seed: u64, players: u8) -> Option<LunarMap> {
    MARS_RADII.iter().find_map(|radius| {
        generate(&MapParams {
            seed: seed ^ MARS_SEED_SALT,
            radius: *radius,
            players,
        })
        .ok()
    })
}
