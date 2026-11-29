//! Map layers (`AGENTS.md` §9): the world is a set of layers with ids, not one hard-coded map.
//!
//! * `Moon` is the lunar surface (`GameState::map`), `Orbit` the orbital nodes, `Mars` the second
//!   surface that appears when a player's colony ship arrives.
//! * A layer owns its map and its own state; the turn pipeline of one layer does not know the others.
//!   Mars is generated deterministically from the game seed: the lunar generator lays out terrain and
//!   fair colony sites, then [`martianize`] gives it Martian conditions (no polar light extremes,
//!   subsurface ice scattered over the plains, no Helium-3). Dust storms and Mars-only resources are
//!   future work (`docs/extending.md`).

use crate::map::{Deposit, DepositKind, Light, LunarMap, Terrain};
use crate::mapgen::{generate, MapParams};
use crate::rng::Pcg32;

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
        .map(|mut map| {
            martianize(&mut map, seed);
            map
        })
    })
}

/// One plain or highland hex in this many gets a subsurface ice deposit.
const MARS_ICE_ONE_IN: u32 = 6;
/// Amount range of a subsurface ice deposit.
const MARS_ICE_AMOUNT: (i32, i32) = (60, 140);

/// Turns a lunar-style surface into a Martian one. Deterministic in `seed` and the map itself.
///
/// * Every hex gets the same variable daylight: there are no peaks of eternal light and no
///   permanently shadowed craters, so solar arrays work everywhere that can be built on and none
///   gets the lunar doubling.
/// * Helium-3 does not exist on Mars: those deposits become minerals.
/// * Subsurface water ice lies under plains and highlands (ice miners need no crater).
fn martianize(map: &mut LunarMap, seed: u64) {
    let mut rng = Pcg32::new(seed ^ MARS_SEED_SALT, 0x0049_4345);
    for tile in map.tiles_mut() {
        tile.light = Light::Variable;
        if let Some(d) = tile.deposit.as_mut() {
            if d.kind == DepositKind::Helium3 {
                d.kind = DepositKind::Minerals;
            }
        }
        let flat = matches!(tile.terrain, Terrain::Plain | Terrain::Highland);
        // Draw for every hex so the stream does not depend on which hexes qualify.
        let roll = rng.chance(1, MARS_ICE_ONE_IN);
        let amount = rng.range_i32(MARS_ICE_AMOUNT.0, MARS_ICE_AMOUNT.1);
        if flat && roll && tile.deposit.is_none() {
            tile.deposit = Some(Deposit {
                kind: DepositKind::WaterIce,
                amount: u16::try_from(amount).unwrap_or(60),
            });
        }
    }
}
