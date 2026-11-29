//! Headless AI-vs-AI games with statistics. Used by tests and by the sim CLI.

use ad2028_core::{
    Event, Game, GameSetup, GoalId, PlayerId, PlayerPhase, PlayerView, SetupError, Submission,
    Superpower,
};

use crate::{decide, AiParams};

/// Result of one seat in a finished game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerOutcome {
    /// Seat.
    pub id: PlayerId,
    /// Superpower played.
    pub superpower: Superpower,
    /// Turn each goal was completed.
    pub goal_turns: [Option<u32>; GoalId::COUNT],
    /// Turn the fourth goal was completed (Phase 1 complete).
    pub finished: Option<u32>,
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
    /// Highest anomaly seen.
    pub anomaly_peak: i64,
    /// Highest disaster level seen.
    pub climate_level_max: u8,
    /// Contested hexes over the game.
    pub hex_contests: u32,
    /// Contested orbital slots over the game.
    pub slot_contests: u32,
    /// Life-support shortage events over the game.
    pub shortages: u32,
    /// Final state hash (determinism checks).
    pub final_hash: u64,
}

/// Plays a game with one AI per seat (`params[i]` for seat `i`, the last entry repeats) until everyone
/// finished Phase 1 or `max_turns` turns passed.
pub fn play_game(
    setup: &GameSetup,
    params: &[AiParams],
    max_turns: u32,
) -> Result<GameOutcome, SetupError> {
    let mut game = Game::new(*setup)?;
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
                orders: 0,
                rejected: 0,
            })
            .collect(),
        pioneers: Vec::new(),
        anomaly_peak: game.state().anomaly(),
        climate_level_max: 0,
        hex_contests: 0,
        slot_contests: 0,
        shortages: 0,
        final_hash: 0,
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
                Event::HexContested { .. } => out.hex_contests += 1,
                Event::SlotContested { .. } => out.slot_contests += 1,
                Event::LifeSupportShortage { .. } => out.shortages += 1,
                _ => {}
            }
        }
        let st = game.state();
        out.anomaly_peak = out.anomaly_peak.max(st.anomaly());
        out.climate_level_max = out.climate_level_max.max(st.climate_level());
        for (o, p) in out.players.iter_mut().zip(st.players()) {
            o.goal_turns = p.goals.done;
            if p.phase == PlayerPhase::Phase1Complete && o.finished.is_none() {
                o.finished = p.goals.done.iter().flatten().max().copied();
            }
        }
        if out.players.iter().all(|o| o.finished.is_some()) {
            break;
        }
    }
    out.pioneers = game.state().pioneers().to_vec();
    out.final_hash = game.state().state_hash();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_lone_ai_reaches_mars_and_establishes_a_foothold() {
        for seed in [2028u64, 7] {
            let mut game = Game::new(GameSetup::standard(seed, 1)).expect("game");
            let par = AiParams::normal(seed);
            let (mut arrived, mut foothold) = (None, None);
            for turn in 0..260u32 {
                let Some(view) = PlayerView::of(game.state(), PlayerId(0)) else {
                    break;
                };
                let subs = [Submission {
                    player: PlayerId(0),
                    orders: decide(&view, &par),
                }];
                let report = game.resolve(&subs).expect("resolve");
                for e in &report.events {
                    match e {
                        Event::MarsArrived { .. } => arrived = arrived.or(Some(turn)),
                        Event::MarsFootholdEstablished { .. } => foothold = foothold.or(Some(turn)),
                        _ => {}
                    }
                }
                if foothold.is_some() {
                    break;
                }
            }
            assert!(
                arrived.is_some(),
                "seed {seed}: the colony ship never arrived"
            );
            assert!(
                foothold.is_some(),
                "seed {seed}: no foothold (arrived {arrived:?})"
            );
        }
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
}
