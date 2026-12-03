//! Seeded generator for the lunar surface.
//!
//! Pipeline: craters and highlands shape an integer elevation field, tiles are classified
//! (terrain, light), deposits are scattered, then one start site per player is chosen. Every
//! phase draws from its own forked PRNG stream, so tuning one phase does not reshuffle another.
//! If an attempt cannot give every player a fair start, the next attempt (independent
//! sub-stream) is tried; the attempt index is stored in the map.

use crate::data::mapgen as k;
use crate::hex::{hex_count, HexCoord};
use crate::ids::PlayerId;
use crate::map::{Crater, Deposit, DepositKind, Light, LunarMap, StartSite, Terrain, Tile};
use crate::rng::Pcg32;

/// Inputs of the generator. Same params ⇒ identical map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapParams {
    /// Master seed.
    pub seed: u64,
    /// Map radius in hexes (`MIN_RADIUS..=MAX_RADIUS`).
    pub radius: u32,
    /// Number of players (`MIN_PLAYERS..=MAX_PLAYERS`).
    pub players: u8,
}

impl MapParams {
    /// Default-size map for the given seed and player count.
    pub const fn standard(seed: u64, players: u8) -> MapParams {
        MapParams {
            seed,
            radius: k::DEFAULT_RADIUS,
            players,
        }
    }
}

/// Why generation failed. These are codes, not text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapGenError {
    /// `radius` outside the supported range.
    InvalidRadius,
    /// `players` outside the supported range.
    InvalidPlayerCount,
    /// No attempt produced a fair start for every player.
    NoValidStarts,
}

/// Generates a lunar map.
pub fn generate(params: &MapParams) -> Result<LunarMap, MapGenError> {
    if !(k::MIN_RADIUS..=k::MAX_RADIUS).contains(&params.radius) {
        return Err(MapGenError::InvalidRadius);
    }
    if !(k::MIN_PLAYERS..=k::MAX_PLAYERS).contains(&params.players) {
        return Err(MapGenError::InvalidPlayerCount);
    }
    let mut master = Pcg32::new(params.seed, k::STREAM_MAPGEN);
    for attempt in 0..k::MAX_ATTEMPTS {
        let mut rng = master.fork(u64::from(attempt));
        if let Some(mut map) = try_generate(params, &mut rng) {
            map.set_attempt(attempt);
            return Ok(map);
        }
    }
    Err(MapGenError::NoValidStarts)
}

const ROLE_NONE: u8 = 0;
const ROLE_RIM: u8 = 1;
const ROLE_FLOOR: u8 = 2;

fn try_generate(params: &MapParams, rng: &mut Pcg32) -> Option<LunarMap> {
    let mut map = LunarMap::flat(params.radius);
    let coords = map.coords();
    let n = coords.len();

    let mut relief_rng = rng.fork(1);
    let mut deposit_rng = rng.fork(2);

    // 1. Relief
    let mut elevation = vec![0i32; n];
    let mut role = vec![ROLE_NONE; n];
    let craters = shape_relief(&map, &coords, &mut relief_rng, &mut elevation, &mut role);

    // 2. Classification
    classify(&mut map, &coords, &elevation, &role);
    ensure_eternal_light(&mut map, &elevation, params.players);

    // 3. Deposits
    scatter_deposits(&mut map, &coords, &mut deposit_rng);

    // 4. Start sites
    let starts = choose_starts(&map, params)?;
    map.set_craters(craters);
    map.set_starts(starts);
    Some(map)
}

/// Picks a hex biased towards the pole by taking the closest of `draws` uniform samples.
fn pole_biased(rng: &mut Pcg32, coords: &[HexCoord], draws: u32) -> Option<HexCoord> {
    let mut best: Option<HexCoord> = None;
    for _ in 0..draws {
        let c = *coords.get(rng.pick_index(coords.len())?)?;
        best = match best {
            Some(b) if b.distance(HexCoord::ORIGIN) <= c.distance(HexCoord::ORIGIN) => Some(b),
            _ => Some(c),
        };
    }
    best
}

