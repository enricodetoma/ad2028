//! Map layers (`AGENTS.md` §9): the world is a set of layers with ids, not one hard-coded map.
//!
//! * `Moon` is the lunar surface (`GameState::map`), `Orbit` the orbital nodes, `Mars` the second
//!   surface that appears when a player's colony ship arrives, and `Titan` the third surface.
//! * A layer owns its map and its own state; the turn pipeline of one layer does not know the others.
//!   Mars and Titan are generated deterministically from the game seed on independent streams
//!   (`MARS_SEED_SALT`, `TITAN_SEED_SALT`) so the lunar map and golden hash are never affected.

use crate::data::ceres_mapgen as ck;
use crate::data::europa_mapgen as ek;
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
    /// The Ceres dwarf-planet surface (Main Belt).
    Ceres = 4,
    /// The Europa surface (Jovian system).
    Europa = 5,
    /// The Pluto surface (Kuiper Belt).
    Pluto = 6,
}

impl LayerId {
    /// All layers in code order.
    pub const ALL: [LayerId; 7] = [
        LayerId::Moon,
        LayerId::Orbit,
        LayerId::Mars,
        LayerId::Titan,
        LayerId::Ceres,
        LayerId::Europa,
        LayerId::Pluto,
    ];

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Layer from its stable numeric code.
    pub const fn from_code(c: u8) -> Option<LayerId> {
        match c {
            0 => Some(LayerId::Moon),
            1 => Some(LayerId::Orbit),
            2 => Some(LayerId::Mars),
            3 => Some(LayerId::Titan),
            4 => Some(LayerId::Ceres),
            5 => Some(LayerId::Europa),
            6 => Some(LayerId::Pluto),
            _ => None,
        }
    }

