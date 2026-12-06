//! Enceladus logistics and the interstellar research and completion goals.

use crate::astrobiology::AstrobiologyPillar as Pillar;
use crate::data::{kits::VictoryMode, odyssey as data, orbit::SatelliteKind, rules};
use crate::ids::PlayerId;
use crate::layer::LayerId;
use crate::state::{GameState, StructureKind};
use crate::turn::Event;

pub(crate) fn has_craft(
    state: &GameState,
    player: PlayerId,
    kind: SatelliteKind,
    allied: bool,
) -> bool {
    state.satellites.values().any(|s| {
        s.kind == kind
            && s.arrival_turn <= state.turn
            && (s.owner == player || (allied && state.shares_vision(player, s.owner)))
    })
}

pub(crate) fn has_depot(state: &GameState, player: PlayerId) -> bool {
    has_craft(state, player, SatelliteKind::EnceladusRefuelDepot, true)
}

pub(crate) fn pluto_has(state: &GameState, player: PlayerId, kind: StructureKind) -> bool {
    state.outer_surface(LayerId::Pluto).is_some_and(|surface| {
        surface
            .structures
            .values()
            .any(|s| s.owner == player && s.kind == kind && s.operational())
    })
}

pub(crate) fn pluto_cost_permille(state: &GameState, player: PlayerId) -> i64 {
    let beacon = pluto_has(state, player, StructureKind::KuiperBeacon);
    let relay = has_craft(state, player, SatelliteKind::CharonOpticalRelay, true);
    data::PLUTO_COST_PERMILLE
        - (i64::from(beacon) + i64::from(relay)) * data::PLUTO_LOGISTICS_DISCOUNT
}

fn complete_pillar(
    state: &mut GameState,
    pi: usize,
    pillar: Pillar,
    gain: i64,
    target: i64,
    events: &mut Vec<Event>,
) {
    if gain <= 0 {
        return;
    }
    let turn = state.turn;
    if let Some(p) = state.players.get_mut(pi) {
        let Some(progress) = p
            .astrobiology
            .pillar_progress
            .get_mut(usize::from(pillar.code()))
        else {
            return;
        };
        *progress = progress.saturating_add(gain);
        if *progress >= target && p.astrobiology.unlock_pillar(pillar, turn) {
            events.push(Event::AstrobiologyDiscovery {
                player: p.id,
                pillar,
                tech: pillar.tech(),
            });
        }
    }
}

const INNER_PILLARS: [Pillar; 4] = [
    Pillar::Ceres,
    Pillar::Europa,
    Pillar::Enceladus,
    Pillar::Titan,
];

pub(crate) fn run(
    state: &mut GameState,
    titan_drills: &[usize],
    titan_hubs: &[usize],
    events: &mut Vec<Event>,
) {
    let turn = state.turn;
    for pi in 0..state.players.len() {
        let Some(p) = state.players.get(pi) else {
            continue;
        };
        let id = p.id;
        if p.asi.eliminated {
            continue;
        }
        let probes = state
            .satellites
            .values()
            .filter(|s| {
                s.owner == id
                    && s.kind == SatelliteKind::PlumeSpectrometer
                    && s.arrival_turn <= turn
            })
            .count() as i64;
        let supported = !p.in_shortage;
        let has_pluto_samples = pluto_has(state, id, StructureKind::CryoCalderaTap)
            && pluto_has(state, id, StructureKind::TholinRefinery);
        let titan_research = state.victory_mode == VictoryMode::SolarOdyssey
            && state.titan_colonies.contains_key(&id)
            && !p.titan_in_shortage;
        if supported {
            let asi_pm = crate::asi::science_permille(state, id, Some(LayerId::Moon));
            let enc_gain = probes * data::ENCELADUS_SCIENCE_PER_PROBE * asi_pm / 1000;
            complete_pillar(
                state,
                pi,
                Pillar::Enceladus,
                enc_gain,
                data::ENCELADUS_SCIENCE_TARGET,
                events,
            );
        }
        if titan_research {
            let harvesters = state
                .titan_structures
                .values()
                .filter(|s| {
                    s.owner == id && s.operational() && s.kind == StructureKind::MethaneHarvester
                })
                .count() as i64;
            let raw_gain = titan_drills.get(pi).copied().unwrap_or(0) as i64
                * data::TITAN_SCIENCE_PER_DRILL
                + titan_hubs.get(pi).copied().unwrap_or(0) as i64 * data::TITAN_SCIENCE_PER_HUB
                + harvesters * data::TITAN_SCIENCE_PER_HARVESTER;
            let asi_pm = crate::asi::science_permille(state, id, Some(LayerId::Titan));
            let gain = raw_gain * asi_pm / 1000;
            complete_pillar(
                state,
                pi,
                Pillar::Titan,
                gain,
                data::TITAN_SCIENCE_TARGET,
                events,
            );
        }
        let Some(p) = state.players.get_mut(pi) else {
            continue;
        };
        let Some(surface) = p.outer_surfaces.get_mut(&LayerId::Pluto) else {
            continue;
        };
        if !surface.arrival.is_some_and(|arrival| arrival <= turn) {
            continue;
        }
        let conditions = [
            surface.foothold_streak >= data::PLUTO_FOOTHOLD_TURNS && surface.survived_hazard,
            has_pluto_samples
                && surface.science_total >= data::PLUTO_SCIENCE_TARGET
                && INNER_PILLARS
                    .into_iter()
                    .all(|pillar| p.astrobiology.is_pillar_done(pillar)),
        ];
        if let Some(progress) = p
            .astrobiology
            .pillar_progress
            .get_mut(usize::from(Pillar::Pluto.code()))
        {
            *progress = surface.science_total;
        }
        for (index, (condition, slot)) in conditions
            .into_iter()
            .zip(&mut surface.goal_done)
            .enumerate()
        {
            if condition && slot.is_none() {
                *slot = Some(turn);
                events.push(Event::SurfaceGoalCompleted {
                    layer: LayerId::Pluto,
                    player: id,
                    goal_index: index as u8,
                });
                if index == 1 && p.astrobiology.unlock_pillar(Pillar::Pluto, turn) {
                    events.push(Event::AstrobiologyDiscovery {
                        player: id,
                        pillar: Pillar::Pluto,
                        tech: Pillar::Pluto.tech(),
                    });
                }
            }
        }
    }
    let pluto_research = state
        .players
        .iter()
        .filter_map(|p| p.outer_surfaces.get(&LayerId::Pluto))
        .map(|surface| surface.science_total)
        .fold(0i64, i64::saturating_add);
    if let Some(surface) = state.outer_surface_mut(LayerId::Pluto) {
        surface.global_metric = pluto_research;
    }
    crate::pluto_climate::advance_pluto_cycle(state, events);
}