fn shape_relief(
    map: &LunarMap,
    coords: &[HexCoord],
    rng: &mut Pcg32,
    elevation: &mut [i32],
    role: &mut [u8],
) -> Vec<Crater> {
    let area = hex_count(map.radius());
    let crater_count = (area / k::CRATER_DENSITY_DIV).max(k::MIN_CRATERS);
    let highland_count = area / k::HIGHLAND_DENSITY_DIV;
    let mut craters = Vec::new();

    for _ in 0..crater_count {
        let Some(center) = pole_biased(rng, coords, 2) else {
            break;
        };
        let cr = rng.range_i32(k::CRATER_MIN_RADIUS, k::crater_max_radius(map.radius()));
        let depth = rng.range_i32(k::CRATER_DEPTH_MIN, k::CRATER_DEPTH_MAX);
        let rim = rng.range_i32(k::CRATER_RIM_MIN, k::CRATER_RIM_MAX);
        for h in center.spiral(cr as u32 + 1) {
            let Some(i) = map.index_of(h) else { continue };
            let d = center.distance(h) as i32;
            let delta = if d < cr {
                -depth + depth * d * d / (cr * cr)
            } else if d == cr {
                rim
            } else {
                rim / 2
            };
            if let Some(e) = elevation.get_mut(i) {
                *e += delta;
            }
            let new_role = if d < cr {
                ROLE_FLOOR
            } else if d == cr {
                ROLE_RIM
            } else {
                ROLE_NONE
            };
            if let Some(r) = role.get_mut(i) {
                *r = (*r).max(new_role);
            }
        }
        craters.push(Crater {
            center,
            radius: cr as u8,
            depth: depth as u16,
        });
    }

    for _ in 0..highland_count {
        let Some(center) = pole_biased(rng, coords, 3) else {
            break;
        };
        let hr = rng.range_i32(k::HIGHLAND_MIN_RADIUS, k::HIGHLAND_MAX_RADIUS);
        let height = rng.range_i32(k::HIGHLAND_HEIGHT_MIN, k::HIGHLAND_HEIGHT_MAX);
        for h in center.spiral(hr as u32) {
            let Some(i) = map.index_of(h) else { continue };
            let d = center.distance(h) as i32;
            if let Some(e) = elevation.get_mut(i) {
                *e += height * (hr + 1 - d) / (hr + 1);
            }
        }
    }

    for e in elevation.iter_mut() {
        *e += rng.range_i32(-k::NOISE_AMPLITUDE, k::NOISE_AMPLITUDE);
    }
    craters
}

fn classify(map: &mut LunarMap, coords: &[HexCoord], elevation: &[i32], role: &[u8]) {
    // Local maxima are evaluated on the raw elevation field. Ties go to the smaller coordinate.
    let mut peaks = vec![false; coords.len()];
    for (i, c) in coords.iter().enumerate() {
        let (Some(&e), Some(&r)) = (elevation.get(i), role.get(i)) else {
            continue;
        };
        if r == ROLE_FLOOR || e < k::PEAK_MIN_ELEV {
            continue;
        }
        let is_max =
            c.neighbors().iter().all(
                |nb| match map.index_of(*nb).and_then(|j| elevation.get(j)) {
                    Some(&en) => en < e || (en == e && nb > c),
                    None => true,
                },
            );
        if let Some(p) = peaks.get_mut(i) {
            *p = is_max;
        }
    }

    for (i, tile) in map.tiles_mut().iter_mut().enumerate() {
        let (Some(&e), Some(&r), Some(&peak)) = (elevation.get(i), role.get(i), peaks.get(i))
        else {
            continue;
        };
        let terrain = if r == ROLE_FLOOR {
            Terrain::CraterFloor
        } else if peak {
            Terrain::Peak
        } else if r == ROLE_RIM {
            Terrain::CraterRim
        } else if e >= k::HIGHLAND_MIN_ELEV {
            Terrain::Highland
        } else {
            Terrain::Plain
        };
        let light = match terrain {
            Terrain::CraterFloor => Light::PermanentShadow,
            Terrain::Peak => Light::EternalLight,
            _ if e >= k::LIGHT_MIN_ELEV => Light::EternalLight,
            _ => Light::Variable,
        };
        *tile = Tile {
            terrain,
            light,
            elevation: e.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            deposit: None,
        };
    }
}

