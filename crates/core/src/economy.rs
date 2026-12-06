//! Per-turn economy: Earth cargo, Mars & Titan supply pods, lunar/Martian/Titan production,
//! isolated per-layer life-support shortages, Mars-then-Titan He-3 priority, satellite arrivals and construction.

use std::collections::BTreeMap;

use crate::astrobiology::InterstellarTech;
use crate::ceres_climate::CeresHazard;
use crate::data::buildings;
use crate::data::climate;
use crate::data::odyssey as outer;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::europa_climate::EuropaCycle;
use crate::hex::HexCoord;
use crate::ids::PlayerId;
use crate::layer::LayerId;
use crate::map::Tile;
use crate::mars_climate::DustLevel;
use crate::pluto_climate::{self, PlutoCycle};
use crate::resources::{ResourceKind, Stock};
use crate::state::{GameState, Structure, StructureKind};
use crate::titan_climate::TitanWeather;
use crate::turn::Event;

/// Whether a resource is one of the four life-support resources.
fn is_life_support(k: ResourceKind) -> bool {
    rules::LIFE_SUPPORT.contains(&k)
}

/// Applies Earth climate Credits penalty (permille) to a strategic gain stock.
fn apply_credit_penalty(gain: Stock, penalty: i64) -> Stock {
    let credits = gain.get(ResourceKind::Credits);
    let reduced = credits.saturating_mul(1000 - penalty.clamp(0, 1000)) / 1000;
    gain.saturating_add(&Stock::ZERO.with(ResourceKind::Credits, reduced - credits))
}

/// Evaluates isolated life support shortage for a colony layer and clamps negative life-support stock to 0.
fn resolve_isolated_life_support(
    player: PlayerId,
    life_stock: &mut Stock,
    life_net: &Stock,
    events: &mut Vec<Event>,
    make_shortage: impl Fn(PlayerId, ResourceKind) -> Event,
) -> bool {
    let mut shortage = false;
    for k in rules::LIFE_SUPPORT {
        let after = life_stock.get(k).saturating_add(life_net.get(k));
        if after < 0 {
            shortage = true;
            events.push(make_shortage(player, k));
        }
    }
    let mut next = life_stock.saturating_add_capped(life_net, rules::STOCK_CAP);
    for k in rules::LIFE_SUPPORT {
        if next.get(k) < 0 {
            next = next.with(k, 0);
        }
    }
    *life_stock = next;
    shortage
}

/// Scales only the `Energy` component of an upkeep stock by `heating_pm` (Titan cryo-heating).
fn scale_titan_upkeep(up: Stock, heating_pm: i64) -> Stock {
    let e = up.get(ResourceKind::Energy);
    if e == 0 || heating_pm == 1000 {
        return up;
    }
    let scaled_e = crate::fixed::mul_div(e, heating_pm, 1000).unwrap_or(e);
    up.with(ResourceKind::Energy, scaled_e)
}

/// Decrements remaining construction turns for one surface layer and emits completion events.
fn advance_construction(
    structures: &mut BTreeMap<HexCoord, Structure>,
    events: &mut Vec<Event>,
    make_done: impl Fn(PlayerId, StructureKind, HexCoord) -> Event,
) {
    for s in structures.values_mut() {
        if s.build_left > 0 {
            s.build_left -= 1;
            if s.build_left == 0 {
                events.push(make_done(s.owner, s.kind, s.coord));
            }
        }
    }
}

/// Active facility counts returned from `economy::run` for climate/science steps.
pub(crate) struct EconomyStats {
    pub titan_drills: Vec<usize>,
    pub titan_hubs: Vec<usize>,
    pub ceres_brine: Vec<usize>,
    pub ceres_clay: Vec<usize>,
    pub europa_cryobots: Vec<usize>,
    pub europa_biolabs: Vec<usize>,
}

/// Scales `Food` and `Water` components of an upkeep stock by `permille` (`BioRegenEcology` passive).
fn scale_bio_regen_upkeep(up: Stock, has_bio_regen: bool) -> Stock {
    if !has_bio_regen {
        return up;
    }
    let mut out = up;
    for k in [ResourceKind::Food, ResourceKind::Water] {
        let v = out.get(k);
        if v > 0 {
            let scaled =
                crate::fixed::mul_div(v, rules::BIO_REGEN_UPKEEP_PERMILLE, 1000).unwrap_or(v);
            out = out.with(k, scaled);
        }
    }
    out
}