pub(crate) fn interstellar_ready(state: &GameState, player: PlayerId) -> bool {
    state.outer_winners(LayerId::Pluto).is_empty()
        && state
            .player(player)
            .and_then(|p| p.outer_surfaces.get(&LayerId::Pluto))
            .is_some_and(|p| p.goal_done[..2].iter().all(Option::is_some))
        && pluto_has(state, player, StructureKind::InterstellarDrydock)
        && has_craft(state, player, SatelliteKind::SglPrecursor, false)
}

pub(crate) fn launch(state: &mut GameState, player: PlayerId, events: &mut Vec<Event>) {
    if !interstellar_ready(state, player) {
        return;
    }
    let Some(team) = state.player(player).map(|p| p.team) else {
        return;
    };
    if let Some(surface) = state
        .players
        .iter_mut()
        .find(|p| p.id == player)
        .and_then(|p| p.outer_surfaces.get_mut(&LayerId::Pluto))
    {
        surface.goal_done[2] = Some(state.turn);
    }
    let winners = state
        .players
        .iter()
        .filter(|p| p.team == team)
        .map(|p| p.id)
        .collect();
    state.outer_winners.insert(LayerId::Pluto, winners);
    events.push(Event::SurfaceGoalCompleted {
        layer: LayerId::Pluto,
        player,
        goal_index: 2,
    });
    events.push(Event::InterstellarLaunchWon { player });
    events.push(Event::OuterCampaignWon {
        layer: LayerId::Pluto,
        player,
    });
}

pub(crate) fn arrive(state: &mut GameState, events: &mut Vec<Event>) {
    let Some(surface) = state.outer_surface(LayerId::Pluto) else {
        return;
    };
    let arrivals: Vec<_> = surface
        .map
        .starts()
        .iter()
        .filter(|s| {
            !surface.colonies.contains_key(&s.player)
                && state.player(s.player).is_some_and(|p| {
                    !p.asi.eliminated
                        && p.outer_surfaces
                            .get(&LayerId::Pluto)
                            .is_some_and(|ps| ps.arrival == Some(state.turn))
                })
        })
        .copied()
        .collect();
    for site in arrivals {
        if let Some(surface) = state.outer_surface_mut(LayerId::Pluto) {
            surface.colonies.insert(site.player, site.coord);
        }
        if let Some(p) = state
            .players
            .iter_mut()
            .find(|p| p.id == site.player)
            .and_then(|p| p.outer_surfaces.get_mut(&LayerId::Pluto))
        {
            p.life_stock = p
                .life_stock
                .saturating_add_capped(&data::PLUTO_LANDING_LIFE, rules::STOCK_CAP);
        }
        events.push(Event::OuterArrived {
            layer: LayerId::Pluto,
            player: site.player,
        });
    }
}