    /// Stable snake_case key; locale keys are `layer.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            LayerId::Moon => "moon",
            LayerId::Orbit => "orbit",
            LayerId::Mars => "mars",
            LayerId::Titan => "titan",
            LayerId::Ceres => "ceres",
            LayerId::Europa => "europa",
            LayerId::Pluto => "pluto",
        }
    }

    /// Whether the layer is a hex surface (has a map of tiles).
    pub const fn is_surface(self) -> bool {
        matches!(
            self,
            LayerId::Moon
                | LayerId::Mars
                | LayerId::Titan
                | LayerId::Ceres
                | LayerId::Europa
                | LayerId::Pluto
        )
    }

    /// Whether the layer is one of the unified outer-system surfaces (`Ceres`, `Europa`, `Pluto`).
    pub const fn is_outer_surface(self) -> bool {
        matches!(self, LayerId::Ceres | LayerId::Europa | LayerId::Pluto)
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
        ensure_titan_deposits_near(
            map,
            start,
            tk::TITAN_START_ICE_RADIUS,
            DepositKind::WaterIce,
            &mut rng,
            tk::TITAN_ICE_AMOUNT,
            tk::TITAN_START_ICE_DEPOSITS,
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
    ensure_titan_deposits_near(map, center, radius, kind, rng, range, 1);
}

/// Makes sure at least `want` buildable `kind` deposits lie within `radius` of `center` (the centre
/// excluded), turning the nearest free tiles into them when needed. Draws one amount from `rng`
/// whatever the outcome, so callers keep a stable PRNG stream.
fn ensure_titan_deposits_near(
    map: &mut LunarMap,
    center: crate::hex::HexCoord,
    radius: u32,
    kind: DepositKind,
    rng: &mut Pcg32,
    range: (i32, i32),
    want: usize,
) {
    let amount = u16::try_from(rng.range_i32(range.0, range.1)).unwrap_or(60);
    let coords: Vec<_> = center
        .spiral(radius)
        .into_iter()
        .filter(|c| *c != center && map.contains(*c))
        .collect();
    let mut have = coords
        .iter()
        .filter(|c| {
            map.get(**c).is_some_and(|t| {
                t.deposit.is_some_and(|d| d.kind == kind) && t.terrain.is_buildable()
            })
        })
        .count();
    while have < want {
        let target = coords
            .iter()
            .copied()
            .find(|c| {
                map.get(*c)
                    .is_some_and(|t| t.terrain.is_buildable() && t.deposit.is_none())
            })
            .or_else(|| {
                coords
                    .iter()
                    .copied()
                    .find(|c| map.get(*c).is_some_and(|t| t.deposit.is_none()))
            });
        let Some(target) = target else {
            return;
        };
        let Some(tile) = map
            .index_of(target)
            .and_then(|idx| map.tiles_mut().get_mut(idx))
        else {
            return;
        };
        if !tile.terrain.is_buildable() {
            tile.terrain = Terrain::Plain;
            tile.elevation = 0;
        }
        tile.deposit = Some(Deposit { kind, amount });
        have += 1;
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

/// Salt that makes the Ceres map independent of Moon, Mars, and Titan for the same game seed.
pub const CERES_SEED_SALT: u64 = ck::CERES_SEED_SALT;

/// Radii tried, smallest first, until every player gets a fair Ceres colony site.
pub const CERES_RADII: [u32; 4] = ck::CERES_RADII;

/// Generates the Ceres surface for a game, or `None` if no radius gave fair sites for every player.
pub fn generate_ceres(seed: u64, players: u8) -> Option<LunarMap> {
    CERES_RADII.iter().find_map(|radius| {
        generate(&MapParams {
            seed: seed ^ ck::CERES_SEED_SALT,
            radius: *radius,
            players,
        })
        .ok()
        .map(|mut map| {
            ceresize(&mut map, seed);
            map
        })
    })
}

/// Turns a base surface into a NASA Dawn Ceres map: dim 2.77 AU Main Belt sunlight,
/// abundant belt silicates, Occator carbonate brine faculae, Ernutet organic clays, and water ice.
fn ceresize(map: &mut LunarMap, seed: u64) {
    let mut rng = Pcg32::new(seed ^ ck::CERES_SEED_SALT, 0x0043_4552);
    for tile in map.tiles_mut() {
        tile.light = Light::DimSolar;
        if let Some(d) = tile.deposit.as_mut() {
            if d.kind == DepositKind::Helium3 {
                d.kind = DepositKind::Minerals;
            }
        }
        let brine_roll = rng.chance(1, ck::CERES_BRINE_ONE_IN);
        let brine_amount = rng.range_i32(ck::CERES_BRINE_AMOUNT.0, ck::CERES_BRINE_AMOUNT.1);
        let clay_roll = rng.chance(1, ck::CERES_CLAY_ONE_IN);
        let clay_amount = rng.range_i32(ck::CERES_CLAY_AMOUNT.0, ck::CERES_CLAY_AMOUNT.1);
        let ice_roll = rng.chance(1, ck::CERES_ICE_ONE_IN);
        let ice_amount = rng.range_i32(ck::CERES_ICE_AMOUNT.0, ck::CERES_ICE_AMOUNT.1);
        if tile.deposit.is_none() {
            if matches!(tile.terrain, Terrain::Plain | Terrain::CraterFloor) && brine_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::BrineFacula,
                    amount: u16::try_from(brine_amount).unwrap_or(90),
                });
            } else if tile.terrain.is_buildable() && clay_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::OrganicClay,
                    amount: u16::try_from(clay_amount).unwrap_or(85),
                });
            } else if tile.terrain.is_buildable() && ice_roll {
                tile.deposit = Some(Deposit {
                    kind: DepositKind::WaterIce,
                    amount: u16::try_from(ice_amount).unwrap_or(80),
                });
            }
        }
    }

    let starts: Vec<_> = map.starts().iter().map(|s| s.coord).collect();
    for start in starts {
        ensure_titan_deposit_near(
            map,
            start,
            ck::CERES_START_ICE_RADIUS,
            DepositKind::WaterIce,
            &mut rng,
            ck::CERES_ICE_AMOUNT,
        );
        ensure_titan_deposit_near(
            map,
            start,
            ck::CERES_START_MINERALS_RADIUS,
            DepositKind::Minerals,
            &mut rng,
            (60, 120),
        );
        ensure_titan_deposit_near(
            map,
            start,
            ck::CERES_START_BRINE_RADIUS,
            DepositKind::BrineFacula,
            &mut rng,
            ck::CERES_BRINE_AMOUNT,
        );
        ensure_titan_deposit_near(
            map,
            start,
            ck::CERES_START_CLAY_RADIUS,
            DepositKind::OrganicClay,
            &mut rng,
            ck::CERES_CLAY_AMOUNT,
        );
    }
}

