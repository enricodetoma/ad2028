//! Per-turn economy: Earth cargo, Mars supply pods, lunar and Martian production,
//! isolated per-layer life-support shortages, satellite arrivals and construction.

use crate::data::buildings;
use crate::data::climate;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::map::Tile;
use crate::mars_climate::DustLevel;
use crate::resources::{ResourceKind, Stock};
use crate::state::{GameState, StructureKind};
use crate::turn::Event;

/// Whether a resource is one of the four life-support resources.
fn is_life_support(k: ResourceKind) -> bool {
    rules::LIFE_SUPPORT.contains(&k)
}

/// Runs deliveries, lunar & Martian economy, satellite arrivals and construction progress.
pub(crate) fn run(state: &mut GameState, events: &mut Vec<Event>) {
    let turn = state.turn;

    // 1. Earth cargo and Mars supply deliveries (reduced by Earth climate disasters).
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
    }

    // 2. Production, upkeep and shortages per player (Moon/Orbit isolated from Mars life support).
    let penalty = state.climate_penalty;
    let dust_level = state.mars_dust_level;
    let dust_solar_pm = dust_level.solar_permille();
    for pi in 0..state.players.len() {
        let Some(id) = state.players.get(pi).map(|p| p.id) else {
            continue;
        };
        let Some(superpower) = state.players.get(pi).map(|p| p.superpower) else {
            continue;
        };
        let has_mars_colony = state.mars_colonies.contains_key(&id);

        // 2a. Lunar surface + orbital satellites.
        let mut life_net = Stock::ZERO;
        let mut other_out = Stock::ZERO;
        let mut base_out = Stock::ZERO;
        for s in state
            .structures
            .values()
            .filter(|s| s.owner == id && s.operational())
        {
            let mut out = buildings::output(s.kind);
            if s.kind == StructureKind::SolarArray {
                let tile_permille = state
                    .map
                    .get(s.coord)
                    .map_or(1000, |t: &Tile| buildings::solar_permille(t));
                let combined = tile_permille * superpower.solar_permille() / 1000;
                out = out.scaled_permille(combined);
            }
            for (k, v) in out.iter() {
                if is_life_support(k) {
                    life_net = life_net.saturating_add(&Stock::ZERO.with(k, v));
                } else if s.kind == StructureKind::Base {
                    base_out = base_out.saturating_add(&Stock::ZERO.with(k, v));
                } else {
                    other_out = other_out.saturating_add(&Stock::ZERO.with(k, v));
                }
            }
            let up = buildings::upkeep(s.kind);
            life_net = life_net.saturating_add(&up.scaled_permille(-1000));
        }

        let mut relays = 0i64;
        let mut shades = 0i64;
        let mut mars_mirrors = 0i64;
        for sat in state
            .satellites
            .values()
            .filter(|x| x.owner == id && x.arrival_turn <= turn)
        {
            life_net = life_net.saturating_add(&sat.kind.upkeep().scaled_permille(-1000));
            match (sat.node, sat.kind) {
                (OrbitalNode::L1, SatelliteKind::RelayPower) => relays += 1,
                (OrbitalNode::L1, SatelliteKind::SolarShade) => shades += 1,
                (OrbitalNode::MarsOrbit, SatelliteKind::OrbitalMirror) => mars_mirrors += 1,
                _ => {}
            }
        }

        // 2b. Mars surface (isolated life support; strategic resources go to shared stock).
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
                    // Burns lunar Helium-3 for high storm-proof Energy on Mars.
                    if initial_he3.saturating_sub(he3_used) < rules::REACTOR_HE3_UPKEEP {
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
                        mars_life_net = mars_life_net.saturating_add(&Stock::ZERO.with(k, v));
                    } else {
                        mars_other_out = mars_other_out.saturating_add(&Stock::ZERO.with(k, v));
                    }
                }
                let up = buildings::upkeep(s.kind);
                mars_life_net = mars_life_net.saturating_add(&up.scaled_permille(-1000));
            }
        }

        let Some(p) = state.players.get_mut(pi) else {
            continue;
        };

        // Apply lunar life support & shortage.
        let mut shortage = false;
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
        let mut next = p.stock.saturating_add_capped(&life_net, rules::STOCK_CAP);
        if he3_used > 0 {
            next = next.saturating_add_capped(
                &Stock::ZERO.with(ResourceKind::Helium3, -he3_used),
                rules::STOCK_CAP,
            );
        }
        let mut net_report = life_net;
        if shortage {
            let credits = base_out.get(ResourceKind::Credits);
            let reduced = credits.saturating_mul(1000 - penalty.clamp(0, 1000)) / 1000;
            let gain = base_out
                .saturating_add(&Stock::ZERO.with(ResourceKind::Credits, reduced - credits));
            next = next.saturating_add_capped(&gain, rules::STOCK_CAP);
            net_report = net_report.saturating_add(&gain);
        } else {
            let mut gain = other_out.saturating_add(&base_out);
            gain = gain.saturating_add(&Stock::ZERO.with(
                ResourceKind::Credits,
                relays.saturating_mul(orbit::RELAY_CREDITS),
            ));
            let credits = gain.get(ResourceKind::Credits);
            let reduced = credits.saturating_mul(1000 - penalty.clamp(0, 1000)) / 1000;
            gain = gain.saturating_add(&Stock::ZERO.with(ResourceKind::Credits, reduced - credits));
            next = next.saturating_add_capped(&gain, rules::STOCK_CAP);
            net_report = net_report.saturating_add(&gain);
        }

        // Apply isolated Mars life support & Mars strategic output.
        let mut mars_shortage = false;
        let mut mars_net_report = mars_life_net;
        if has_mars_colony {
            for k in rules::LIFE_SUPPORT {
                let after = p
                    .mars_life_stock
                    .get(k)
                    .saturating_add(mars_life_net.get(k));
                if after < 0 {
                    mars_shortage = true;
                    events.push(Event::MarsLifeSupportShortage {
                        player: id,
                        resource: k,
                    });
                }
            }
            let mut next_mars = p
                .mars_life_stock
                .saturating_add_capped(&mars_life_net, rules::STOCK_CAP);
            for k in rules::LIFE_SUPPORT {
                if next_mars.get(k) < 0 {
                    next_mars = next_mars.with(k, 0);
                }
            }
            p.mars_life_stock = next_mars;

            let mut mars_gain = if mars_shortage {
                mars_colony_out
            } else {
                mars_other_out.saturating_add(&mars_colony_out)
            };
            let mc = mars_gain.get(ResourceKind::Credits);
            let mc_reduced = mc.saturating_mul(1000 - penalty.clamp(0, 1000)) / 1000;
            mars_gain =
                mars_gain.saturating_add(&Stock::ZERO.with(ResourceKind::Credits, mc_reduced - mc));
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

        // Negative lunar life-support stock is clamped to zero.
        for k in rules::LIFE_SUPPORT {
            if next.get(k) < 0 {
                next = next.with(k, 0);
            }
        }
        p.stock = next;
        p.last_net = net_report;
        p.in_shortage = shortage;
        p.mars_last_net = mars_net_report;
        p.mars_in_shortage = mars_shortage;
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

    // 4. Construction progresses (Moon and Mars).
    for s in state.structures.values_mut() {
        if s.build_left > 0 {
            s.build_left -= 1;
            if s.build_left == 0 {
                events.push(Event::ConstructionCompleted {
                    player: s.owner,
                    kind: s.kind,
                    coord: s.coord,
                });
            }
        }
    }
    for s in state.mars_structures.values_mut() {
        if s.build_left > 0 {
            s.build_left -= 1;
            if s.build_left == 0 {
                events.push(Event::MarsConstructionCompleted {
                    player: s.owner,
                    kind: s.kind,
                    coord: s.coord,
                });
            }
        }
    }
}
