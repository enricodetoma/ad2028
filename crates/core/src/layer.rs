//! Map layers (`AGENTS.md` §9): the world is a set of layers with ids, not one hard-coded map.
//!
//! * `Moon` is the lunar surface (`GameState::map`), `Orbit` the orbital nodes, `Mars` the second
//!   surface that appears when a player's colony ship arrives.
//! * A layer owns its map and its own state; the turn pipeline of one layer does not know the others.
//!   Mars is generated deterministically from the game seed on an independent stream
//!   (`MARS_SEED_SALT`) so the lunar map and golden hash are never affected.

use crate::data::mars_mapgen as mk;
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
    /// The Mars surface.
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
pub const MARS_SEED_SALT: u64 = mk::MARS_SEED_SALT;

/// Radii tried, smallest first, until every player gets a fair colony site.
pub const MARS_RADII: [u32; 4] = mk::MARS_RADII;

/// Generates the Mars surface for a game, or `None` if no radius gave fair sites for every player.
pub fn generate_mars(seed: u64, players: u8) -> Option<LunarMap> {
    MARS_RADII.iter().find_map(|radius| {
        generate(&MapParams {
            seed: seed ^ mk::MARS_SEED_SALT,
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

/// Turns a base surface into a Martian one: variable sunlight, subsurface ice, minerals,
/// geothermal vents, zero Helium-3, and fair local deposits around every player's landing site.
fn martianize(map: &mut LunarMap, seed: u64) {
    let mut rng = Pcg32::new(seed ^ mk::MARS_SEED_SALT, 0x0049_4345);
    for tile in map.tiles_mut() {
        tile.light = Light::Variable;
        if let Some(d) = tile.deposit.as_mut() {
            if d.kind == DepositKind::Helium3 {
                d.kind = DepositKind::Minerals;
            }
        }
        let flat = matches!(tile.terrain, Terrain::Plain | Terrain::Highland);
        // Draw for every hex so the stream does not depend on which hexes qualify.
        let ice_roll = rng.chance(1, mk::MARS_ICE_ONE_IN);
        let ice_amount = rng.range_i32(mk::MARS_ICE_AMOUNT.0, mk::MARS_ICE_AMOUNT.1);
        let geo_roll = rng.chance(1, mk::MARS_GEO_ONE_IN);
        let geo_amount = rng.range_i32(mk::MARS_GEO_AMOUNT.0, mk::MARS_GEO_AMOUNT.1);
        if flat && tile.deposit.is_none() {
            if ice_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::WaterIce,
                    amount: u16::try_from(ice_amount).unwrap_or(60),
                });
            } else if geo_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::Geothermal,
                    amount: u16::try_from(geo_amount).unwrap_or(80),
                });
            }
        }
    }

    // Guarantee each player's Mars landing site has local ice, minerals, and a geothermal vent
    // within fair range without disturbing the landing hex itself.
    let starts: Vec<_> = map.starts().iter().map(|s| s.coord).collect();
    for start in starts {
        ensure_deposit_near(
            map,
            start,
            mk::MARS_START_ICE_RADIUS,
            DepositKind::WaterIce,
            &mut rng,
            mk::MARS_ICE_AMOUNT,
        );
        ensure_deposit_near(
            map,
            start,
            mk::MARS_START_MINERALS_RADIUS,
            DepositKind::Minerals,
            &mut rng,
            mk::MARS_MINERAL_AMOUNT,
        );
        ensure_deposit_near(
            map,
            start,
            mk::MARS_START_GEO_RADIUS,
            DepositKind::Geothermal,
            &mut rng,
            mk::MARS_GEO_AMOUNT,
        );
    }
}

fn ensure_deposit_near(
    map: &mut LunarMap,
    center: crate::hex::HexCoord,
    radius: u32,
    kind: DepositKind,
    rng: &mut Pcg32,
    range: (i32, i32),
) {
    let amount = u16::try_from(rng.range_i32(range.0, range.1)).unwrap_or(60);
    let coords: Vec<_> = center
        .spiral(radius)
        .into_iter()
        .filter(|c| *c != center && map.contains(*c))
        .collect();
    let already = coords.iter().any(|c| {
        map.get(*c)
            .is_some_and(|t| t.deposit.is_some_and(|d| d.kind == kind) && t.terrain.is_buildable())
    });
    if already {
        return;
    }
    if let Some(target) = coords.into_iter().find(|c| {
        map.get(*c)
            .is_some_and(|t| t.terrain.is_buildable() && t.deposit.is_none())
    }) {
        if let Some(idx) = map.index_of(target) {
            if let Some(tile) = map.tiles_mut().get_mut(idx) {
                tile.deposit = Some(Deposit { kind, amount });
            }
        }
    }
}