/// Generates Pluto's compact, independently seeded nitrogen-ice surface.
pub fn generate_pluto(seed: u64, players: u8) -> Option<LunarMap> {
    use crate::data::pluto_mapgen as data;
    data::PLUTO_RADII.iter().find_map(|radius| {
        let map_seed = seed ^ data::PLUTO_SEED_SALT;
        let mut map = generate(&MapParams {
            seed: map_seed,
            radius: *radius,
            players,
        })
        .ok()?;
        let mut rng = Pcg32::new(map_seed, 0x504C_5554);
        let starts: Vec<_> = map.starts().iter().map(|s| s.coord).collect();
        for (coord, tile) in map.coords().into_iter().zip(map.tiles_mut()) {
            tile.light = Light::DeepFreeze;
            let central_basin = coord.distance(crate::hex::HexCoord::new(0, 0)) <= radius / 2;
            if central_basin
                && starts
                    .iter()
                    .all(|s| s.distance(coord) > data::GLACIER_START_BUFFER)
                && matches!(tile.terrain, Terrain::Plain | Terrain::CraterFloor)
            {
                tile.terrain = Terrain::NitrogenGlacier;
                tile.deposit = Some(Deposit {
                    kind: DepositKind::NitrogenIce,
                    amount: 140,
                });
            } else if tile.deposit.is_some_and(|d| d.kind == DepositKind::Helium3) {
                tile.deposit = None;
            } else if tile.terrain.is_buildable() && tile.deposit.is_none() && rng.chance(1, 6) {
                let kind = if coord.q < 0 {
                    DepositKind::DeepTholin
                } else {
                    DepositKind::CryoCaldera
                };
                let (lo, hi) = data::DEPOSIT_AMOUNT;
                let amount = u16::try_from(rng.range_i32(lo, hi)).unwrap_or(100);
                tile.deposit = Some(Deposit { kind, amount });
            }
        }
        let deposits = [
            DepositKind::WaterIce,
            DepositKind::NitrogenIce,
            DepositKind::CryoCaldera,
            DepositKind::DeepTholin,
        ];
        for start in starts {
            for kind in deposits {
                ensure_titan_deposit_near(
                    &mut map,
                    start,
                    crate::data::rules::BUILD_MAX_RANGE,
                    kind,
                    &mut rng,
                    data::DEPOSIT_AMOUNT,
                );
            }
            if !deposits.into_iter().all(|kind| {
                start
                    .spiral(crate::data::rules::BUILD_MAX_RANGE)
                    .into_iter()
                    .any(|coord| {
                        coord != start
                            && map.get(coord).is_some_and(|tile| {
                                tile.terrain.is_buildable()
                                    && tile.deposit.is_some_and(|d| d.kind == kind)
                            })
                    })
            }) {
                return None;
            }
        }
        Some(map)
    })
}

/// Salt that makes the Europa map independent of Moon, Mars, Titan, and Ceres for the same seed.
pub const EUROPA_SEED_SALT: u64 = ek::EUROPA_SEED_SALT;

/// Radii tried, smallest first, until every player gets a fair Europa colony site.
pub const EUROPA_RADII: [u32; 4] = ek::EUROPA_RADII;

/// Generates the Europa surface for a game, or `None` if no radius gave fair sites for every player.
pub fn generate_europa(seed: u64, players: u8) -> Option<LunarMap> {
    EUROPA_RADII.iter().find_map(|radius| {
        generate(&MapParams {
            seed: seed ^ ek::EUROPA_SEED_SALT,
            radius: *radius,
            players,
        })
        .ok()
        .map(|mut map| {
            europize(&mut map, seed);
            map
        })
    })
}

