//! Per-turn economy: Earth cargo, production, upkeep, life-support shortages and construction.

use crate::data::buildings;
use crate::data::climate;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::map::Tile;
use crate::resources::{ResourceKind, Stock};
use crate::state::{GameState, StructureKind};
use crate::turn::Event;

/// Whether a resource is one of the four life-support resources.
fn is_life_support(k: ResourceKind) -> bool {
    rules::LIFE_SUPPORT.contains(&k)
}

/// Runs cargo arrival, the economy, satellite arrivals and construction progress for the turn.
pub(crate) fn run(state: &mut GameState, events: &mut Vec<Event>) {
    let turn = state.turn;

    // Earth cargo arrives, reduced by climate disasters.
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
    }

    // Production, upkeep and shortages, player by player in id order.
    let penalty = state.climate_penalty;
    for pi in 0..state.players.len() {
        let Some(id) = state.players.get(pi).map(|p| p.id) else {
            continue;
        };
        let superpower = match state.players.get(pi) {
            Some(p) => p.superpower,
            None => continue,
        };
        let mut life_net = Stock::ZERO;
        let mut other_out = Stock::ZERO;
        // The founding Base's own goods always arrive, so a shortage can never become a death spiral.
        let mut base_out = Stock::ZERO;
        let mars = state.mars.as_ref();
        let layers = state
            .structures
            .values()
            .map(|s| (s, Some(&state.map)))
            .chain(state.mars_structures.values().map(|s| (s, mars)));
        for (s, map) in layers.filter(|(s, _)| s.owner == id && s.operational()) {
            let mut out = buildings::output(s.kind);
            if s.kind == StructureKind::SolarArray {
                let tile_permille = map
                    .and_then(|m| m.get(s.coord))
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
        for sat in state
            .satellites
            .values()
            .filter(|x| x.owner == id && x.arrival_turn <= turn)
        {
            life_net = life_net.saturating_add(&sat.kind.upkeep().scaled_permille(-1000));
            if sat.node == OrbitalNode::L1 {
                match sat.kind {
                    SatelliteKind::RelayPower => relays += 1,
                    SatelliteKind::SolarShade => shades += 1,
                    SatelliteKind::ShipyardModule => {}
                }
            }
        }

        let Some(p) = state.players.get_mut(pi) else {
            continue;
        };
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
        let mut net_report = life_net;
        if shortage {
            // Everything but the Base's own goods stops while life support is down.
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
        // Negative life-support stock is clamped to zero, but the shortage event above is never silent.
        for k in rules::LIFE_SUPPORT {
            if next.get(k) < 0 {
                next = next.with(k, 0);
            }
        }
        p.stock = next;
        p.last_net = net_report;
        p.in_shortage = shortage;
        p.shade = if shortage {
            0
        } else {
            shades.saturating_mul(orbit::SHADE_PER_SATELLITE)
        };
    }

    // Satellites that reach their node this turn.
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

    // Construction progresses (a structure ordered on turn t with n turns works from turn t + n).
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