/// Promotes the highest non-floor hexes until enough eternal-light hexes exist.
fn ensure_eternal_light(map: &mut LunarMap, elevation: &[i32], players: u8) {
    let need = k::ETERNAL_LIGHT_BASE + k::ETERNAL_LIGHT_PER_PLAYER * usize::from(players);
    let have = map
        .tiles()
        .iter()
        .filter(|t| t.light == Light::EternalLight)
        .count();
    if have >= need {
        return;
    }
    let mut candidates: Vec<usize> = map
        .tiles()
        .iter()
        .enumerate()
        .filter(|(_, t)| t.terrain != Terrain::CraterFloor && t.light != Light::EternalLight)
        .map(|(i, _)| i)
        .collect();
    // Highest first; equal elevation falls back to index order (row-major, i.e. coordinate order).
    candidates.sort_by_key(|&i| (-elevation.get(i).copied().unwrap_or(0), i));
    for &i in candidates.iter().take(need - have) {
        if let Some(t) = map.tiles_mut().get_mut(i) {
            t.light = Light::EternalLight;
            if t.terrain == Terrain::Plain || t.terrain == Terrain::Highland {
                t.terrain = Terrain::Peak;
            }
        }
    }
}

fn amount(rng: &mut Pcg32, range: (i32, i32)) -> u16 {
    rng.range_i32(range.0, range.1)
        .clamp(1, i32::from(u16::MAX)) as u16
}

fn scatter_deposits(map: &mut LunarMap, coords: &[HexCoord], rng: &mut Pcg32) {
    let near_pole = map.radius() / 3;
    for (tile, c) in map.tiles_mut().iter_mut().zip(coords) {
        let deposit = match tile.terrain {
            Terrain::CraterFloor => {
                let mut chance = k::ICE_CHANCE_PM;
                if c.distance(HexCoord::ORIGIN) <= near_pole {
                    chance += k::ICE_POLE_BONUS_PM;
                }
                rng.chance(chance, 1000).then(|| Deposit {
                    kind: DepositKind::WaterIce,
                    amount: amount(rng, k::ICE_AMOUNT),
                })
            }
            Terrain::Plain | Terrain::Highland => {
                // Helium-3 and minerals are rolled independently; Helium-3 wins a tie.
                let he3 = rng.chance(k::HE3_CHANCE_PM, 1000);
                let mineral_pm = if tile.terrain == Terrain::Highland {
                    k::MINERALS_ROUGH_PM
                } else {
                    k::MINERALS_PLAIN_PM
                };
                let minerals = rng.chance(mineral_pm, 1000);
                if he3 {
                    Some(Deposit {
                        kind: DepositKind::Helium3,
                        amount: amount(rng, k::HE3_AMOUNT),
                    })
                } else if minerals {
                    Some(Deposit {
                        kind: DepositKind::Minerals,
                        amount: amount(rng, k::MINERALS_AMOUNT),
                    })
                } else {
                    None
                }
            }
            Terrain::CraterRim => rng.chance(k::MINERALS_ROUGH_PM, 1000).then(|| Deposit {
                kind: DepositKind::Minerals,
                amount: amount(rng, k::MINERALS_AMOUNT),
            }),
            Terrain::Peak
            | Terrain::HydrocarbonSea
            | Terrain::ChaosIce
            | Terrain::NitrogenGlacier => None,
        };
        tile.deposit = deposit;
    }
}

fn count_within(
    map: &LunarMap,
    center: HexCoord,
    radius: u32,
    pred: impl Fn(&Tile) -> bool,
) -> usize {
    center
        .spiral(radius)
        .iter()
        .filter_map(|h| map.get(*h))
        .filter(|t| pred(t))
        .count()
}

fn deposit_is(kind: DepositKind) -> impl Fn(&Tile) -> bool {
    move |t| t.deposit.is_some_and(|d| d.kind == kind)
}

fn buildable_deposit_is(kind: DepositKind) -> impl Fn(&Tile) -> bool {
    move |t| t.terrain.is_buildable() && t.deposit.is_some_and(|d| d.kind == kind)
}

