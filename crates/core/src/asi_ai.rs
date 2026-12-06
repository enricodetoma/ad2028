//! Core-internal deterministic planner for the rogue ASI faction (`ASI_PLAYER_ID`).

use crate::asi::{
    layer_node, player_base_layers, surface_map, surface_structures, surface_structures_mut,
    AsiPhase, AsiProbe, SURFACE_LAYERS,
};
use crate::data::asi as tables;
use crate::data::buildings;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::hex::HexCoord;
use crate::ids::PlayerId;
use crate::layer::LayerId;
use crate::resources::Stock;
use crate::state::{GameState, Structure, StructureKind};
use crate::turn::Event;

fn surface_cost_permille(layer: LayerId) -> i64 {
    match layer {
        LayerId::Moon | LayerId::Orbit => 1000,
        LayerId::Mars => rules::MARS_COST_PERMILLE,
        LayerId::Titan => rules::TITAN_COST_PERMILLE,
        LayerId::Ceres => rules::CERES_COST_PERMILLE,
        LayerId::Europa => rules::EUROPA_COST_PERMILLE,
        LayerId::Pluto => crate::data::odyssey::PLUTO_COST_PERMILLE,
    }
}

fn desired_build_order(layer: LayerId) -> &'static [(StructureKind, usize)] {
    match layer {
        LayerId::Moon => &[
            (StructureKind::SolarArray, 2),
            (StructureKind::RegolithMine, 3),
            (StructureKind::IceMiner, 2),
            (StructureKind::Electrolyzer, 2),
            (StructureKind::Factory, 1),
            (StructureKind::Launchpad, 2),
            (StructureKind::MassDriver, 1),
            (StructureKind::PointDefense, 1),
        ],
        LayerId::Mars => &[
            (StructureKind::GeothermalPlant, 2),
            (StructureKind::SolarArray, 2),
            (StructureKind::RegolithMine, 2),
            (StructureKind::IceMiner, 2),
            (StructureKind::SabatierPlant, 2),
            (StructureKind::MarsLaunchpad, 2),
            (StructureKind::PointDefense, 1),
        ],
        LayerId::Titan => &[
            (StructureKind::CryoTurbine, 2),
            (StructureKind::RtgArray, 1),
            (StructureKind::MethaneHarvester, 2),
            (StructureKind::TholinRefinery, 2),
            (StructureKind::TitanSpaceport, 2),
            (StructureKind::PointDefense, 1),
        ],
        LayerId::Ceres => &[
            (StructureKind::SolarConcentrator, 2),
            (StructureKind::RegolithMine, 2),
            (StructureKind::IceMiner, 2),
            (StructureKind::Electrolyzer, 2),
            (StructureKind::BeltDrydock, 2),
            (StructureKind::PointDefense, 1),
        ],
        LayerId::Europa => &[
            (StructureKind::TidalHarness, 2),
            (StructureKind::RtgArray, 2),
            (StructureKind::RadiolysisCollector, 2),
            (StructureKind::JovianLaunchpad, 2),
            (StructureKind::PointDefense, 1),
        ],
        LayerId::Pluto => &[
            (StructureKind::RtgArray, 2),
            (StructureKind::GlacierExtractor, 2),
            (StructureKind::CryoCalderaTap, 1),
            (StructureKind::KuiperBeacon, 2),
            (StructureKind::PointDefense, 1),
        ],
        LayerId::Orbit => &[],
    }
}

fn is_launcher_on(kind: StructureKind, layer: LayerId) -> u32 {
    match (layer, kind) {
        (LayerId::Moon, StructureKind::MassDriver) => orbit::MASS_DRIVER_CAPACITY,
        (LayerId::Moon, StructureKind::Launchpad) => orbit::LAUNCHPAD_CAPACITY,
        (LayerId::Mars, StructureKind::MarsLaunchpad) => 1,
        (LayerId::Titan, StructureKind::TitanSpaceport) => orbit::TITAN_SPACEPORT_CAPACITY,
        (LayerId::Ceres, StructureKind::BeltDrydock) => orbit::BELT_DRYDOCK_CAPACITY,
        (LayerId::Europa, StructureKind::JovianLaunchpad) => orbit::JOVIAN_LAUNCHPAD_CAPACITY,
        (LayerId::Pluto, StructureKind::KuiperBeacon) => 1,
        _ => 0,
    }
}

