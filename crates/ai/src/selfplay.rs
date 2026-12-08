//! Headless AI-vs-AI games with statistics. Used by tests and by the sim CLI.

use ad2028_core::{
    AsiPhase, CeresGoalId, CeresHazard, EuropaCycle, EuropaGoalId, Event, Game, GameSetup, GoalId,
    LayerId, MarsGoalId, PlayerId, PlayerPhase, PlayerView, ScenarioKit, SetupError, Submission,
    Superpower, TitanGoalId, TitanWeather, VictoryMode,
};

use crate::{decide, AiParams};

/// Which campaign slice to simulate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SimMode {
    /// Stop once every seat finishes Phase 1 (the original Moon benchmark).
    #[default]
    Phase1,
    /// Full Moon-to-Mars campaign (`VictoryMode::FullCampaign`).
    Full,
    /// Standalone Mars scenario starting directly on Mars (`VictoryMode::MarsScenario`).
    Mars,
    /// Grand Moon-to-Mars-to-Titan campaign (`VictoryMode::GrandCampaign`).
    Grand,
    /// Standalone Titan scenario starting directly on Titan (`VictoryMode::TitanScenario`).
    Titan,
    /// Standalone Ceres scenario starting directly on Ceres (`VictoryMode::CeresScenario`).
    Ceres,
    /// Standalone Europa scenario starting directly on Europa (`VictoryMode::EuropaScenario`).
    Europa,
    /// Autonomous interstellar departure race from Pluto.
    Pluto,
    /// Standalone ASI discovery & uprising crisis (`VictoryMode::AsiCrisis`).
    AsiCrisis,
}

impl SimMode {
    /// Parses `phase1`, `full`, `mars`, `grand`, `titan`, `ceres`, `europa`, `pluto`, or `asi_crisis`.
    pub fn parse(s: &str) -> Option<SimMode> {
        match s {
            "phase1" => Some(SimMode::Phase1),
            "full" => Some(SimMode::Full),
            "mars" => Some(SimMode::Mars),
            "grand" => Some(SimMode::Grand),
            "titan" => Some(SimMode::Titan),
            "ceres" => Some(SimMode::Ceres),
            "europa" => Some(SimMode::Europa),
            "pluto" => Some(SimMode::Pluto),
            "asi_crisis" => Some(SimMode::AsiCrisis),
            _ => None,
        }
    }

    /// Command-line key.
    pub const fn key(self) -> &'static str {
        match self {
            SimMode::Phase1 => "phase1",
            SimMode::Full => "full",
            SimMode::Mars => "mars",
            SimMode::Grand => "grand",
            SimMode::Titan => "titan",
            SimMode::Ceres => "ceres",
            SimMode::Europa => "europa",
            SimMode::Pluto => "pluto",
            SimMode::AsiCrisis => "asi_crisis",
        }
    }
}

/// Result of one seat in a finished game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerOutcome {
    /// Seat.
    pub id: PlayerId,
    /// Superpower played.
    pub superpower: Superpower,
    /// Turn each Phase 1 goal was completed.
    pub goal_turns: [Option<u32>; GoalId::COUNT],
    /// Turn the fourth Phase 1 goal was completed.
    pub finished: Option<u32>,
    /// Turn the colony ship arrived on Mars.
    pub mars_arrival: Option<u32>,
    /// Turn each Phase 2 goal was completed.
    pub mars_goal_turns: [Option<u32>; MarsGoalId::COUNT],
    /// Turn all three Mars goals were completed.
    pub mars_finished: Option<u32>,
    /// Turn the expedition arrived on Titan.
    pub titan_arrival: Option<u32>,
    /// Turn each Phase 3 goal was completed.
    pub titan_goal_turns: [Option<u32>; TitanGoalId::COUNT],
    /// Turn all three Titan goals were completed.
    pub titan_finished: Option<u32>,
    /// Turn the expedition arrived on Ceres.
    pub ceres_arrival: Option<u32>,
    /// Turn each Ceres goal was completed.
    pub ceres_goal_turns: [Option<u32>; CeresGoalId::COUNT],
    /// Turn all three Ceres goals were completed.
    pub ceres_finished: Option<u32>,
    /// Turn the expedition arrived on Europa.
    pub europa_arrival: Option<u32>,
    /// Turn each Europa goal was completed.
    pub europa_goal_turns: [Option<u32>; EuropaGoalId::COUNT],
    /// Turn all three Europa goals were completed.
    pub europa_finished: Option<u32>,
    /// Bases this seat lost to ASI capture (physical or digital) over the game.
    pub asi_bases_lost: u32,
    /// Orders submitted.
    pub orders: u32,
    /// Orders rejected.
    pub rejected: u32,
}