/// A start must be buildable, not in shadow, and have every key resource nearby. Helium-3, minerals
/// and eternal light only count on hexes where something can actually be built (crater rims and
/// peaks cannot hold structures). Water ice lies on crater floors, where ice miners may be placed.
fn is_fair_start(map: &LunarMap, c: HexCoord) -> bool {
    let Some(tile) = map.get(c) else { return false };
    tile.terrain.is_buildable()
        && tile.light != Light::PermanentShadow
        && count_within(
            map,
            c,
            k::START_ICE_RADIUS,
            deposit_is(DepositKind::WaterIce),
        ) > 0
        && count_within(
            map,
            c,
            k::START_HE3_RADIUS,
            buildable_deposit_is(DepositKind::Helium3),
        ) > 0
        && count_within(
            map,
            c,
            k::START_MINERALS_RADIUS,
            buildable_deposit_is(DepositKind::Minerals),
        ) > 0
        && count_within(map, c, k::START_LIGHT_RADIUS, |t| {
            t.terrain.is_buildable() && t.light == Light::EternalLight
        }) > 0
}

fn choose_starts(map: &LunarMap, params: &MapParams) -> Option<Vec<StartSite>> {
    let ring_radius = params.radius * k::START_RING_NUM / k::START_RING_DEN;
    let ring = HexCoord::ORIGIN.ring(ring_radius);
    let min_sep = (params.radius / k::START_MIN_SEP_DIV).max(k::START_MIN_SEP_FLOOR);
    let coords = map.coords();
    let players = usize::from(params.players);
    let mut starts: Vec<StartSite> = Vec::with_capacity(players);

    for p in 0..players {
        // Evenly spaced target on the ring; nearest fair candidate wins (ties: coordinate order).
        let target = *ring.get(p * ring.len() / players)?;
        let mut candidates: Vec<HexCoord> = coords
            .iter()
            .copied()
            .filter(|c| starts.iter().all(|s| s.coord.distance(*c) >= min_sep))
            .collect();
        candidates.sort_by_key(|c| (c.distance(target), *c));
        let chosen = candidates.into_iter().find(|c| is_fair_start(map, *c))?;
        starts.push(StartSite {
            player: PlayerId(p as u8),
            coord: chosen,
        });
    }
    Some(starts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gen(seed: u64, players: u8) -> LunarMap {
        generate(&MapParams::standard(seed, players)).expect("map should generate")
    }

    #[test]
    fn rejects_invalid_params() {
        let ok = MapParams::standard(1, 2);
        assert_eq!(
            generate(&MapParams {
                radius: k::MIN_RADIUS - 1,
                ..ok
            }),
            Err(MapGenError::InvalidRadius)
        );
        assert_eq!(
            generate(&MapParams {
                radius: k::MAX_RADIUS + 1,
                ..ok
            }),
            Err(MapGenError::InvalidRadius)
        );
        assert_eq!(
            generate(&MapParams { players: 0, ..ok }),
            Err(MapGenError::InvalidPlayerCount)
        );
        assert_eq!(
            generate(&MapParams {
                players: k::MAX_PLAYERS + 1,
                ..ok
            }),
            Err(MapGenError::InvalidPlayerCount)
        );
    }

    #[test]
    fn same_params_same_map_different_seed_different_map() {
        let a = gen(7, 4);
        let b = gen(7, 4);
        assert_eq!(a, b);
        assert_eq!(a.state_hash(), b.state_hash());
        assert_ne!(a.state_hash(), gen(8, 4).state_hash());
    }

    #[test]
    fn map_has_the_expected_shape() {
        let map = gen(1, 4);
        assert_eq!(map.len() as u32, hex_count(k::DEFAULT_RADIUS));
        assert!(!map.craters().is_empty());
        assert!(map
            .craters()
            .iter()
            .all(|c| c.radius >= k::CRATER_MIN_RADIUS as u8));
    }

    #[test]
    fn invariants_hold_across_seeds_and_player_counts() {
        for players in [1u8, 2, 3, 5, 8] {
            for seed in 0..12u64 {
                let map = gen(seed, players);
                let origin = HexCoord::ORIGIN;

                for (t, c) in map.tiles().iter().zip(map.coords()) {
                    // Shadow exactly on crater floors, eternal light never on floors.
                    assert_eq!(
                        t.light == Light::PermanentShadow,
                        t.terrain == Terrain::CraterFloor,
                        "seed {seed} at {c:?}"
                    );
                    if t.terrain == Terrain::Peak {
                        assert_eq!(t.light, Light::EternalLight);
                    }
                    if let Some(d) = t.deposit {
                        assert!(d.amount > 0);
                        match d.kind {
                            DepositKind::WaterIce => assert_eq!(t.terrain, Terrain::CraterFloor),
                            DepositKind::Helium3 => assert!(t.terrain.is_buildable()),
                            DepositKind::Minerals => assert!(matches!(
                                t.terrain,
                                Terrain::Plain | Terrain::Highland | Terrain::CraterRim
                            )),
                            DepositKind::Geothermal
                            | DepositKind::HydrocarbonLake
                            | DepositKind::TholinDunes
                            | DepositKind::CryoVent
                            | DepositKind::BrineFacula
                            | DepositKind::OrganicClay
                            | DepositKind::LineaeCrack
                            | DepositKind::PlumeVent
                            | DepositKind::NitrogenIce
                            | DepositKind::DeepTholin
                            | DepositKind::CryoCaldera => {
                                panic!("no Mars/Titan/outer deposit on Moon")
                            }
                        }
                    }
                    assert!(c.distance(origin) <= map.radius());
                }

                let eternal = map
                    .tiles()
                    .iter()
                    .filter(|t| t.light == Light::EternalLight)
                    .count();
                let need =
                    k::ETERNAL_LIGHT_BASE + k::ETERNAL_LIGHT_PER_PLAYER * usize::from(players);
                assert!(eternal >= need, "seed {seed}: {eternal} < {need}");
                assert!(map
                    .tiles()
                    .iter()
                    .any(|t| t.light == Light::PermanentShadow));

                // Starts: right count and order, fair, separated.
                assert_eq!(map.starts().len(), usize::from(players));
                let min_sep = (map.radius() / k::START_MIN_SEP_DIV).max(k::START_MIN_SEP_FLOOR);
                for (i, s) in map.starts().iter().enumerate() {
                    assert_eq!(s.player, PlayerId(i as u8));
                    assert!(is_fair_start(&map, s.coord), "seed {seed} player {i}");
                    for o in &map.starts()[..i] {
                        assert!(o.coord.distance(s.coord) >= min_sep);
                    }
                }
            }
        }
    }

    #[test]
    fn first_attempt_usually_succeeds() {
        // Not an invariant, but a tuning canary: retries should be rare on the default map.
        let retried = (0..30u64).filter(|s| gen(*s, 4).attempt() > 0).count();
        assert!(retried <= 3, "{retried}/30 seeds needed a retry");
    }

    /// Seed 103 on a radius-12, 4-player map is known to need a second attempt.
    #[test]
    fn retry_path_still_yields_fair_starts() {
        let params = MapParams {
            seed: 103,
            radius: 12,
            players: 4,
        };
        let map = generate(&params).expect("retry should succeed");
        assert_eq!(map.attempt(), 1);
        assert_eq!(map.starts().len(), 4);
        assert!(map.starts().iter().all(|s| is_fair_start(&map, s.coord)));
        assert_eq!(map, generate(&params).expect("deterministic"));
    }

    /// Small maps cannot always fit many players: that is an error code, never a panic.
    #[test]
    fn crowded_small_map_reports_no_valid_starts() {
        let params = MapParams {
            seed: 6,
            radius: k::MIN_RADIUS,
            players: k::MAX_PLAYERS,
        };
        assert_eq!(generate(&params), Err(MapGenError::NoValidStarts));
    }

    #[test]
    fn other_radii_keep_the_invariants() {
        for radius in [12u32, 16, 40, 60] {
            for seed in 0..3u64 {
                let map = generate(&MapParams {
                    seed,
                    radius,
                    players: 4,
                })
                .expect("generates");
                assert_eq!(map.len() as u32, hex_count(radius));
                assert_eq!(map.starts().len(), 4);
                assert!(map.starts().iter().all(|s| is_fair_start(&map, s.coord)));
            }
        }
    }

    /// Golden hash of the default 4-player map for seed 2028. Any change to generation order,
    /// constants or algorithm changes this value: call it out when updating it.
    #[test]
    fn golden_map_hash() {
        assert_eq!(gen(2028, 4).state_hash(), GOLDEN_MAP_2028_4P);
    }

    const GOLDEN_MAP_2028_4P: u64 = 9_264_584_364_685_894_764;
}