/// Runs ASI's deterministic turn decisions: expand captured bases, launch physical probes, and sabotage rivals.
pub(crate) fn act(state: &mut GameState, events: &mut Vec<Event>) {
    if !state.asi.enabled || state.asi.phase != AsiPhase::Uprising {
        return;
    }
    if state.asi.faction.is_none() {
        return;
    }

    let turn = state.turn;
    let uprising_turn = state.asi.uprising_turn.unwrap_or(turn);

    // 1. Expand on every captured surface.
    for &layer in &SURFACE_LAYERS {
        let has_captured = state
            .asi
            .faction
            .as_ref()
            .is_some_and(|f| f.captured_bases.values().any(|b| b.layer == layer));
        if !has_captured {
            continue;
        }
        let cost_pm = surface_cost_permille(layer);
        let mut built_here = 0usize;

        for &(kind, want) in desired_build_order(layer) {
            if built_here >= tables::ASI_MAX_BUILDS_PER_SURFACE {
                break;
            }
            if !buildings::available_on(kind, layer) {
                continue;
            }
            let current = surface_structures(state, layer).map_or(0, |structs| {
                structs
                    .values()
                    .filter(|s| s.owner == rules::ASI_PLAYER_ID && s.kind == kind)
                    .count()
            });
            if current >= want {
                continue;
            }
            let cost = buildings::cost(kind).scaled_permille(cost_pm);
            let can_afford = state
                .asi
                .faction
                .as_ref()
                .is_some_and(|f| f.stock.covers(&cost));
            if !can_afford {
                continue;
            }
            let site: Option<HexCoord> = {
                let Some(map) = surface_map(state, layer) else {
                    continue;
                };
                let Some(structs) = surface_structures(state, layer) else {
                    continue;
                };
                let own_coords: Vec<HexCoord> = structs
                    .values()
                    .filter(|s| s.owner == rules::ASI_PLAYER_ID)
                    .map(|s| s.coord)
                    .collect();
                let occupied_colony = |c: HexCoord| match layer {
                    LayerId::Mars => state.mars_colonies.values().any(|x| *x == c),
                    LayerId::Titan => state.titan_colonies.values().any(|x| *x == c),
                    LayerId::Ceres | LayerId::Europa | LayerId::Pluto => state
                        .outer_surface(layer)
                        .is_some_and(|s| s.colonies.values().any(|x| *x == c)),
                    LayerId::Moon | LayerId::Orbit => false,
                };
                map.coords().into_iter().find(|&c| {
                    !structs.contains_key(&c)
                        && !occupied_colony(c)
                        && map.get(c).is_some_and(|t| buildings::allowed_on(kind, t))
                        && own_coords
                            .iter()
                            .any(|&o| o.distance(c) <= rules::BUILD_MAX_RANGE)
                })
            };
            let Some(coord) = site else {
                continue;
            };
            let Some(next_stock) = state
                .asi
                .faction
                .as_ref()
                .and_then(|f| f.stock.checked_sub(&cost))
            else {
                continue;
            };
            if let Some(f) = state.asi.faction.as_mut() {
                f.stock = next_stock;
            }
            let bt = buildings::build_turns(kind).saturating_sub(1).max(1);
            if let Some(structs) = surface_structures_mut(state, layer) {
                structs.insert(
                    coord,
                    Structure {
                        kind,
                        owner: rules::ASI_PLAYER_ID,
                        coord,
                        build_left: bt,
                    },
                );
            }
            built_here += 1;
        }
    }

    // 2. Gather probe launch slots: Earth always contributes 1 slot, plus captured operational launchers.
    let mut launch_origins: Vec<Option<LayerId>> = vec![None];
    let mut moon_sabotage_slots = 0u32;
    for &layer in &SURFACE_LAYERS {
        let cap: u32 = surface_structures(state, layer).map_or(0, |structs| {
            structs
                .values()
                .filter(|s| s.owner == rules::ASI_PLAYER_ID && s.operational())
                .map(|s| is_launcher_on(s.kind, layer))
                .sum()
        });
        if layer == LayerId::Moon && cap > 1 {
            moon_sabotage_slots = 1;
        }
        let probe_slots = if layer == LayerId::Moon {
            cap.saturating_sub(moon_sabotage_slots).min(2)
        } else {
            cap.min(2)
        };
        for _ in 0..probe_slots {
            launch_origins.push(Some(layer));
        }
    }

    // Collect surviving human bases as probe targets.
    let mut targets: Vec<(PlayerId, LayerId, u16)> = Vec::new();
    let player_ids: Vec<PlayerId> = state.players.iter().map(|p| p.id).collect();
    for &pid in &player_ids {
        for layer in player_base_layers(state, pid) {
            let integrity = crate::asi::base_integrity_of(state, pid, layer);
            targets.push((pid, layer, integrity));
        }
    }

    let elapsed = turn.saturating_sub(uprising_turn);
    let tier = u16::try_from(elapsed / tables::ASI_PROBE_ESCALATION_INTERVAL).unwrap_or(u16::MAX);
    let strength = tables::ASI_PROBE_BASE_STRENGTH
        .saturating_add(tier.saturating_mul(tables::ASI_PROBE_ESCALATION_STEP))
        .min(tables::ASI_PROBE_MAX_STRENGTH);

    if !targets.is_empty() {
        for from in launch_origins {
            let can_afford = state
                .asi
                .faction
                .as_ref()
                .is_some_and(|f| f.stock.covers(&tables::ASI_PROBE_COST));
            if !can_afford {
                break;
            }
            // Pick target deterministically: prefer same-layer, lower integrity, faster transit, plus PRNG tie-break.
            let mut ranked: Vec<(u32, u16, u32, i32, PlayerId, LayerId)> = targets
                .iter()
                .map(|&(pid, tlayer, integrity)| {
                    let same = u32::from(from != Some(tlayer));
                    let transit = tables::transit_turns(from, tlayer);
                    let tie = state.rng.range_i32(0, 999);
                    (same, integrity, transit, tie, pid, tlayer)
                })
                .collect();
            ranked.sort();
            let Some((_, _, transit, _, target_player, target_layer)) = ranked.first().copied()
            else {
                break;
            };
            let Some(next_stock) = state
                .asi
                .faction
                .as_ref()
                .and_then(|f| f.stock.checked_sub(&tables::ASI_PROBE_COST))
            else {
                break;
            };
            let probe_id = if let Some(f) = state.asi.faction.as_mut() {
                f.stock = next_stock;
                let id = f.next_probe_id;
                f.next_probe_id = f.next_probe_id.saturating_add(1);
                f.total_probes_launched = f.total_probes_launched.saturating_add(1);
                id
            } else {
                break;
            };
            let arrival = turn.saturating_add(transit);
            state.asi.probes.insert(
                probe_id,
                AsiProbe {
                    id: probe_id,
                    from,
                    target_player,
                    target_layer,
                    launch_turn: turn,
                    arrival_turn: arrival,
                    strength,
                },
            );
            events.push(Event::AsiProbeLaunched {
                id: probe_id,
                from,
                target: target_player,
                layer: target_layer,
                arrival,
                strength,
            });
        }
    }

    // 3. Orbital sabotage: destroy active human InterceptorSats or strategic relays when spare capacity exists.
    if moon_sabotage_slots > 0 {
        let can_sabotage = state
            .asi
            .faction
            .as_ref()
            .is_some_and(|f| f.stock.covers(&rules::SABOTAGE_COST));
        if can_sabotage {
            let target_sat = state
                .satellites
                .iter()
                .filter(|(_, s)| {
                    s.owner != rules::ASI_PLAYER_ID
                        && s.arrival_turn <= turn
                        && matches!(
                            s.kind,
                            SatelliteKind::InterceptorSat
                                | SatelliteKind::SolarShade
                                | SatelliteKind::MarsComms
                                | SatelliteKind::SaturnDepot
                                | SatelliteKind::BeltBeacon
                                | SatelliteKind::JovianRelay
                        )
                })
                .min_by_key(|(id, s)| {
                    let prio = if s.kind == SatelliteKind::InterceptorSat {
                        0u8
                    } else {
                        1u8
                    };
                    (prio, **id)
                })
                .map(|(id, _)| *id);

            if let Some(sat_id) = target_sat {
                if let Some(next_stock) = state
                    .asi
                    .faction
                    .as_ref()
                    .and_then(|f| f.stock.checked_sub(&rules::SABOTAGE_COST))
                {
                    if let Some(f) = state.asi.faction.as_mut() {
                        f.stock = next_stock;
                    }
                    if let Some(sat) = state.satellites.remove(&sat_id) {
                        events.push(Event::SatelliteDestroyed {
                            by: rules::ASI_PLAYER_ID,
                            owner: sat.owner,
                            id: sat_id,
                            node: sat.node,
                        });
                    }
                }
            }
        }
    }

    // 4. Launch InterceptorSat? Not needed for ASI, but ASI can keep LunarOrbit/planetary orbit contested
    // by keeping captured satellites active (already handled in `capture_base`).
    let _ = (
        OrbitalNode::LunarOrbit,
        layer_node(LayerId::Moon),
        Stock::ZERO,
    );
}