/// Runs deliveries, lunar/Martian/Titan/outer economy, satellite arrivals and construction progress.
pub(crate) fn run(state: &mut GameState, events: &mut Vec<Event>) -> EconomyStats {
    let turn = state.turn;
    let mut active_titan_drills = vec![0usize; state.players.len()];
    let mut active_titan_hubs = vec![0usize; state.players.len()];
    let mut active_ceres_brine = vec![0usize; state.players.len()];
    let mut active_ceres_clay = vec![0usize; state.players.len()];
    let mut active_europa_cryobots = vec![0usize; state.players.len()];
    let mut active_europa_biolabs = vec![0usize; state.players.len()];

    // 1. Earth cargo, Mars supply, and Titan supply deliveries (Earth cargo reduced by disasters).
    let cargo_permille = if state.climate_level >= climate::CARGO_PENALTY_LEVEL {
        (1000 - state.climate_penalty).clamp(0, 1000)
    } else {
        1000
    };
    for p in &mut state.players {
        let arrived = p.cargo_due.iter().filter(|d| **d <= turn).count();
        p.cargo_due.retain(|d| *d > turn);
        for _ in 0..arrived {
            let content = rules::CARGO_CONTENT.scaled_permille(cargo_permille);
            p.stock = p.stock.saturating_add_capped(&content, rules::STOCK_CAP);
            p.last_cargo_turn = Some(turn);
            events.push(Event::CargoDelivered {
                player: p.id,
                permille: cargo_permille,
            });
        }

        let mars_arrived = p.mars_supply_due.iter().filter(|d| **d <= turn).count();
        p.mars_supply_due.retain(|d| *d > turn);
        for _ in 0..mars_arrived {
            p.mars_life_stock = p
                .mars_life_stock
                .saturating_add_capped(&rules::MARS_SUPPLY_CONTENT, rules::STOCK_CAP);
            p.last_mars_supply_turn = Some(turn);
            events.push(Event::MarsSupplyDelivered { player: p.id });
        }

        let titan_arrived = p.titan_supply_due.iter().filter(|d| **d <= turn).count();
        p.titan_supply_due.retain(|d| *d > turn);
        for _ in 0..titan_arrived {
            p.titan_life_stock = p
                .titan_life_stock
                .saturating_add_capped(&rules::TITAN_SUPPLY_CONTENT, rules::STOCK_CAP);
            p.last_titan_supply_turn = Some(turn);
            events.push(Event::TitanSupplyDelivered { player: p.id });
        }

        if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Pluto) {
            let arrived = ps.supply_due.iter().filter(|due| **due <= turn).count();
            ps.supply_due.retain(|due| *due > turn);
            for _ in 0..arrived {
                ps.life_stock = ps
                    .life_stock
                    .saturating_add_capped(&outer::PLUTO_SUPPLY_CONTENT, rules::STOCK_CAP);
                ps.last_supply_turn = Some(turn);
                events.push(Event::SurfaceSupplyDelivered {
                    layer: LayerId::Pluto,
                    player: p.id,
                });
            }
        }
        if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Ceres) {
            let ceres_arrived = ps.supply_due.iter().filter(|d| **d <= turn).count();
            ps.supply_due.retain(|d| *d > turn);
            for _ in 0..ceres_arrived {
                ps.life_stock = ps
                    .life_stock
                    .saturating_add_capped(&rules::CERES_SUPPLY_CONTENT, rules::STOCK_CAP);
                ps.last_supply_turn = Some(turn);
                events.push(Event::SurfaceSupplyDelivered {
                    layer: LayerId::Ceres,
                    player: p.id,
                });
            }
        }

        if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Europa) {
            let europa_arrived = ps.supply_due.iter().filter(|d| **d <= turn).count();
            ps.supply_due.retain(|d| *d > turn);
            for _ in 0..europa_arrived {
                ps.life_stock = ps
                    .life_stock
                    .saturating_add_capped(&rules::EUROPA_SUPPLY_CONTENT, rules::STOCK_CAP);
                ps.last_supply_turn = Some(turn);
                events.push(Event::SurfaceSupplyDelivered {
                    layer: LayerId::Europa,
                    player: p.id,
                });
            }
        }
    }

    // 2. Production, upkeep and shortages per player (Moon/Orbit, Mars, and Titan life support isolated).
    let penalty = state.climate_penalty;
    let dust_level = state.mars_dust_level;
    let dust_solar_pm = dust_level.solar_permille();
    let titan_weather = state.titan_weather;
    let titan_heating_pm = titan_weather.heating_permille();

    for pi in 0..state.players.len() {
        let Some(id) = state.players.get(pi).map(|p| p.id) else {
            continue;
        };
        if state.players.get(pi).is_some_and(|p| p.asi.eliminated) {
            continue;
        }
        let Some(superpower) = state.players.get(pi).map(|p| p.superpower) else {
            continue;
        };
        let has_moon_base = crate::asi::player_has_base_on(state, id, LayerId::Moon);
        let has_mars_colony = state.mars_colonies.contains_key(&id);
        let has_titan_colony = state.titan_colonies.contains_key(&id);
        let has_ceres_colony = state
            .outer_surface(LayerId::Ceres)
            .is_some_and(|s| s.colonies.contains_key(&id));
        let has_europa_colony = state
            .outer_surface(LayerId::Europa)
            .is_some_and(|s| s.colonies.contains_key(&id));
        let moon_life_pm = crate::asi::output_permille(state, id, LayerId::Moon, true);
        let moon_ind_pm = crate::asi::output_permille(state, id, LayerId::Moon, false);
        let mars_life_pm = crate::asi::output_permille(state, id, LayerId::Mars, true);
        let mars_ind_pm = crate::asi::output_permille(state, id, LayerId::Mars, false);
        let titan_life_pm = crate::asi::output_permille(state, id, LayerId::Titan, true);
        let titan_ind_pm = crate::asi::output_permille(state, id, LayerId::Titan, false);
        let ceres_life_pm = crate::asi::output_permille(state, id, LayerId::Ceres, true);
        let ceres_ind_pm = crate::asi::output_permille(state, id, LayerId::Ceres, false);
        let europa_life_pm = crate::asi::output_permille(state, id, LayerId::Europa, true);
        let europa_ind_pm = crate::asi::output_permille(state, id, LayerId::Europa, false);
        let pluto_life_pm = crate::asi::output_permille(state, id, LayerId::Pluto, true);
        let pluto_ind_pm = crate::asi::output_permille(state, id, LayerId::Pluto, false);
        let earth_lost = state.asi.earth_lost;
        let has_bio_regen = state
            .players
            .get(pi)
            .is_some_and(|p| p.astrobiology.has_tech(InterstellarTech::BioRegenEcology));
        let has_radiotrophic = state.players.get(pi).is_some_and(|p| {
            p.astrobiology
                .has_tech(InterstellarTech::RadiotrophicShielding)
        });

        // 2a. Lunar surface + orbital satellites.
        let mut life_net = Stock::ZERO;
        let mut other_out = Stock::ZERO;
        let mut base_out = Stock::ZERO;
        let mut has_moon_presence = has_moon_base;
        for s in state
            .structures
            .values()
            .filter(|s| s.owner == id && s.operational())
        {
            has_moon_presence = true;
            let mut out = buildings::output(s.kind);
            if s.kind == StructureKind::SolarArray {
                let tile_permille = state
                    .map
                    .get(s.coord)
                    .map_or(1000, |t: &Tile| buildings::solar_permille(t));
                let combined = tile_permille * superpower.solar_permille() / 1000;
                out = out.scaled_permille(combined);
            }
            if s.kind == StructureKind::Base && earth_lost {
                let cr = out.get(ResourceKind::Credits);
                let scaled_cr = crate::fixed::mul_div(
                    cr,
                    crate::data::asi::EARTH_LOST_BASE_CREDITS_PERMILLE,
                    1000,
                )
                .unwrap_or(cr);
                out = out.with(ResourceKind::Credits, scaled_cr);
            }
            for (k, v) in out.iter() {
                if is_life_support(k) {
                    let scaled = crate::fixed::mul_div(v, moon_life_pm, 1000).unwrap_or(v);
                    life_net = life_net.saturating_add(&Stock::ZERO.with(k, scaled));
                } else if s.kind == StructureKind::Base {
                    let scaled = crate::fixed::mul_div(v, moon_ind_pm, 1000).unwrap_or(v);
                    base_out = base_out.saturating_add(&Stock::ZERO.with(k, scaled));
                } else {
                    let scaled = crate::fixed::mul_div(v, moon_ind_pm, 1000).unwrap_or(v);
                    other_out = other_out.saturating_add(&Stock::ZERO.with(k, scaled));
                }
            }
            let up = buildings::upkeep(s.kind);
            life_net = life_net.saturating_add(&up.scaled_permille(-1000));
        }

        let mut relays = 0i64;
        let mut shades = 0i64;
        let mut mars_mirrors = 0i64;
        let mut saturn_depots = 0i64;
        let mut ceres_beacons = 0i64;
        let mut jovian_relays = 0i64;
        for sat in state
            .satellites
            .values()
            .filter(|x| x.owner == id && x.arrival_turn <= turn)
        {
            life_net = life_net.saturating_add(&sat.kind.upkeep().scaled_permille(-1000));
            match (sat.node, sat.kind) {
                (OrbitalNode::EnceladusRefuel, SatelliteKind::PlumeSkimmer) => {
                    let output = if state.player(id).is_some_and(|p| {
                        p.astrobiology
                            .has_tech(InterstellarTech::CryoCatalyticPropulsion)
                    }) {
                        outer::ENCELADUS_SKIMMER_OUTPUT.scaled_permille(1250)
                    } else {
                        outer::ENCELADUS_SKIMMER_OUTPUT
                    };
                    other_out = other_out.saturating_add(&output);
                }
                (OrbitalNode::EnceladusRefuel, SatelliteKind::PlumeSpectrometer) => {
                    other_out = other_out.saturating_add(&outer::ENCELADUS_SPECTROMETER_OUTPUT);
                }
                (OrbitalNode::L1, SatelliteKind::RelayPower) => relays += 1,
                (OrbitalNode::L1, SatelliteKind::SolarShade) => shades += 1,
                (OrbitalNode::MarsOrbit, SatelliteKind::OrbitalMirror) => mars_mirrors += 1,
                (OrbitalNode::TitanOrbit, SatelliteKind::SaturnDepot) => saturn_depots += 1,
                (OrbitalNode::CeresOrbit, SatelliteKind::BeltBeacon) => ceres_beacons += 1,
                (OrbitalNode::JovianFlyby, SatelliteKind::JovianRelay) => jovian_relays += 1,
                _ => {}
            }
        }

        // 2b. Mars surface (Mars-then-Titan Helium-3 priority per ADR 0007).
        let mut mars_life_net = Stock::ZERO;
        let mut mars_other_out = Stock::ZERO;
        let mut mars_colony_out = Stock::ZERO;
        let mut mars_sabatier_ok = false;
        let mut mars_launchpads = 0i64;
        let mut he3_used = 0i64;
        let initial_he3 = state
            .players
            .get(pi)
            .map_or(0, |p| p.stock.get(ResourceKind::Helium3));
        let initial_hc = state
            .players
            .get(pi)
            .map_or(0, |p| p.stock.get(ResourceKind::Hydrocarbons));

        if has_mars_colony {
            for (k, v) in rules::MARS_COLONY_OUTPUT.iter() {
                if is_life_support(k) {
                    mars_life_net = mars_life_net.saturating_add(&Stock::ZERO.with(k, v));
                } else {
                    mars_colony_out = mars_colony_out.saturating_add(&Stock::ZERO.with(k, v));
                }
            }
            mars_life_net =
                mars_life_net.saturating_add(&rules::MARS_COLONY_UPKEEP.scaled_permille(-1000));

            let mirror_bonus = (mars_mirrors.saturating_mul(orbit::MIRROR_SOLAR_BONUS_PM))
                .min(orbit::MIRROR_SOLAR_CAP_PM);
            let mars_solar_pm =
                (superpower.solar_permille() * (dust_solar_pm + mirror_bonus) / 1000).max(100);

            for s in state
                .mars_structures
                .values()
                .filter(|s| s.owner == id && s.operational())
            {
                if s.kind == StructureKind::Reactor {
                    if initial_he3.saturating_sub(he3_used) < rules::REACTOR_HE3_UPKEEP {
                        events.push(Event::ReactorHe3Starved {
                            player: id,
                            layer: LayerId::Mars,
                        });
                        continue;
                    }
                    he3_used = he3_used.saturating_add(rules::REACTOR_HE3_UPKEEP);
                }
                let mut out = buildings::output(s.kind);
                out = match s.kind {
                    StructureKind::SolarArray => out.scaled_permille(mars_solar_pm),
                    StructureKind::MoxiePlant => {
                        out.scaled_permille(superpower.mars_atmo_permille())
                    }
                    StructureKind::SabatierPlant
                    | StructureKind::GeothermalPlant
                    | StructureKind::Reactor => {
                        out.scaled_permille(superpower.mars_propellant_permille())
                    }
                    _ => out,
                };
                if s.kind == StructureKind::SabatierPlant {
                    mars_sabatier_ok = true;
                }
                if s.kind == StructureKind::MarsLaunchpad {
                    mars_launchpads += 1;
                }
                for (k, v) in out.iter() {
                    if is_life_support(k) {
                        let scaled = crate::fixed::mul_div(v, mars_life_pm, 1000).unwrap_or(v);
                        mars_life_net = mars_life_net.saturating_add(&Stock::ZERO.with(k, scaled));
                    } else {
                        let scaled = crate::fixed::mul_div(v, mars_ind_pm, 1000).unwrap_or(v);
                        mars_other_out =
                            mars_other_out.saturating_add(&Stock::ZERO.with(k, scaled));
                    }
                }
                let up = buildings::upkeep(s.kind);
                mars_life_net = mars_life_net.saturating_add(&up.scaled_permille(-1000));
            }
        }

        // 2c. Titan surface (isolated life support, zero solar, two-stage Hydrocarbons loop).
        let mut titan_life_net = Stock::ZERO;
        let mut titan_other_out = Stock::ZERO;
        let mut titan_colony_out = Stock::ZERO;
        let mut titan_spaceports_active = 0i64;
        let mut hc_available = initial_hc;
        let mut hc_used = 0i64;

        if has_titan_colony {
            for (k, v) in rules::TITAN_COLONY_OUTPUT.iter() {
                if is_life_support(k) {
                    titan_life_net = titan_life_net.saturating_add(&Stock::ZERO.with(k, v));
                } else {
                    titan_colony_out = titan_colony_out.saturating_add(&Stock::ZERO.with(k, v));
                }
            }
            let colony_up = scale_titan_upkeep(rules::TITAN_COLONY_UPKEEP, titan_heating_pm);
            titan_life_net = titan_life_net.saturating_add(&colony_up.scaled_permille(-1000));

            let harvester_pm = titan_weather
                .harvester_permille()
                .saturating_mul(superpower.titan_hydrocarbon_permille())
                / 1000;
            let turbine_pm = titan_weather
                .turbine_permille()
                .saturating_mul(superpower.titan_turbine_permille())
                / 1000;
            let tholin_pm = superpower.titan_tholin_permille();

            // Stage 1: MethaneHarvesters extract raw liquid Hydrocarbons first.
            for s in state.titan_structures.values().filter(|s| {
                s.owner == id && s.operational() && s.kind == StructureKind::MethaneHarvester
            }) {
                let out = buildings::output(s.kind)
                    .scaled_permille(harvester_pm)
                    .scaled_permille(titan_ind_pm);
                let hc = out.get(ResourceKind::Hydrocarbons);
                hc_available = hc_available.saturating_add(hc);
                titan_other_out = titan_other_out.saturating_add(&out);
                let up = scale_titan_upkeep(buildings::upkeep(s.kind), titan_heating_pm);
                titan_life_net = titan_life_net.saturating_add(&up.scaled_permille(-1000));
            }

            // Stage 2: Downstream consumers & power plants in canonical coordinate order.
            for s in state.titan_structures.values().filter(|s| {
                s.owner == id && s.operational() && s.kind != StructureKind::MethaneHarvester
            }) {
                if s.kind == StructureKind::Reactor {
                    if initial_he3.saturating_sub(he3_used) < rules::REACTOR_HE3_UPKEEP {
                        events.push(Event::ReactorHe3Starved {
                            player: id,
                            layer: LayerId::Titan,
                        });
                        continue;
                    }
                    he3_used = he3_used.saturating_add(rules::REACTOR_HE3_UPKEEP);
                }
                let up_raw = buildings::upkeep(s.kind);
                let hc_need = up_raw.get(ResourceKind::Hydrocarbons);
                if hc_need > 0 {
                    if hc_available < hc_need {
                        // Insufficient Hydrocarbons: facility stalls cleanly (no output, no upkeep).
                        continue;
                    }
                    hc_available -= hc_need;
                    hc_used = hc_used.saturating_add(hc_need);
                }

                let mut out = buildings::output(s.kind);
                out = match s.kind {
                    StructureKind::CryoTurbine => out.scaled_permille(turbine_pm),
                    StructureKind::TholinRefinery => out.scaled_permille(tholin_pm),
                    _ => out,
                };
                match s.kind {
                    StructureKind::OceanDrill => {
                        if let Some(slot) = active_titan_drills.get_mut(pi) {
                            *slot += 1;
                        }
                    }
                    StructureKind::AeroHub => {
                        if let Some(slot) = active_titan_hubs.get_mut(pi) {
                            *slot += 1;
                        }
                    }
                    StructureKind::TitanSpaceport => {
                        titan_spaceports_active += 1;
                    }
                    _ => {}
                }
                for (k, v) in out.iter() {
                    if is_life_support(k) {
                        let scaled = crate::fixed::mul_div(v, titan_life_pm, 1000).unwrap_or(v);
                        titan_life_net =
                            titan_life_net.saturating_add(&Stock::ZERO.with(k, scaled));
                    } else {
                        let scaled = crate::fixed::mul_div(v, titan_ind_pm, 1000).unwrap_or(v);
                        titan_other_out =
                            titan_other_out.saturating_add(&Stock::ZERO.with(k, scaled));
                    }
                }
                let up = scale_titan_upkeep(
                    up_raw.with(ResourceKind::Hydrocarbons, 0),
                    titan_heating_pm,
                );
                titan_life_net = titan_life_net.saturating_add(&up.scaled_permille(-1000));
            }
        }

        // 2d. Ceres surface (DimSolar, Main Belt brines & organic clays, isolated life support).
        let mut ceres_life_net = Stock::ZERO;
        let mut ceres_other_out = Stock::ZERO;
        let mut ceres_colony_out = Stock::ZERO;
        let mut ceres_drydocks = 0i64;
        let ceres_hazard = state
            .outer_surface(LayerId::Ceres)
            .and_then(|s| CeresHazard::from_code(s.hazard_level))
            .unwrap_or(CeresHazard::Calm);
        if has_ceres_colony {
            for (k, v) in rules::CERES_COLONY_OUTPUT.iter() {
                if is_life_support(k) {
                    ceres_life_net = ceres_life_net.saturating_add(&Stock::ZERO.with(k, v));
                } else {
                    ceres_colony_out = ceres_colony_out.saturating_add(&Stock::ZERO.with(k, v));
                }
            }
            let colony_up = scale_bio_regen_upkeep(rules::CERES_COLONY_UPKEEP, has_bio_regen);
            ceres_life_net = ceres_life_net.saturating_add(&colony_up.scaled_permille(-1000));

            let ceres_upkeep_pm = ceres_hazard.upkeep_permille(ceres_beacons > 0);
            let ceres_brine_pm = ceres_hazard.brine_permille();
            if let Some(ceres_surf) = state.outer_surface(LayerId::Ceres) {
                for s in ceres_surf
                    .structures
                    .values()
                    .filter(|s| s.owner == id && s.operational())
                {
                    if s.kind == StructureKind::Reactor {
                        if initial_he3.saturating_sub(he3_used) < rules::REACTOR_HE3_UPKEEP {
                            events.push(Event::ReactorHe3Starved {
                                player: id,
                                layer: LayerId::Ceres,
                            });
                            continue;
                        }
                        he3_used = he3_used.saturating_add(rules::REACTOR_HE3_UPKEEP);
                    }
                    let mut out = buildings::output(s.kind);
                    out = match s.kind {
                        StructureKind::SolarArray => {
                            let tile_pm = ceres_surf
                                .map
                                .get(s.coord)
                                .map_or(200, |t: &Tile| buildings::solar_permille(t));
                            out.scaled_permille(tile_pm * superpower.solar_permille() / 1000)
                        }
                        StructureKind::SolarConcentrator => {
                            out.scaled_permille(superpower.solar_permille())
                        }
                        StructureKind::BrineExtractor => {
                            if let Some(slot) = active_ceres_brine.get_mut(pi) {
                                *slot += 1;
                            }
                            out.scaled_permille(ceres_brine_pm)
                        }
                        StructureKind::OrganicClayLab => {
                            if let Some(slot) = active_ceres_clay.get_mut(pi) {
                                *slot += 1;
                            }
                            out
                        }
                        StructureKind::BeltDrydock => {
                            ceres_drydocks += 1;
                            out
                        }
                        _ => out,
                    };
                    for (k, v) in out.iter() {
                        if is_life_support(k) {
                            let scaled = crate::fixed::mul_div(v, ceres_life_pm, 1000).unwrap_or(v);
                            ceres_life_net =
                                ceres_life_net.saturating_add(&Stock::ZERO.with(k, scaled));
                        } else {
                            let scaled = crate::fixed::mul_div(v, ceres_ind_pm, 1000).unwrap_or(v);
                            ceres_other_out =
                                ceres_other_out.saturating_add(&Stock::ZERO.with(k, scaled));
                        }
                    }
                    let up_raw = scale_bio_regen_upkeep(buildings::upkeep(s.kind), has_bio_regen);
                    let up = scale_titan_upkeep(up_raw, ceres_upkeep_pm);
                    ceres_life_net = ceres_life_net.saturating_add(&up.scaled_permille(-1000));
                }
            }
        }

        // 2e. Europa surface (JovianDim, tidal flexing, radiolysis, sub-ice ocean & isolated life support).
        let mut europa_life_net = Stock::ZERO;
        let mut europa_other_out = Stock::ZERO;
        let mut europa_colony_out = Stock::ZERO;
        let mut europa_launchpads = 0i64;
        let europa_cycle = state
            .outer_surface(LayerId::Europa)
            .and_then(|s| EuropaCycle::from_code(s.hazard_level))
            .unwrap_or(EuropaCycle::QuietTide);
        if has_europa_colony {
            for (k, v) in rules::EUROPA_COLONY_OUTPUT.iter() {
                if is_life_support(k) {
                    europa_life_net = europa_life_net.saturating_add(&Stock::ZERO.with(k, v));
                } else {
                    europa_colony_out = europa_colony_out.saturating_add(&Stock::ZERO.with(k, v));
                }
            }
            let colony_up = scale_bio_regen_upkeep(rules::EUROPA_COLONY_UPKEEP, has_bio_regen);
            europa_life_net = europa_life_net.saturating_add(&colony_up.scaled_permille(-1000));

            let europa_upkeep_pm =
                europa_cycle.upkeep_permille(jovian_relays > 0, has_radiotrophic);
            let europa_tidal_pm = europa_cycle.tidal_permille();
            let europa_radiolysis_pm =
                europa_cycle.radiolysis_permille() * superpower.europa_radiolysis_permille() / 1000;
            if let Some(europa_surf) = state.outer_surface(LayerId::Europa) {
                for s in europa_surf
                    .structures
                    .values()
                    .filter(|s| s.owner == id && s.operational())
                {
                    if s.kind == StructureKind::Reactor {
                        if initial_he3.saturating_sub(he3_used) < rules::REACTOR_HE3_UPKEEP {
                            events.push(Event::ReactorHe3Starved {
                                player: id,
                                layer: LayerId::Europa,
                            });
                            continue;
                        }
                        he3_used = he3_used.saturating_add(rules::REACTOR_HE3_UPKEEP);
                    }
                    let mut out = buildings::output(s.kind);
                    out = match s.kind {
                        StructureKind::TidalHarness => out.scaled_permille(europa_tidal_pm),
                        StructureKind::RadiolysisCollector => {
                            out.scaled_permille(europa_radiolysis_pm)
                        }
                        StructureKind::CryobotDock => {
                            if let Some(slot) = active_europa_cryobots.get_mut(pi) {
                                *slot += 1;
                            }
                            out
                        }
                        StructureKind::AstroBioLab => {
                            if let Some(slot) = active_europa_biolabs.get_mut(pi) {
                                *slot += 1;
                            }
                            out
                        }
                        StructureKind::JovianLaunchpad => {
                            europa_launchpads += 1;
                            out
                        }
                        _ => out,
                    };
                    for (k, v) in out.iter() {
                        if is_life_support(k) {
                            let scaled =
                                crate::fixed::mul_div(v, europa_life_pm, 1000).unwrap_or(v);
                            europa_life_net =
                                europa_life_net.saturating_add(&Stock::ZERO.with(k, scaled));
                        } else {
                            let scaled = crate::fixed::mul_div(v, europa_ind_pm, 1000).unwrap_or(v);
                            europa_other_out =
                                europa_other_out.saturating_add(&Stock::ZERO.with(k, scaled));
                        }
                    }
                    let up_raw = scale_bio_regen_upkeep(buildings::upkeep(s.kind), has_bio_regen);
                    let up = if s.kind == StructureKind::IceVaultHabitat {
                        up_raw
                    } else {
                        scale_titan_upkeep(up_raw, europa_upkeep_pm)
                    };
                    europa_life_net = europa_life_net.saturating_add(&up.scaled_permille(-1000));
                }
            }
        }

        let pluto_surface = state
            .outer_surface(LayerId::Pluto)
            .filter(|surface| surface.colonies.contains_key(&id));
        let has_pluto_colony = pluto_surface.is_some();
        let pluto_cycle = pluto_climate::pluto_cycle(state);
        let mut pluto_net = Stock::ZERO;
        let mut pluto_science = 0i64;
        if let Some(surface) = pluto_surface {
            let upkeep_pm = if pluto_cycle == PlutoCycle::AtmoFreezeOut {
                outer::PLUTO_FREEZE_UPKEEP_PM
            } else {
                1000
            };
            pluto_net = outer::PLUTO_COLONY_OUTPUT.saturating_add(
                &scale_titan_upkeep(outer::PLUTO_COLONY_UPKEEP, upkeep_pm).scaled_permille(-1000),
            );
            let glacier_production = surface
                .structures
                .values()
                .filter(|s| {
                    s.owner == id && s.operational() && s.kind == StructureKind::GlacierExtractor
                })
                .count() as i64
                * buildings::output(StructureKind::GlacierExtractor)
                    .get(ResourceKind::Hydrocarbons);
            let mut available_hydrocarbons = hc_available.saturating_add(glacier_production);
            for structure in surface
                .structures
                .values()
                .filter(|s| s.owner == id && s.operational())
            {
                if structure.kind == StructureKind::Reactor {
                    if initial_he3.saturating_sub(he3_used) < rules::REACTOR_HE3_UPKEEP {
                        events.push(Event::ReactorHe3Starved {
                            player: id,
                            layer: LayerId::Pluto,
                        });
                        continue;
                    }
                    he3_used = he3_used.saturating_add(rules::REACTOR_HE3_UPKEEP);
                }
                let up = scale_bio_regen_upkeep(buildings::upkeep(structure.kind), has_bio_regen);
                let mut out = buildings::output(structure.kind);
                match structure.kind {
                    StructureKind::CryoCalderaTap => pluto_science += outer::PLUTO_SCIENCE_PER_TAP,
                    StructureKind::TholinRefinery => {
                        let needed = up.get(ResourceKind::Hydrocarbons);
                        if available_hydrocarbons < needed {
                            continue;
                        }
                        available_hydrocarbons -= needed;
                        pluto_science += outer::PLUTO_SCIENCE_PER_THOLIN;
                    }
                    StructureKind::GlacierExtractor
                        if pluto_cycle == PlutoCycle::GlacierConvection =>
                    {
                        out = out.scaled_permille(outer::PLUTO_GLACIER_OUTPUT_PM);
                    }
                    _ => {}
                }
                let mut scaled_out = Stock::ZERO;
                for (k, v) in out.iter() {
                    let pm = if is_life_support(k) {
                        pluto_life_pm
                    } else {
                        pluto_ind_pm
                    };
                    let sv = crate::fixed::mul_div(v, pm, 1000).unwrap_or(v);
                    scaled_out = scaled_out.with(k, sv);
                }
                pluto_net = pluto_net
                    .saturating_add(&scaled_out)
                    .saturating_add(&scale_titan_upkeep(up, upkeep_pm).scaled_permille(-1000));
            }
        }

        let Some(p) = state.players.get_mut(pi) else {
            continue;
        };

        // Apply lunar life support & shortage.
        let mut shortage = false;
        if has_moon_presence {
            for k in rules::LIFE_SUPPORT {
                let after = p.stock.get(k).saturating_add(life_net.get(k));
                if after < 0 {
                    shortage = true;
                    events.push(Event::LifeSupportShortage {
                        player: id,
                        resource: k,
                    });
                }
            }
        }
        let mut next = p.stock.saturating_add_capped(&life_net, rules::STOCK_CAP);
        if he3_used > 0 {
            next = next.saturating_add_capped(
                &Stock::ZERO.with(ResourceKind::Helium3, -he3_used),
                rules::STOCK_CAP,
            );
        }
        let mut net_report = life_net;
        if he3_used > 0 {
            net_report =
                net_report.saturating_add(&Stock::ZERO.with(ResourceKind::Helium3, -he3_used));
        }
        if shortage {
            let gain = apply_credit_penalty(base_out, penalty);
            next = next.saturating_add_capped(&gain, rules::STOCK_CAP);
            net_report = net_report.saturating_add(&gain);
        } else {
            let mut gain = other_out.saturating_add(&base_out);
            let relay_credits = if earth_lost {
                0
            } else {
                relays.saturating_mul(orbit::RELAY_CREDITS)
            };
            gain = gain.saturating_add(&Stock::ZERO.with(ResourceKind::Credits, relay_credits));
            gain = apply_credit_penalty(gain, penalty);
            next = next.saturating_add_capped(&gain, rules::STOCK_CAP);
            net_report = net_report.saturating_add(&gain);
        }

        // Apply isolated Mars life support & Mars strategic output.
        let mut mars_shortage = false;
        let mut mars_net_report = mars_life_net;
        if has_mars_colony {
            mars_shortage = resolve_isolated_life_support(
                id,
                &mut p.mars_life_stock,
                &mars_life_net,
                events,
                |player, resource| Event::MarsLifeSupportShortage { player, resource },
            );

            let mars_gain = apply_credit_penalty(
                if mars_shortage {
                    mars_colony_out
                } else {
                    mars_other_out.saturating_add(&mars_colony_out)
                },
                penalty,
            );
            next = next.saturating_add_capped(&mars_gain, rules::STOCK_CAP);
            mars_net_report = mars_net_report.saturating_add(&mars_gain);

            if !mars_shortage && mars_sabatier_ok && mars_launchpads > 0 {
                let per_pad = if dust_level == DustLevel::Global {
                    rules::MARS_LAUNCHPAD_EXPORT / 2
                } else {
                    rules::MARS_LAUNCHPAD_EXPORT
                };
                let exported = mars_launchpads
                    .saturating_mul(per_pad)
                    .saturating_mul(superpower.mars_propellant_permille())
                    / 1000;
                p.mars_goals.propellant_exported =
                    p.mars_goals.propellant_exported.saturating_add(exported);
            }
        }

        // Apply isolated Titan life support & Titan strategic output (including Hydrocarbon balance).
        let mut titan_shortage = false;
        let mut titan_net_report = titan_life_net;
        if has_titan_colony {
            titan_shortage = resolve_isolated_life_support(
                id,
                &mut p.titan_life_stock,
                &titan_life_net,
                events,
                |player, resource| Event::TitanLifeSupportShortage { player, resource },
            );
            if titan_shortage {
                if let Some(slot) = active_titan_drills.get_mut(pi) {
                    *slot = 0;
                }
                if let Some(slot) = active_titan_hubs.get_mut(pi) {
                    *slot = 0;
                }
            }

            let mut titan_gain = if titan_shortage {
                titan_colony_out
            } else {
                titan_other_out.saturating_add(&titan_colony_out)
            };
            if !titan_shortage
                && titan_spaceports_active > 0
                && titan_weather != TitanWeather::CryoSquall
            {
                let depot_bonus = (saturn_depots.saturating_mul(orbit::SATURN_DEPOT_EXPORT_BONUS))
                    .min(orbit::SATURN_DEPOT_EXPORT_CAP);
                let per_port = rules::TITAN_SPACEPORT_EXPORT.saturating_add(depot_bonus);
                let exported = titan_spaceports_active.saturating_mul(per_port);
                p.titan_goals.propellant_exported =
                    p.titan_goals.propellant_exported.saturating_add(exported);
                titan_gain = titan_gain
                    .saturating_add(&Stock::ZERO.with(ResourceKind::Propellant, exported));
            }
            if hc_used > 0 {
                titan_gain = titan_gain
                    .saturating_add(&Stock::ZERO.with(ResourceKind::Hydrocarbons, -hc_used));
            }
            titan_gain = apply_credit_penalty(titan_gain, penalty);
            next = next.saturating_add_capped(&titan_gain, rules::STOCK_CAP);
            titan_net_report = titan_net_report.saturating_add(&titan_gain);
        }

        // Apply isolated Ceres life support & BeltDrydock propellant export.
        if has_ceres_colony {
            let mut ceres_net_report = ceres_life_net;
            if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Ceres) {
                let ceres_shortage = resolve_isolated_life_support(
                    id,
                    &mut ps.life_stock,
                    &ceres_life_net,
                    events,
                    |player, resource| Event::SurfaceLifeSupportShortage {
                        layer: LayerId::Ceres,
                        player,
                        resource,
                    },
                );
                if ceres_shortage {
                    if let Some(slot) = active_ceres_brine.get_mut(pi) {
                        *slot = 0;
                    }
                    if let Some(slot) = active_ceres_clay.get_mut(pi) {
                        *slot = 0;
                    }
                } else if ceres_hazard == CeresHazard::BeltDebrisShower {
                    ps.survived_hazard = true;
                }

                let mut ceres_gain = if ceres_shortage {
                    ceres_colony_out
                } else {
                    ceres_other_out.saturating_add(&ceres_colony_out)
                };
                if !ceres_shortage && ceres_drydocks > 0 {
                    let exported = ceres_drydocks
                        .saturating_mul(rules::CERES_DRYDOCK_EXPORT)
                        .saturating_mul(superpower.ceres_export_permille())
                        / 1000;
                    ps.export_total = ps.export_total.saturating_add(exported);
                    ceres_gain = ceres_gain
                        .saturating_add(&Stock::ZERO.with(ResourceKind::Propellant, exported));
                }
                ceres_gain = apply_credit_penalty(ceres_gain, penalty);
                next = next.saturating_add_capped(&ceres_gain, rules::STOCK_CAP);
                ceres_net_report = ceres_net_report.saturating_add(&ceres_gain);
                ps.last_net = ceres_net_report;
                ps.in_shortage = ceres_shortage;
            }
        }

        // Apply isolated Europa life support & JovianLaunchpad propellant export.
        if has_europa_colony {
            let mut europa_net_report = europa_life_net;
            if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Europa) {
                let europa_shortage = resolve_isolated_life_support(
                    id,
                    &mut ps.life_stock,
                    &europa_life_net,
                    events,
                    |player, resource| Event::SurfaceLifeSupportShortage {
                        layer: LayerId::Europa,
                        player,
                        resource,
                    },
                );
                if europa_shortage {
                    if let Some(slot) = active_europa_cryobots.get_mut(pi) {
                        *slot = 0;
                    }
                    if let Some(slot) = active_europa_biolabs.get_mut(pi) {
                        *slot = 0;
                    }
                } else if europa_cycle == EuropaCycle::RadiationStorm {
                    ps.survived_hazard = true;
                }

                let mut europa_gain = if europa_shortage {
                    europa_colony_out
                } else {
                    europa_other_out.saturating_add(&europa_colony_out)
                };
                if !europa_shortage
                    && europa_launchpads > 0
                    && (europa_cycle != EuropaCycle::RadiationStorm || has_radiotrophic)
                {
                    let exported = europa_launchpads.saturating_mul(rules::EUROPA_LAUNCHPAD_EXPORT);
                    ps.export_total = ps.export_total.saturating_add(exported);
                    europa_gain = europa_gain
                        .saturating_add(&Stock::ZERO.with(ResourceKind::Propellant, exported));
                }
                europa_gain = apply_credit_penalty(europa_gain, penalty);
                next = next.saturating_add_capped(&europa_gain, rules::STOCK_CAP);
                europa_net_report = europa_net_report.saturating_add(&europa_gain);
                ps.last_net = europa_net_report;
                ps.in_shortage = europa_shortage;
            }
        }

        if has_pluto_colony {
            if let Some(surface) = p.outer_surfaces.get_mut(&LayerId::Pluto) {
                let shortage = resolve_isolated_life_support(
                    id,
                    &mut surface.life_stock,
                    &pluto_net,
                    events,
                    |player, resource| Event::SurfaceLifeSupportShortage {
                        layer: LayerId::Pluto,
                        player,
                        resource,
                    },
                );
                let self_sufficient = !shortage
                    && surface.last_supply_turn != Some(turn)
                    && rules::LIFE_SUPPORT
                        .into_iter()
                        .all(|kind| pluto_net.get(kind) > 0);
                if self_sufficient {
                    surface.foothold_streak = surface.foothold_streak.saturating_add(1);
                    surface.survived_hazard |= pluto_cycle == PlutoCycle::AtmoFreezeOut;
                } else {
                    surface.foothold_streak = 0;
                }
                if !shortage {
                    let mut strategic = pluto_net;
                    for resource in rules::LIFE_SUPPORT {
                        strategic = strategic.with(resource, 0);
                    }
                    next = next.saturating_add_capped(
                        &apply_credit_penalty(strategic, penalty),
                        rules::STOCK_CAP,
                    );
                    surface.science_total = surface.science_total.saturating_add(pluto_science);
                }
                surface.last_net = pluto_net;
                surface.in_shortage = shortage;
            }
        }

        // Negative lunar life-support stock, Hydrocarbons, and BioData are clamped to zero.
        for k in rules::LIFE_SUPPORT {
            if next.get(k) < 0 {
                next = next.with(k, 0);
            }
        }
        if next.get(ResourceKind::Hydrocarbons) < 0 {
            next = next.with(ResourceKind::Hydrocarbons, 0);
        }
        if next.get(ResourceKind::BioData) < 0 {
            next = next.with(ResourceKind::BioData, 0);
        }
        p.stock = next;
        p.last_net = net_report;
        p.in_shortage = shortage;
        p.mars_last_net = mars_net_report;
        p.mars_in_shortage = mars_shortage;
        p.titan_last_net = titan_net_report;
        p.titan_in_shortage = titan_shortage;
        p.shade = if shortage {
            0
        } else {
            shades.saturating_mul(orbit::SHADE_PER_SATELLITE)
        };
    }

    // 3. Satellites that reach their node this turn.
    for (id, sat) in &state.satellites {
        if sat.arrival_turn == turn {
            events.push(Event::SatelliteArrived {
                player: sat.owner,
                id: *id,
                kind: sat.kind,
                node: sat.node,
            });
        }
    }

    // 4. Construction progresses (Moon, Mars, and Titan).
    advance_construction(&mut state.structures, events, |player, kind, coord| {
        Event::ConstructionCompleted {
            player,
            kind,
            coord,
        }
    });
    advance_construction(&mut state.mars_structures, events, |player, kind, coord| {
        Event::MarsConstructionCompleted {
            player,
            kind,
            coord,
        }
    });
    advance_construction(
        &mut state.titan_structures,
        events,
        |player, kind, coord| Event::TitanConstructionCompleted {
            player,
            kind,
            coord,
        },
    );
    for (layer, surf) in &mut state.outer_surfaces {
        let layer = *layer;
        advance_construction(&mut surf.structures, events, |player, kind, coord| {
            Event::SurfaceConstructionCompleted {
                layer,
                player,
                kind,
                coord,
            }
        });
    }

    EconomyStats {
        titan_drills: active_titan_drills,
        titan_hubs: active_titan_hubs,
        ceres_brine: active_ceres_brine,
        ceres_clay: active_ceres_clay,
        europa_cryobots: active_europa_cryobots,
        europa_biolabs: active_europa_biolabs,
    }
}
