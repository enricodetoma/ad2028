//! Map layers (`AGENTS.md` §9): the world is a set of layers with ids, not one hard-coded map.
//!
//! * `Moon` is the lunar surface (`GameState::map`), `Orbit` the orbital nodes, `Mars` the second
//!   surface that appears when a player's colony ship arrives, and `Titan` the third surface.
//! * A layer owns its map and its own state; the turn pipeline of one layer does not know the others.
//!   Mars and Titan are generated deterministically from the game seed on independent streams
//!   (`MARS_SEED_SALT`, `TITAN_SEED_SALT`) so the lunar map and golden hash are never affected.

use crate::data::mars_mapgen as mk;
use crate::data::titan_mapgen as tk;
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
    /// The Titan surface.
    Titan = 3,
}

impl LayerId {
    /// All layers in code order.
    pub const ALL: [LayerId; 4] = [LayerId::Moon, LayerId::Orbit, LayerId::Mars, LayerId::Titan];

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
            LayerId::Titan => "titan",
        }
    }

    /// Whether the layer is a hex surface (has a map of tiles).
    pub const fn is_surface(self) -> bool {
        matches!(self, LayerId::Moon | LayerId::Mars | LayerId::Titan)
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

/// Salt that makes the Titan map independent of Moon and Mars for the same game seed.
pub const TITAN_SEED_SALT: u64 = tk::TITAN_SEED_SALT;

/// Radii tried, smallest first, until every player gets a fair Titan colony site.
pub const TITAN_RADII: [u32; 4] = tk::TITAN_RADII;

/// Generates the Titan surface for a game, or `None` if no radius gave fair sites for every player.
pub fn generate_titan(seed: u64, players: u8) -> Option<LunarMap> {
    TITAN_RADII.iter().find_map(|radius| {
        generate(&MapParams {
            seed: seed ^ tk::TITAN_SEED_SALT,
            radius: *radius,
            players,
        })
        .ok()
        .map(|mut map| {
            titanize(&mut map, seed);
            map
        })
    })
}

/// Turns a base surface into a Cassini–Huygens Titan map: dense photochemical haze on every hex,
/// liquid hydrocarbon seas and shoreline lakes, abundant water-ice bedrock on highlands, equatorial
/// tholin dunes on plains, rare impact mineral pockets, and cryovolcanic vents.
fn titanize(map: &mut LunarMap, seed: u64) {
    let mut rng = Pcg32::new(seed ^ tk::TITAN_SEED_SALT, 0x0054_4954);
    let starts: Vec<_> = map.starts().iter().map(|s| s.coord).collect();
    let coords = map.coords();

    // 1. Carve connected liquid hydrocarbon basins & channels away from landing sites,
    //    set DenseHaze, and thin native silicates to rare crater pockets.
    for (idx, coord) in coords.iter().enumerate() {
        let near_start = starts.iter().any(|s| s.distance(*coord) <= 2);
        let sea_roll = rng.chance(tk::TITAN_SEA_CHANCE_PM, 1000);
        let rare_mineral_roll = rng.chance(1, tk::TITAN_MINERALS_ONE_IN);
        let min_amount = rng.range_i32(tk::TITAN_MINERAL_AMOUNT.0, tk::TITAN_MINERAL_AMOUNT.1);
        if let Some(tile) = map.tiles_mut().get_mut(idx) {
            tile.light = Light::DenseHaze;
            if let Some(d) = tile.deposit.as_mut() {
                if d.kind == DepositKind::Helium3 {
                    tile.deposit = None;
                } else if d.kind == DepositKind::Minerals {
                    if tile.terrain == Terrain::CraterRim || rare_mineral_roll {
                        d.amount = u16::try_from(min_amount).unwrap_or(50);
                    } else {
                        tile.deposit = None;
                    }
                }
            }
            let basin = tile.terrain == Terrain::CraterFloor
                || (tile.terrain == Terrain::Plain && tile.elevation <= 0 && sea_roll);
            if !near_start && basin {
                tile.terrain = Terrain::HydrocarbonSea;
                tile.elevation = -250;
                tile.deposit = None;
            }
        }
    }

    // 2. Expand coastal channels one ring out from existing seas for natural dendritic basins.
    let sea_flags: Vec<bool> = map
        .tiles()
        .iter()
        .map(|t| t.terrain == Terrain::HydrocarbonSea)
        .collect();
    for (idx, coord) in coords.iter().enumerate() {
        let near_start = starts.iter().any(|s| s.distance(*coord) <= 2);
        let touches_sea = coord.neighbors().into_iter().any(|nb| {
            map.index_of(nb)
                .is_some_and(|ni| sea_flags.get(ni).copied().unwrap_or(false))
        });
        let expand_roll = rng.chance(tk::TITAN_SEA_CHANCE_PM, 1000);
        if let Some(tile) = map.tiles_mut().get_mut(idx) {
            if !near_start
                && touches_sea
                && tile.terrain == Terrain::Plain
                && tile.deposit.is_none()
                && expand_roll
            {
                tile.terrain = Terrain::HydrocarbonSea;
                tile.elevation = -250;
            }
        }
    }

    // 3. Populate Titan deposits: HydrocarbonLake along seas, WaterIce bedrock on Highlands,
    //    TholinDunes on Plains, and candidate CryoVents on Plain/Highland.
    let updated_seas: Vec<bool> = map
        .tiles()
        .iter()
        .map(|t| t.terrain == Terrain::HydrocarbonSea)
        .collect();
    for (idx, coord) in coords.iter().enumerate() {
        let touches_sea = coord.neighbors().into_iter().any(|nb| {
            map.index_of(nb)
                .is_some_and(|ni| updated_seas.get(ni).copied().unwrap_or(false))
        });
        let lake_roll = rng.chance(1, tk::TITAN_LAKE_ONE_IN);
        let lake_amount = rng.range_i32(tk::TITAN_LAKE_AMOUNT.0, tk::TITAN_LAKE_AMOUNT.1);
        let ice_roll = rng.chance(1, tk::TITAN_ICE_ONE_IN);
        let ice_amount = rng.range_i32(tk::TITAN_ICE_AMOUNT.0, tk::TITAN_ICE_AMOUNT.1);
        let tholin_roll = rng.chance(1, tk::TITAN_THOLIN_ONE_IN);
        let tholin_amount = rng.range_i32(tk::TITAN_THOLIN_AMOUNT.0, tk::TITAN_THOLIN_AMOUNT.1);
        let vent_roll = rng.chance(1, tk::TITAN_CRYO_VENT_ONE_IN);
        let vent_amount = rng.range_i32(tk::TITAN_CRYO_VENT_AMOUNT.0, tk::TITAN_CRYO_VENT_AMOUNT.1);
        let is_start = starts.contains(coord);

        if let Some(tile) = map.tiles_mut().get_mut(idx) {
            if is_start || tile.deposit.is_some() {
                continue;
            }
            if tile.terrain == Terrain::HydrocarbonSea {
                if lake_roll {
                    tile.deposit = Some(Deposit {
                        kind: DepositKind::HydrocarbonLake,
                        amount: u16::try_from(lake_amount).unwrap_or(120),
                    });
                }
            } else if tile.terrain == Terrain::Plain && touches_sea && lake_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::HydrocarbonLake,
                    amount: u16::try_from(lake_amount).unwrap_or(120),
                });
            } else if tile.terrain == Terrain::Highland && ice_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::WaterIce,
                    amount: u16::try_from(ice_amount).unwrap_or(110),
                });
            } else if tile.terrain == Terrain::Plain && tholin_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::TholinDunes,
                    amount: u16::try_from(tholin_amount).unwrap_or(100),
                });
            } else if tile.terrain.is_buildable() && vent_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::CryoVent,
                    amount: u16::try_from(vent_amount).unwrap_or(120),
                });
            }
        }
    }

    // 4. Guarantee fair local access around every player's Titan landing site.
    for start in starts {
        ensure_titan_deposit_near(
            map,
            start,
            tk::TITAN_START_ICE_RADIUS,
            DepositKind::WaterIce,
            &mut rng,
            tk::TITAN_ICE_AMOUNT,
        );
        ensure_titan_lake_near(
            map,
            start,
            tk::TITAN_START_LAKE_RADIUS,
            &mut rng,
            tk::TITAN_LAKE_AMOUNT,
        );
        ensure_titan_deposit_near(
            map,
            start,
            tk::TITAN_START_THOLIN_RADIUS,
            DepositKind::TholinDunes,
            &mut rng,
            tk::TITAN_THOLIN_AMOUNT,
        );
        ensure_titan_deposit_near(
            map,
            start,
            tk::TITAN_START_VENT_RADIUS,
            DepositKind::CryoVent,
            &mut rng,
            tk::TITAN_CRYO_VENT_AMOUNT,
        );
        ensure_titan_deposit_near(
            map,
            start,
            tk::TITAN_START_MINERALS_RADIUS,
            DepositKind::Minerals,
            &mut rng,
            tk::TITAN_MINERAL_AMOUNT,
        );
    }
}