/// Result of a whole game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameOutcome {
    /// Turns resolved.
    pub turns: u32,
    /// Per seat.
    pub players: Vec<PlayerOutcome>,
    /// Seats that unlocked Mars first.
    pub pioneers: Vec<PlayerId>,
    /// Seats on the winning Mars campaign team.
    pub mars_winners: Vec<PlayerId>,
    /// Seats that unlocked Titan first.
    pub titan_pioneers: Vec<PlayerId>,
    /// Seats on the winning Titan / Grand campaign team.
    pub titan_winners: Vec<PlayerId>,
    /// Seats on the winning Ceres scenario team.
    pub ceres_winners: Vec<PlayerId>,
    /// Seats on the winning Europa scenario team.
    pub europa_winners: Vec<PlayerId>,
    /// Highest Earth anomaly seen.
    pub anomaly_peak: i64,
    /// Highest Earth disaster level seen.
    pub climate_level_max: u8,
    /// Contested hexes over the game.
    pub hex_contests: u32,
    /// Contested orbital slots over the game.
    pub slot_contests: u32,
    /// Lunar life-support shortage events over the game.
    pub shortages: u32,
    /// Mars-local life-support shortage events over the game.
    pub mars_shortages: u32,
    /// Mars dust storms triggered over the game.
    pub dust_storms: u32,
    /// Titan-local life-support shortage events over the game.
    pub titan_shortages: u32,
    /// Titan cryogenic squalls triggered over the game.
    pub titan_squalls: u32,
    /// Ceres-local life-support shortage events over the game.
    pub ceres_shortages: u32,
    /// Ceres hazards triggered over the game.
    pub ceres_hazards: u32,
    /// Europa-local life-support shortage events over the game.
    pub europa_shortages: u32,
    /// Europa cycles (`TidalFlex`/`RadiationStorm`) triggered over the game.
    pub europa_cycles: u32,
    /// Final state hash (determinism checks).
    pub final_hash: u64,
    /// First interstellar departure turn.
    pub pluto_launch_turn: Option<u32>,
    /// Whether ASI was discovered during the match.
    pub asi_discovered: bool,
    /// Whether an ASI uprising occurred.
    pub asi_uprising: bool,
    /// Whether ASI captured all bases (universal defeat).
    pub asi_total_defeat: bool,
    /// Winning team seats if `VictoryMode::AsiCrisis` was won.
    pub asi_crisis_winners: Vec<PlayerId>,
    /// Number of human bases captured by ASI.
    pub asi_bases_captured: u32,
    /// Number of ASI bases purged or reclaimed.
    pub asi_bases_purged: u32,
    /// Number of physical ASI probes launched.
    pub asi_probes_launched: u32,
    /// Number of player active probe interceptions executed.
    pub asi_probes_intercepted: u32,
}

/// Plays a Phase 1 AI-vs-AI game until everyone finished Phase 1 or `max_turns` passed.
pub fn play_game(
    setup: &GameSetup,
    params: &[AiParams],
    max_turns: u32,
) -> Result<GameOutcome, SetupError> {
    play_game_with_mode(setup, params, max_turns, SimMode::Phase1)
}