/// Turns a base surface into a Galileo / Europa Clipper ocean-world map:
/// `JovianDim` illumination, `ChaosIce` rafts, `LineaeCrack` ridges, `PlumeVent` fractures, and scarce minerals.
fn europize(map: &mut LunarMap, seed: u64) {
    let mut rng = Pcg32::new(seed ^ ek::EUROPA_SEED_SALT, 0x0045_5552);
    let coords = map.coords();
    let starts: Vec<_> = map.starts().iter().map(|s| s.coord).collect();

    for (idx, coord) in coords.iter().enumerate() {
        let near_start = starts.iter().any(|s| s.distance(*coord) <= 2);
        let chaos_roll = rng.chance(ek::EUROPA_CHAOS_CHANCE_PM, 1000);
        let rare_min_roll = rng.chance(1, ek::EUROPA_MINERALS_ONE_IN);
        let min_amount = rng.range_i32(ek::EUROPA_MINERAL_AMOUNT.0, ek::EUROPA_MINERAL_AMOUNT.1);
        if let Some(tile) = map.tiles_mut().get_mut(idx) {
            tile.light = Light::JovianDim;
            if let Some(d) = tile.deposit.as_mut() {
                if d.kind == DepositKind::Helium3 {
                    tile.deposit = None;
                } else if d.kind == DepositKind::Minerals {
                    if tile.terrain.is_buildable() && rare_min_roll {
                        d.amount = u16::try_from(min_amount).unwrap_or(65);
                    } else {
                        tile.deposit = None;
                    }
                }
            }
            if !near_start
                && matches!(tile.terrain, Terrain::CraterFloor | Terrain::Plain)
                && chaos_roll
            {
                tile.terrain = Terrain::ChaosIce;
                tile.elevation = -180;
                tile.deposit = None;
            }
        }
    }

    let chaos_flags: Vec<bool> = map
        .tiles()
        .iter()
        .map(|t| t.terrain == Terrain::ChaosIce)
        .collect();
    for (idx, coord) in coords.iter().enumerate() {
        let touches_chaos = coord.neighbors().into_iter().any(|nb| {
            map.index_of(nb)
                .is_some_and(|ni| chaos_flags.get(ni).copied().unwrap_or(false))
        });
        let plume_roll = rng.chance(1, ek::EUROPA_PLUME_ONE_IN);
        let lineae_roll = rng.chance(1, ek::EUROPA_LINEAE_ONE_IN);
        let ice_roll = rng.chance(1, ek::EUROPA_ICE_ONE_IN);
        let plume_amount = rng.range_i32(ek::EUROPA_PLUME_AMOUNT.0, ek::EUROPA_PLUME_AMOUNT.1);
        let lineae_amount = rng.range_i32(ek::EUROPA_LINEAE_AMOUNT.0, ek::EUROPA_LINEAE_AMOUNT.1);
        let ice_amount = rng.range_i32(ek::EUROPA_ICE_AMOUNT.0, ek::EUROPA_ICE_AMOUNT.1);
        if let Some(tile) = map.tiles_mut().get_mut(idx) {
            if tile.deposit.is_none() {
                if (tile.terrain == Terrain::ChaosIce
                    || (touches_chaos && tile.terrain.is_buildable()))
                    && plume_roll
                {
                    tile.deposit = Some(Deposit {
                        kind: DepositKind::PlumeVent,
                        amount: u16::try_from(plume_amount).unwrap_or(95),
                    });
                } else if tile.terrain.is_buildable() && lineae_roll {
                    tile.deposit = Some(Deposit {
                        kind: DepositKind::LineaeCrack,
                        amount: u16::try_from(lineae_amount).unwrap_or(105),
                    });
                } else if tile.terrain.is_buildable() && ice_roll {
                    tile.deposit = Some(Deposit {
                        kind: DepositKind::WaterIce,
                        amount: u16::try_from(ice_amount).unwrap_or(90),
                    });
                }
            }
        }
    }

    for start in starts {
        ensure_titan_deposit_near(
            map,
            start,
            ek::EUROPA_START_LINEAE_RADIUS,
            DepositKind::LineaeCrack,
            &mut rng,
            ek::EUROPA_LINEAE_AMOUNT,
        );
        ensure_titan_deposit_near(
            map,
            start,
            ek::EUROPA_START_ICE_RADIUS,
            DepositKind::WaterIce,
            &mut rng,
            ek::EUROPA_ICE_AMOUNT,
        );
        ensure_plume_vent_near(map, start, ek::EUROPA_START_PLUME_RADIUS, &mut rng);
        ensure_titan_deposit_near(
            map,
            start,
            ek::EUROPA_START_MINERALS_RADIUS,
            DepositKind::Minerals,
            &mut rng,
            ek::EUROPA_MINERAL_AMOUNT,
        );
    }
}

fn ensure_plume_vent_near(
    map: &mut LunarMap,
    center: crate::hex::HexCoord,
    radius: u32,
    rng: &mut Pcg32,
) {
    let amount = u16::try_from(rng.range_i32(ek::EUROPA_PLUME_AMOUNT.0, ek::EUROPA_PLUME_AMOUNT.1))
        .unwrap_or(95);
    let coords: Vec<_> = center
        .spiral(radius)
        .into_iter()
        .filter(|c| *c != center && map.contains(*c))
        .collect();
    let already = coords.iter().any(|c| {
        map.get(*c).is_some_and(|t| {
            t.deposit.is_some_and(|d| d.kind == DepositKind::PlumeVent)
                && !matches!(t.terrain, Terrain::Peak | Terrain::HydrocarbonSea)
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
                .is_some_and(|t| t.terrain == Terrain::ChaosIce && t.deposit.is_none())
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
                    kind: DepositKind::PlumeVent,
                    amount,
                });
            }
        }
    }
}