fn ensure_titan_deposit_near(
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
    let target = coords
        .iter()
        .copied()
        .find(|c| {
            map.get(*c)
                .is_some_and(|t| t.terrain.is_buildable() && t.deposit.is_none())
        })
        .or_else(|| {
            coords
                .into_iter()
                .find(|c| map.get(*c).is_some_and(|t| t.deposit.is_none()))
        });
    if let Some(target) = target {
        if let Some(idx) = map.index_of(target) {
            if let Some(tile) = map.tiles_mut().get_mut(idx) {
                if !tile.terrain.is_buildable() {
                    tile.terrain = Terrain::Plain;
                    tile.elevation = 0;
                }
                tile.deposit = Some(Deposit { kind, amount });
            }
        }
    }
}

fn ensure_titan_lake_near(
    map: &mut LunarMap,
    center: crate::hex::HexCoord,
    radius: u32,
    rng: &mut Pcg32,
    range: (i32, i32),
) {
    let amount = u16::try_from(rng.range_i32(range.0, range.1)).unwrap_or(120);
    let coords: Vec<_> = center
        .spiral(radius)
        .into_iter()
        .filter(|c| *c != center && map.contains(*c))
        .collect();
    let already = coords.iter().any(|c| {
        map.get(*c).is_some_and(|t| {
            t.deposit
                .is_some_and(|d| d.kind == DepositKind::HydrocarbonLake)
                && t.terrain != Terrain::Peak
        })
    });
    if already {
        return;
    }
    let candidate = coords
        .iter()
        .copied()
        .find(|c| {
            map.get(*c)
                .is_some_and(|t| t.terrain == Terrain::HydrocarbonSea && t.deposit.is_none())
        })
        .or_else(|| {
            coords.into_iter().find(|c| {
                map.get(*c)
                    .is_some_and(|t| t.terrain.is_buildable() && t.deposit.is_none())
            })
        });
    if let Some(target) = candidate {
        if let Some(idx) = map.index_of(target) {
            if let Some(tile) = map.tiles_mut().get_mut(idx) {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::HydrocarbonLake,
                    amount,
                });
            }
        }
    }
}