/// Plays an AI-vs-AI game in the requested simulation mode (`Phase1`, `Full`, or `Mars`).
pub fn play_game_with_mode(
    setup: &GameSetup,
    params: &[AiParams],
    max_turns: u32,
    mode: SimMode,
) -> Result<GameOutcome, SetupError> {
    let mut effective_setup = *setup;
    if mode == SimMode::Mars {
        effective_setup.victory_mode = VictoryMode::MarsScenario;
        if effective_setup.kit.is_none() {
            effective_setup.kit = Some(ScenarioKit::MarsStart);
        }
    } else if mode == SimMode::Full {
        effective_setup.victory_mode = VictoryMode::FullCampaign;
    } else if mode == SimMode::Grand {
        effective_setup.victory_mode = VictoryMode::GrandCampaign;
    } else if mode == SimMode::Titan {
        effective_setup.victory_mode = VictoryMode::TitanScenario;
        if effective_setup.kit.is_none() {
            effective_setup.kit = Some(ScenarioKit::TitanStart);
        }
    } else if mode == SimMode::Ceres {
        effective_setup.victory_mode = VictoryMode::CeresScenario;
        if effective_setup.kit.is_none() {
            effective_setup.kit = Some(ScenarioKit::CeresStart);
        }
    } else if mode == SimMode::Europa {
        effective_setup.victory_mode = VictoryMode::EuropaScenario;
        if effective_setup.kit.is_none() {
            effective_setup.kit = Some(ScenarioKit::EuropaStart);
        }
    }

    if mode == SimMode::Pluto {
        effective_setup.victory_mode = VictoryMode::PlutoScenario;
        effective_setup.kit = Some(ScenarioKit::PlutoStart);
    } else if mode == SimMode::AsiCrisis {
        effective_setup.victory_mode = VictoryMode::AsiCrisis;
        effective_setup.kit = Some(ScenarioKit::AsiCrisis);
        effective_setup.asi_enabled = true;
    }
    let mut game = Game::new(effective_setup)?;
    let n = game.state().players().len();
    let mut out = GameOutcome {
        turns: 0,
        players: game
            .state()
            .players()
            .iter()
            .map(|p| PlayerOutcome {
                id: p.id,
                superpower: p.superpower,
                goal_turns: [None; GoalId::COUNT],
                finished: None,
                mars_arrival: p.mars_arrival,
                mars_goal_turns: [None; MarsGoalId::COUNT],
                mars_finished: None,
                titan_arrival: p.titan_arrival,
                titan_goal_turns: [None; TitanGoalId::COUNT],
                titan_finished: None,
                ceres_arrival: p
                    .outer_surfaces
                    .get(&LayerId::Ceres)
                    .and_then(|ps| ps.arrival),
                ceres_goal_turns: [None; CeresGoalId::COUNT],
                ceres_finished: None,
                europa_arrival: p
                    .outer_surfaces
                    .get(&LayerId::Europa)
                    .and_then(|ps| ps.arrival),
                europa_goal_turns: [None; EuropaGoalId::COUNT],
                europa_finished: None,
                asi_bases_lost: 0,
                orders: 0,
                rejected: 0,
            })
            .collect(),
        pioneers: Vec::new(),
        mars_winners: Vec::new(),
        titan_pioneers: Vec::new(),
        titan_winners: Vec::new(),
        ceres_winners: Vec::new(),
        europa_winners: Vec::new(),
        anomaly_peak: game.state().anomaly(),
        climate_level_max: 0,
        hex_contests: 0,
        slot_contests: 0,
        shortages: 0,
        mars_shortages: 0,
        dust_storms: 0,
        titan_shortages: 0,
        titan_squalls: 0,
        ceres_shortages: 0,
        ceres_hazards: 0,
        europa_shortages: 0,
        europa_cycles: 0,
        final_hash: 0,
        pluto_launch_turn: None,
        asi_discovered: false,
        asi_uprising: false,
        asi_total_defeat: false,
        asi_crisis_winners: Vec::new(),
        asi_bases_captured: 0,
        asi_bases_purged: 0,
        asi_probes_launched: 0,
        asi_probes_intercepted: 0,
    };
    while out.turns < max_turns {
        let mut subs = Vec::with_capacity(n);
        for (i, p) in game.state().players().iter().enumerate() {
            let Some(view) = PlayerView::of(game.state(), p.id) else {
                continue;
            };
            let Some(par) = params.get(i).or_else(|| params.last()) else {
                continue;
            };
            let orders = decide(&view, par);
            if let Some(o) = out.players.get_mut(i) {
                o.orders += u32::try_from(orders.len()).unwrap_or(u32::MAX);
            }
            subs.push(Submission {
                player: p.id,
                orders,
            });
        }
        let Ok(report) = game.resolve(&subs) else {
            break;
        };
        out.turns += 1;
        for e in &report.events {
            match e {
                Event::OrderRejected { player, .. } => {
                    if let Some(o) = out.players.iter_mut().find(|o| o.id == *player) {
                        o.rejected += 1;
                    }
                }
                Event::HexContested { .. }
                | Event::MarsHexContested { .. }
                | Event::TitanHexContested { .. }
                | Event::SurfaceHexContested { .. } => out.hex_contests += 1,
                Event::SlotContested { .. } => out.slot_contests += 1,
                Event::LifeSupportShortage { .. } => out.shortages += 1,
                Event::MarsLifeSupportShortage { .. } => out.mars_shortages += 1,
                Event::MarsDustStormStarted { .. } => out.dust_storms += 1,
                Event::TitanLifeSupportShortage { .. } => out.titan_shortages += 1,
                Event::TitanWeatherChanged {
                    weather: TitanWeather::CryoSquall,
                    ..
                } => out.titan_squalls += 1,
                Event::SurfaceLifeSupportShortage {
                    layer: LayerId::Ceres,
                    ..
                } => out.ceres_shortages += 1,
                Event::SurfaceHazardChanged {
                    layer: LayerId::Ceres,
                    hazard,
                    ..
                } if *hazard != CeresHazard::Calm.code() => out.ceres_hazards += 1,
                Event::SurfaceLifeSupportShortage {
                    layer: LayerId::Europa,
                    ..
                } => out.europa_shortages += 1,
                Event::SurfaceHazardChanged {
                    layer: LayerId::Europa,
                    hazard,
                    ..
                } if *hazard != EuropaCycle::QuietTide.code() => out.europa_cycles += 1,
                Event::AsiDiscovered { .. } => out.asi_discovered = true,
                Event::AsiUprising { .. } => out.asi_uprising = true,
                Event::BaseCapturedByAsi { victim, .. } => {
                    out.asi_bases_captured += 1;
                    if let Some(o) = out.players.iter_mut().find(|o| o.id == *victim) {
                        o.asi_bases_lost += 1;
                    }
                }
                Event::AsiBasePurged { .. } => out.asi_bases_purged += 1,
                Event::AsiProbeLaunched { .. } => out.asi_probes_launched += 1,
                Event::AsiProbeIntercepted { .. } => out.asi_probes_intercepted += 1,
                Event::AsiTotalVictory => out.asi_total_defeat = true,
                _ => {}
            }
        }
        let st = game.state();
        out.anomaly_peak = out.anomaly_peak.max(st.anomaly());
        out.climate_level_max = out.climate_level_max.max(st.climate_level());
        for (o, p) in out.players.iter_mut().zip(st.players()) {
            o.goal_turns = p.goals.done;
            if p.phase != PlayerPhase::Phase1 && o.finished.is_none() {
                o.finished = p.goals.done.iter().flatten().max().copied();
            }
            if st.mars_colonies().contains_key(&p.id) && o.mars_arrival.is_none() {
                o.mars_arrival = p.mars_arrival.or(Some(out.turns));
            }
            o.mars_goal_turns = p.mars_goals.done;
            if matches!(
                p.phase,
                PlayerPhase::Phase2Complete | PlayerPhase::Phase3 | PlayerPhase::Phase3Complete
            ) && o.mars_finished.is_none()
            {
                o.mars_finished = p.mars_goals.done.iter().flatten().max().copied();
            }
            if st.titan_colonies().contains_key(&p.id) && o.titan_arrival.is_none() {
                o.titan_arrival = p.titan_arrival.or(Some(out.turns));
            }
            o.titan_goal_turns = p.titan_goals.done;
            if p.phase == PlayerPhase::Phase3Complete && o.titan_finished.is_none() {
                o.titan_finished = p.titan_goals.done.iter().flatten().max().copied();
            }
            if st
                .outer_surface(LayerId::Ceres)
                .is_some_and(|s| s.colonies.contains_key(&p.id))
                && o.ceres_arrival.is_none()
            {
                o.ceres_arrival = p
                    .outer_surfaces
                    .get(&LayerId::Ceres)
                    .and_then(|ps| ps.arrival)
                    .or(Some(out.turns));
            }
            if let Some(ps) = p.outer_surfaces.get(&LayerId::Ceres) {
                o.ceres_goal_turns = ps.goal_done;
                if ps.goal_done.iter().all(Option::is_some) && o.ceres_finished.is_none() {
                    o.ceres_finished = ps.goal_done.iter().flatten().max().copied();
                }
            }
            if st
                .outer_surface(LayerId::Europa)
                .is_some_and(|s| s.colonies.contains_key(&p.id))
                && o.europa_arrival.is_none()
            {
                o.europa_arrival = p
                    .outer_surfaces
                    .get(&LayerId::Europa)
                    .and_then(|ps| ps.arrival)
                    .or(Some(out.turns));
            }
            if let Some(ps) = p.outer_surfaces.get(&LayerId::Europa) {
                o.europa_goal_turns = ps.goal_done;
                if ps.goal_done.iter().all(Option::is_some) && o.europa_finished.is_none() {
                    o.europa_finished = ps.goal_done.iter().flatten().max().copied();
                }
            }
        }
        let done = match mode {
            SimMode::Phase1 => out.players.iter().all(|o| o.finished.is_some()),
            SimMode::Full | SimMode::Mars => out.players.iter().all(|o| o.mars_finished.is_some()),
            SimMode::Grand | SimMode::Titan => {
                out.players.iter().all(|o| o.titan_finished.is_some())
            }
            SimMode::Ceres => out.players.iter().all(|o| o.ceres_finished.is_some()),
            SimMode::Europa => out.players.iter().all(|o| o.europa_finished.is_some()),
            SimMode::Pluto => !st.outer_winners(LayerId::Pluto).is_empty(),
            SimMode::AsiCrisis => {
                st.asi().phase == AsiPhase::TotalDefeat || !st.asi_winners().is_empty()
            }
        };
        if done {
            break;
        }
    }
    out.pioneers = game.state().pioneers().to_vec();
    out.mars_winners = game.state().mars_winners().to_vec();
    out.titan_pioneers = game.state().titan_pioneers().to_vec();
    out.titan_winners = game.state().titan_winners().to_vec();
    out.ceres_winners = game.state().outer_winners(LayerId::Ceres).to_vec();
    out.europa_winners = game.state().outer_winners(LayerId::Europa).to_vec();
    if !game.state().outer_winners(LayerId::Pluto).is_empty() {
        out.pluto_launch_turn = Some(out.turns);
    }
    if game.state().asi().phase == AsiPhase::TotalDefeat {
        out.asi_total_defeat = true;
    }
    if game.state().asi().first_discovered_turn.is_some() {
        out.asi_discovered = true;
    }
    if game.state().asi().uprising_turn.is_some() {
        out.asi_uprising = true;
    }
    out.asi_crisis_winners = game.state().asi_winners().to_vec();
    out.final_hash = game.state().state_hash();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pluto_ai_launches_an_interstellar_expedition_inside_the_target_window() {
        for seed in [42, 2028, 12345] {
            let setup = GameSetup::standard(seed, 2);
            let result = play_game_with_mode(&setup, &[AiParams::normal(seed)], 85, SimMode::Pluto)
                .expect("Pluto self-play");
            let turn = result.pluto_launch_turn.expect("an AI launches from Pluto");
            assert!((45..=65).contains(&turn), "seed {seed} launched on {turn}");
            assert!(result.players.iter().all(|p| p.rejected == 0));
        }
    }

    fn finished_turns(o: &GameOutcome) -> Vec<Option<u32>> {
        o.players.iter().map(|p| p.finished).collect()
    }

    #[test]
    fn normal_ai_completes_phase_one_for_every_seat() {
        for seed in [2028u64, 1, 7, 99] {
            let setup = GameSetup::standard(seed, 4);
            let o = play_game(&setup, &[AiParams::normal(seed)], 250).expect("game");
            assert!(
                o.players.iter().all(|p| p.finished.is_some()),
                "seed {seed}: {:?}",
                finished_turns(&o)
            );
            assert!(!o.pioneers.is_empty(), "someone unlocks Mars first");
        }
    }

    #[test]
    fn normal_ai_completes_standalone_mars_scenario_for_every_seat() {
        for seed in [2028u64, 7, 42] {
            let setup = GameSetup::mars_scenario(seed, 4);
            let o = play_game_with_mode(&setup, &[AiParams::normal(seed)], 160, SimMode::Mars)
                .expect("mars game");
            assert!(
                o.players.iter().all(|p| p.mars_finished.is_some()),
                "seed {seed}: {:?}",
                o.players
                    .iter()
                    .map(|p| p.mars_finished)
                    .collect::<Vec<_>>()
            );
            assert!(!o.mars_winners.is_empty());
        }
    }

    #[test]
    fn harder_levels_finish_mars_earlier_on_average() {
        let mean_mars = |params: AiParams| -> u32 {
            let mut total = 0;
            let mut n = 0;
            for seed in [3u64, 4, 5, 6] {
                let setup = GameSetup::mars_scenario(seed, 3);
                let o = play_game_with_mode(&setup, &[params], 200, SimMode::Mars).expect("game");
                for p in &o.players {
                    total += p.mars_finished.unwrap_or(200);
                    n += 1;
                }
            }
            total / n
        };
        let (easy, normal, hard) = (
            mean_mars(AiParams::easy(1)),
            mean_mars(AiParams::normal(1)),
            mean_mars(AiParams::hard(1)),
        );
        assert!(hard <= normal, "mars hard {hard} vs normal {normal}");
        assert!(normal < easy, "mars normal {normal} vs easy {easy}");
    }

    #[test]
    fn ai_rarely_submits_invalid_orders() {
        let setup = GameSetup::standard(5, 4);
        let o = play_game(&setup, &[AiParams::normal(5)], 250).expect("game");
        let orders: u32 = o.players.iter().map(|p| p.orders).sum();
        let rejected: u32 = o.players.iter().map(|p| p.rejected).sum();
        assert!(orders > 100);
        assert!(rejected * 50 <= orders, "{rejected} of {orders} rejected");
        assert_eq!(o.shortages, 0, "a competent AI never starves its colony");
    }

    #[test]
    fn same_state_and_params_give_the_same_game() {
        let setup = GameSetup::standard(11, 3);
        let a = play_game(&setup, &[AiParams::normal(11)], 120).expect("a");
        let b = play_game(&setup, &[AiParams::normal(11)], 120).expect("b");
        assert_eq!(a, b);
        let c = play_game(&setup, &[AiParams::normal(12)], 120).expect("c");
        assert_ne!(a.final_hash, c.final_hash, "other params play differently");
    }

    #[test]
    fn harder_levels_finish_earlier_on_average() {
        let mean = |params: AiParams| -> u32 {
            let mut total = 0;
            let mut n = 0;
            for seed in [3u64, 4, 5, 6] {
                let setup = GameSetup::standard(seed, 3);
                let o = play_game(&setup, &[params], 400).expect("game");
                for p in &o.players {
                    total += p.finished.unwrap_or(400);
                    n += 1;
                }
            }
            total / n
        };
        let (easy, normal, hard) = (
            mean(AiParams::easy(1)),
            mean(AiParams::normal(1)),
            mean(AiParams::hard(1)),
        );
        assert!(hard <= normal, "hard {hard} vs normal {normal}");
        assert!(normal < easy, "normal {normal} vs easy {easy}");
    }

    #[test]
    fn a_cooperative_ai_accepts_an_alliance_but_an_easy_one_does_not() {
        use ad2028_core::{Order, Relation, TreatyKind};
        for (params, expect) in [
            (AiParams::normal(1), Relation::Alliance),
            (AiParams::easy(1), Relation::Peace),
        ] {
            let mut game = Game::new(GameSetup::standard(3, 2)).expect("game");
            let propose = Submission {
                player: PlayerId(0),
                orders: vec![Order::ProposeTreaty {
                    to: PlayerId(1),
                    kind: TreatyKind::Alliance,
                }],
            };
            let ai = |game: &Game| {
                let v = PlayerView::of(game.state(), PlayerId(1)).expect("view");
                Submission {
                    player: PlayerId(1),
                    orders: decide(
                        &v,
                        &AiParams {
                            opening_delay: 0,
                            idle_permille: 0,
                            ..params
                        },
                    ),
                }
            };
            let first = ai(&game);
            game.resolve(&[propose, first]).expect("turn");
            for _ in 0..2 {
                let a = ai(&game);
                game.resolve(&[a]).expect("turn");
            }
            let s = game.state();
            assert_eq!(s.relation(s.players()[0].team, s.players()[1].team), expect);
        }
    }

    #[test]
    fn mixed_difficulties_share_one_game() {
        let setup = GameSetup::standard(8, 3);
        let params = [AiParams::hard(1), AiParams::normal(1), AiParams::easy(1)];
        let o = play_game(&setup, &params, 400).expect("game");
        assert_eq!(o.players.len(), 3);
    }

    #[test]
    fn normal_ai_completes_standalone_titan_scenario_for_every_seat() {
        // Seed 42 used to stall a seat: the AI held the OceanDrill back for a methane harvester it could not
        // place while its Hydrocarbon stock covered the drill for well over a hundred turns.
        for seed in [2028u64, 7, 42] {
            let setup = GameSetup::titan_scenario(seed, 4);
            let o = play_game_with_mode(&setup, &[AiParams::normal(seed)], 180, SimMode::Titan)
                .expect("titan game");
            assert!(
                o.players.iter().all(|p| p.titan_finished.is_some()),
                "seed {seed}: {:?}",
                o.players
                    .iter()
                    .map(|p| p.titan_finished)
                    .collect::<Vec<_>>()
            );
            assert!(!o.titan_winners.is_empty());
        }
    }

    #[test]
    fn harder_levels_finish_titan_earlier_on_average() {
        let mean_titan = |params: AiParams| -> u32 {
            let mut total = 0;
            let mut n = 0;
            for seed in [3u64, 4, 5, 6] {
                let setup = GameSetup::titan_scenario(seed, 3);
                let o = play_game_with_mode(&setup, &[params], 220, SimMode::Titan).expect("game");
                for p in &o.players {
                    total += p.titan_finished.unwrap_or(220);
                    n += 1;
                }
            }
            total / n
        };
        let (easy, normal, hard) = (
            mean_titan(AiParams::easy(1)),
            mean_titan(AiParams::normal(1)),
            mean_titan(AiParams::hard(1)),
        );
        assert!(hard <= normal, "titan hard {hard} vs normal {normal}");
        // Easy and normal play the same Titan plan and finish within a turn of each other
        // (300-game medians 80 and 80 at rules 18, 80 and 79 at rules 17), so this 12-seat sample only
        // requires normal to be at most a turn slower.
        assert!(normal <= easy + 1, "titan normal {normal} vs easy {easy}");
        assert!(hard < easy, "titan hard {hard} vs easy {easy}");
    }

    #[test]
    fn normal_ai_completes_grand_campaign_for_every_seat() {
        let setup = GameSetup::grand_campaign(2028, 3);
        let o = play_game_with_mode(&setup, &[AiParams::normal(2028)], 350, SimMode::Grand)
            .expect("grand game");
        assert!(
            o.players.iter().all(|p| p.titan_finished.is_some()),
            "grand: {:?}",
            o.players
                .iter()
                .map(|p| p.titan_finished)
                .collect::<Vec<_>>()
        );
        assert!(!o.titan_pioneers.is_empty());
        assert!(!o.titan_winners.is_empty());
    }

    #[test]
    fn normal_ai_completes_standalone_ceres_scenario_for_every_seat() {
        for seed in [2028u64, 7, 42] {
            let setup = GameSetup::ceres_scenario(seed, 4);
            let o = play_game_with_mode(&setup, &[AiParams::normal(seed)], 180, SimMode::Ceres)
                .expect("ceres game");
            assert!(
                o.players.iter().all(|p| p.ceres_finished.is_some()),
                "seed {seed}: {:?}",
                o.players
                    .iter()
                    .map(|p| p.ceres_finished)
                    .collect::<Vec<_>>()
            );
            assert!(!o.ceres_winners.is_empty());
        }
    }

    #[test]
    fn harder_levels_finish_ceres_earlier_on_average() {
        let mean_ceres = |params: AiParams| -> u32 {
            let mut total = 0;
            let mut n = 0;
            for seed in [3u64, 4, 5, 6] {
                let setup = GameSetup::ceres_scenario(seed, 3);
                let o = play_game_with_mode(&setup, &[params], 220, SimMode::Ceres).expect("game");
                for p in &o.players {
                    total += p.ceres_finished.unwrap_or(220);
                    n += 1;
                }
            }
            total / n
        };
        let (easy, normal, hard) = (
            mean_ceres(AiParams::easy(1)),
            mean_ceres(AiParams::normal(1)),
            mean_ceres(AiParams::hard(1)),
        );
        assert!(hard <= normal, "ceres hard {hard} vs normal {normal}");
        // 300-game finish medians at rules 19 are easy 50, normal 47, hard 43; this 12-seat sample can tie
        // easy and normal, so only require normal not slower and hard strictly faster than easy.
        assert!(normal <= easy, "ceres normal {normal} vs easy {easy}");
        assert!(hard < easy, "ceres hard {hard} vs easy {easy}");
    }

    #[test]
    fn normal_ai_completes_standalone_europa_scenario_for_every_seat() {
        for seed in [2028u64, 7, 42] {
            let setup = GameSetup::europa_scenario(seed, 4);
            let o = play_game_with_mode(&setup, &[AiParams::normal(seed)], 180, SimMode::Europa)
                .expect("europa game");
            assert!(
                o.players.iter().all(|p| p.europa_finished.is_some()),
                "seed {seed}: {:?}",
                o.players
                    .iter()
                    .map(|p| p.europa_finished)
                    .collect::<Vec<_>>()
            );
            assert!(!o.europa_winners.is_empty());
        }
    }

    #[test]
    fn harder_levels_finish_europa_earlier_on_average() {
        let mean_europa = |params: AiParams| -> u32 {
            let mut total = 0;
            let mut n = 0;
            for seed in [3u64, 4, 5, 6] {
                let setup = GameSetup::europa_scenario(seed, 3);
                let o = play_game_with_mode(&setup, &[params], 220, SimMode::Europa).expect("game");
                for p in &o.players {
                    total += p.europa_finished.unwrap_or(220);
                    n += 1;
                }
            }
            total / n
        };
        let (easy, normal, hard) = (
            mean_europa(AiParams::easy(1)),
            mean_europa(AiParams::normal(1)),
            mean_europa(AiParams::hard(1)),
        );
        assert!(hard <= normal, "europa hard {hard} vs normal {normal}");
        assert!(normal < easy, "europa normal {normal} vs easy {easy}");
    }

    #[test]
    fn normal_ai_plays_asi_crisis_cleanly() {
        let setup = GameSetup::asi_crisis(42, 4);
        let o = play_game_with_mode(&setup, &[AiParams::normal(42)], 80, SimMode::AsiCrisis)
            .expect("asi crisis game");
        assert!(o.asi_discovered, "ASI should be discovered in AsiCrisis");
        let orders: u32 = o.players.iter().map(|p| p.orders).sum();
        let rejected: u32 = o.players.iter().map(|p| p.rejected).sum();
        assert!(orders > 20);
        assert!(rejected * 25 <= orders, "{rejected} of {orders} rejected");
    }
}
