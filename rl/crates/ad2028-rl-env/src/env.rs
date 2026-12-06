//! Single-episode RL environment for A.D. 2028 Phase 1 (2 players).

use ad2028_ai::{decide, AiParams};
use ad2028_core::data::buildings::BUILDABLE;
use ad2028_core::data::mapgen::DEFAULT_RADIUS;
use ad2028_core::data::rules;
use ad2028_core::{
    AsiPhase, Event, Game, GameSetup, GoalId, HexCoord, Order, PlayerId, PlayerPhase, PlayerView,
    RejectReason, ResourceKind, SetupError, Submission, Superpower, VictoryMode,
};

use crate::actions::{decode_action_for_view, AgentAction, NUM_BUILD_KINDS};
use crate::obs::{write_map_obs, write_scalar_obs};
use crate::plan::TurnPlan;

/// Opponent difficulty preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpponentDifficulty {
    Easy,
    Normal,
    Hard,
}

impl OpponentDifficulty {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "easy" => Some(Self::Easy),
            "normal" => Some(Self::Normal),
            "hard" => Some(Self::Hard),
            _ => None,
        }
    }

    pub fn params(self, seed: u64) -> AiParams {
        match self {
            Self::Easy => AiParams::easy(seed),
            Self::Normal => AiParams::normal(seed),
            Self::Hard => AiParams::hard(seed),
        }
    }
}

/// Reward mode: absolute (finish as early as possible) or relative (beat opponent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewardMode {
    Absolute,
    Relative,
}

impl RewardMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "absolute" => Some(Self::Absolute),
            "relative" => Some(Self::Relative),
            _ => None,
        }
    }
}

/// Reward weights and shaping parameters.
#[derive(Clone, Copy, Debug)]
pub struct RewardConfig {
    pub mode: RewardMode,
    /// Terminal bonus on Phase 1 completion, scaled by `1 + (T_max - turn) / T_max`.
    pub r_done: f32,
    /// Bonus the first time each of the 4 Phase 1 goals completes.
    pub r_goal: f32,
    /// Per-turn time penalty (applied ONLY on `END_TURN`, typically negative, e.g. `-0.01`).
    pub r_turn: f32,
    /// Extra bonus in `Relative` mode for finishing strictly before the opponent (`+r_win/2` on tie).
    pub r_win: f32,
    /// Optional shaping weights (0.0 in headline runs, decayed externally over training).
    pub shape_minerals: f32,
    pub shape_shade: f32,
    pub shape_streak: f32,
}

impl Default for RewardConfig {
    fn default() -> Self {
        Self {
            mode: RewardMode::Absolute,
            r_done: 10.0,
            r_goal: 1.0,
            r_turn: -0.01,
            r_win: 5.0,
            shape_minerals: 0.0,
            shape_shade: 0.0,
            shape_streak: 0.0,
        }
    }
}

/// Static configuration of an environment instance.
#[derive(Clone, Copy, Debug)]
pub struct EnvConfig {
    pub radius: u32,
    pub max_turns: u32,
    pub agent_superpower: Superpower,
    pub opponent_superpower: Superpower,
    pub opponent_difficulty: OpponentDifficulty,
    pub reward: RewardConfig,
    /// If true in `Relative` mode, stop as soon as either player finishes Phase 1;
    /// if false, continue until seat 0 finishes (useful for evaluation finish-turn stats).
    pub stop_on_opponent_finish: bool,
    /// Scripted AI used as the demonstrator for [`SingleEnv::expert_action`] (behaviour cloning).
    pub expert_difficulty: OpponentDifficulty,
    /// Enable the opt-in ASI discovery & uprising mechanic (also forced on when `asi_crisis` is true).
    pub asi_enabled: bool,
    /// Use the standalone `VictoryMode::AsiCrisis` scenario instead of `Phase1Only`.
    pub asi_crisis: bool,
}

impl Default for EnvConfig {
    fn default() -> Self {
        Self {
            radius: DEFAULT_RADIUS,
            max_turns: 300,
            agent_superpower: Superpower::Usa,
            opponent_superpower: Superpower::Usa,
            opponent_difficulty: OpponentDifficulty::Easy,
            reward: RewardConfig::default(),
            stop_on_opponent_finish: false,
            expert_difficulty: OpponentDifficulty::Hard,
            asi_enabled: false,
            asi_crisis: false,
        }
    }
}

/// Rich per-episode statistics for evaluation and diagnostics.
#[derive(Clone, Debug, Default)]
pub struct EpisodeStats {
    pub seed: u64,
    pub map_resamples: u32,
    pub turns: u32,
    pub agent_steps: u32,
    pub agent_finished: Option<u32>,
    pub opponent_finished: Option<u32>,
    pub won: bool,
    pub tied: bool,
    pub goal_turns: [Option<u32>; GoalId::COUNT],
    pub validation_rejections: u32,
    pub conflict_rejections: u32,
    pub orders_build: u32,
    pub orders_demolish: u32,
    pub orders_launch: u32,
    pub orders_cargo: u32,
    pub orders_asi_defense: u32,
    pub orders_asi_strike: u32,
    pub builds_by_kind: [u32; NUM_BUILD_KINDS],
    pub shortages: u32,
    pub anomaly_peak: i64,
    pub climate_level_max: u8,
    pub asi_discovered: bool,
    pub asi_uprising: bool,
    pub asi_total_defeat: bool,
    pub asi_eliminated: bool,
    pub asi_bases_purged: u32,
    pub asi_probes_intercepted: u32,
    pub asi_crisis_won: bool,
    pub final_hash: u64,
}

/// Result of one agent step.
#[derive(Clone, Debug)]
pub struct StepOutcome {
    pub reward: f32,
    pub terminated: bool,
    pub truncated: bool,
    /// True iff this step ended the turn and called `resolve_turn`.
    pub turn_ended: bool,
    /// Populated when `terminated || truncated`.
    pub episode_stats: Option<EpisodeStats>,
}

/// Single Phase 1 2-player RL environment.
pub struct SingleEnv {
    cfg: EnvConfig,
    game: Game,
    view: PlayerView,
    coords: Vec<HexCoord>,
    plan: TurnPlan,
    stats: EpisodeStats,
    prev_goals_done: [bool; GoalId::COUNT],
    prev_minerals: i64,
    prev_shade: i64,
    prev_streak: u32,
    opponent_params: AiParams,
    /// Seat-0 scripted demonstrator and its orders for the current turn (`(turn, orders)`).
    expert_params: AiParams,
    expert_cache: Option<(u32, Vec<Order>)>,
    done: bool,
}

/// Seed salt for the seat-0 demonstrator (same as the RL.2 parity check).
const EXPERT_SEED_SALT: u64 = 0x1234_5678;

impl SingleEnv {
    /// Creates and resets a new environment on `seed`.
    pub fn new(cfg: EnvConfig, seed: u64) -> Result<Self, SetupError> {
        let (game, used_seed, resamples) = build_game(&cfg, seed)?;
        let view =
            PlayerView::of(game.state(), PlayerId(0)).expect("seat 0 must exist in 2-player game");
        let coords = view.coords();
        let plan = TurnPlan::from_view(&view);
        let prev_minerals = view.own.stock.get(ResourceKind::Minerals);
        let prev_shade = view.own.shade;
        let prev_streak =
            u32::from(view.own.goals.closed_loop_streak) + u32::from(view.own.goals.shield_streak);
        let mut stats = EpisodeStats {
            seed: used_seed,
            map_resamples: resamples,
            anomaly_peak: game.state().anomaly(),
            climate_level_max: game.state().climate_level(),
            ..EpisodeStats::default()
        };
        stats.final_hash = game.state().state_hash();

        Ok(Self {
            opponent_params: cfg.opponent_difficulty.params(used_seed ^ 0xA1_5EED),
            expert_params: cfg.expert_difficulty.params(used_seed ^ EXPERT_SEED_SALT),
            expert_cache: None,
            cfg,
            game,
            view,
            coords,
            plan,
            stats,
            prev_goals_done: [false; GoalId::COUNT],
            prev_minerals,
            prev_shade,
            prev_streak,
            done: false,
        })
    }

    /// Resets the environment to a new seed (resampling on `MapGenError::NoValidStarts`).
    pub fn reset(&mut self, seed: u64) -> Result<(), SetupError> {
        let (game, used_seed, resamples) = build_game(&self.cfg, seed)?;
        self.view =
            PlayerView::of(game.state(), PlayerId(0)).expect("seat 0 must exist in 2-player game");
        if self.coords.len() != self.view.tiles.len() {
            self.coords = self.view.coords();
        }
        self.plan = TurnPlan::from_view(&self.view);
        self.prev_goals_done = [false; GoalId::COUNT];
        self.prev_minerals = self.view.own.stock.get(ResourceKind::Minerals);
        self.prev_shade = self.view.own.shade;
        self.prev_streak = u32::from(self.view.own.goals.closed_loop_streak)
            + u32::from(self.view.own.goals.shield_streak);
        self.opponent_params = self.cfg.opponent_difficulty.params(used_seed ^ 0xA1_5EED);
        self.expert_params = self
            .cfg
            .expert_difficulty
            .params(used_seed ^ EXPERT_SEED_SALT);
        self.expert_cache = None;
        self.stats = EpisodeStats {
            seed: used_seed,
            map_resamples: resamples,
            anomaly_peak: game.state().anomaly(),
            climate_level_max: game.state().climate_level(),
            final_hash: game.state().state_hash(),
            ..EpisodeStats::default()
        };
        self.game = game;
        self.done = false;
        Ok(())
    }

    /// Updates shaping weights on the fly (e.g. linear decay to 0 over training).
    pub fn set_shaping_weights(&mut self, minerals: f32, shade: f32, streak: f32) {
        self.cfg.reward.shape_minerals = minerals;
        self.cfg.reward.shape_shade = shade;
        self.cfg.reward.shape_streak = streak;
    }

    pub fn config(&self) -> &EnvConfig {
        &self.cfg
    }

    pub fn view(&self) -> &PlayerView {
        &self.view
    }

    pub fn coords(&self) -> &[HexCoord] {
        &self.coords
    }

    pub fn state_hash(&self) -> u64 {
        self.game.state().state_hash()
    }

    pub fn stats(&self) -> &EpisodeStats {
        &self.stats
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Writes current observation tensors and action mask into caller buffers.
    pub fn write_obs_and_mask(
        &self,
        map_out: &mut [f32],
        scalar_out: &mut [f32],
        mask_out: &mut [bool],
    ) {
        write_map_obs(&self.view, &self.plan, &self.coords, map_out);
        write_scalar_obs(&self.view, &self.plan, self.cfg.max_turns, scalar_out);
        self.plan.write_mask(&self.view, &self.coords, mask_out);
    }

    /// Returns the action the scripted demonstrator (`expert_difficulty`) would take now.
    ///
    /// The demonstrator plans the whole turn from the turn-start `PlayerView` with
    /// `ad2028_ai::decide` (cached per turn); the expert action is its first order that is
    /// not queued yet and is still legal under the current `TurnPlan`, else `EndTurn`.
    /// Works after off-expert actions too (DAgger-style labelling of learner states).
    pub fn expert_action(&mut self) -> usize {
        let end_turn = crate::actions::end_turn_action(self.coords.len());
        if self.done {
            return end_turn;
        }
        let turn = self.stats.turns;
        let stale = !matches!(&self.expert_cache, Some((t, _)) if *t == turn);
        if stale {
            self.expert_cache = Some((turn, decide(&self.view, &self.expert_params)));
        }
        let Some((_, orders)) = &self.expert_cache else {
            return end_turn;
        };
        for order in orders {
            if self.plan.orders.contains(order) {
                continue;
            }
            let index_of = |c| self.view.index_of(c);
            let Some(act) = crate::actions::encode_order(order, self.coords.len(), index_of) else {
                continue;
            };
            if self.plan.clone().apply_order(&self.view, *order) {
                return act;
            }
        }
        end_turn
    }

    /// Executes one agent action (a single `Order` or `EndTurn`).
    pub fn step(&mut self, action: usize) -> StepOutcome {
        if self.done {
            return StepOutcome {
                reward: 0.0,
                terminated: true,
                truncated: false,
                turn_ended: false,
                episode_stats: Some(self.stats.clone()),
            };
        }

        self.stats.agent_steps = self.stats.agent_steps.saturating_add(1);

        let decoded = decode_action_for_view(action, &self.view, &self.plan, &self.coords)
            .unwrap_or(AgentAction::EndTurn);
        match decoded {
            AgentAction::Order(order) => {
                let ok = self.plan.apply_order(&self.view, order);
                debug_assert!(ok, "masked/illegal action {action} passed to step()");
                if ok {
                    match order {
                        Order::Build { kind, .. } => {
                            self.stats.orders_build += 1;
                            if let Some(ch) = BUILDABLE.iter().position(|k| *k == kind) {
                                self.stats.builds_by_kind[ch] += 1;
                            }
                        }
                        Order::Demolish { .. } => self.stats.orders_demolish += 1,
                        Order::Launch { .. } => self.stats.orders_launch += 1,
                        Order::RequestCargo => self.stats.orders_cargo += 1,
                        Order::CutComms { .. } | Order::InterceptProbe { .. } => {
                            self.stats.orders_asi_defense += 1;
                        }
                        Order::StrikeAsiBase { .. } => {
                            self.stats.orders_asi_strike += 1;
                        }
                        _ => {}
                    }
                    if self.plan.orders.len() < rules::MAX_ORDERS_PER_TURN {
                        return StepOutcome {
                            reward: 0.0,
                            terminated: false,
                            truncated: false,
                            turn_ended: false,
                            episode_stats: None,
                        };
                    }
                }
                // Hit MAX_ORDERS_PER_TURN (or illegal fallback): advance turn.
                self.finish_turn()
            }
            AgentAction::EndTurn => self.finish_turn(),
        }
    }

    fn finish_turn(&mut self) -> StepOutcome {
        let agent_orders = std::mem::take(&mut self.plan.orders);
        let opp_view = PlayerView::of(self.game.state(), PlayerId(1))
            .expect("seat 1 must exist in 2-player game");
        let opp_orders = decide(&opp_view, &self.opponent_params);

        let subs = [
            Submission {
                player: PlayerId(0),
                orders: agent_orders,
            },
            Submission {
                player: PlayerId(1),
                orders: opp_orders,
            },
        ];

        let report = self
            .game
            .resolve(&subs)
            .expect("valid 2-player submissions must resolve");
        self.stats.turns = self.stats.turns.saturating_add(1);

        for ev in &report.events {
            match ev {
                Event::OrderRejected { player, reason, .. } if *player == PlayerId(0) => {
                    if matches!(reason, RejectReason::LostContest | RejectReason::SlotsFull) {
                        self.stats.conflict_rejections += 1;
                    } else {
                        self.stats.validation_rejections += 1;
                    }
                }
                Event::LifeSupportShortage { player, .. } if *player == PlayerId(0) => {
                    self.stats.shortages += 1;
                }
                Event::AsiProbeIntercepted { by, .. } if *by == PlayerId(0) => {
                    self.stats.asi_probes_intercepted += 1;
                }
                Event::AsiBasePurged { by, .. } if *by == PlayerId(0) => {
                    self.stats.asi_bases_purged += 1;
                }
                _ => {}
            }
        }

        let st = self.game.state();
        self.stats.anomaly_peak = self.stats.anomaly_peak.max(st.anomaly());
        self.stats.climate_level_max = self.stats.climate_level_max.max(st.climate_level());
        if st.asi().first_discovered_turn.is_some() {
            self.stats.asi_discovered = true;
        }
        if st.asi().uprising_turn.is_some() {
            self.stats.asi_uprising = true;
        }
        if st.asi().phase == AsiPhase::TotalDefeat {
            self.stats.asi_total_defeat = true;
        }
        self.stats.final_hash = st.state_hash();

        self.view = PlayerView::of(st, PlayerId(0)).expect("seat 0 exists");
        if self.view.own.asi.eliminated {
            self.stats.asi_eliminated = true;
        }
        self.plan = TurnPlan::from_view(&self.view);

        let mut reward = self.cfg.reward.r_turn;

        // Per-goal first-time completion rewards.
        for i in 0..GoalId::COUNT {
            self.stats.goal_turns[i] = self.view.own.goals.done[i];
            if !self.prev_goals_done[i] && self.view.own.goals.done[i].is_some() {
                self.prev_goals_done[i] = true;
                reward += self.cfg.reward.r_goal;
            }
        }

        // Optional shaping (0.0 in headline runs).
        let cur_minerals = self.view.own.stock.get(ResourceKind::Minerals);
        let cur_shade = self.view.own.shade;
        let cur_streak = u32::from(self.view.own.goals.closed_loop_streak)
            + u32::from(self.view.own.goals.shield_streak);

        if self.cfg.reward.shape_minerals != 0.0 {
            let dm = (cur_minerals - self.prev_minerals).max(0) as f32;
            reward += self.cfg.reward.shape_minerals * (dm / 100.0);
        }
        if self.cfg.reward.shape_shade != 0.0 {
            let ds = (cur_shade - self.prev_shade) as f32;
            reward += self.cfg.reward.shape_shade * (ds / 10.0);
        }
        if self.cfg.reward.shape_streak != 0.0 {
            let dst = (cur_streak as f32) - (self.prev_streak as f32);
            reward += self.cfg.reward.shape_streak * dst;
        }
        self.prev_minerals = cur_minerals;
        self.prev_shade = cur_shade;
        self.prev_streak = cur_streak;

        // Track Phase 1 completion (or ASI Crisis win) for both seats.
        let asi_won_p0 = st.asi_winners().contains(&PlayerId(0));
        if self.cfg.asi_crisis {
            if asi_won_p0 && self.stats.agent_finished.is_none() {
                self.stats.agent_finished = Some(self.stats.turns);
                self.stats.asi_crisis_won = true;
            }
        } else if self.stats.agent_finished.is_none() && self.view.own.phase != PlayerPhase::Phase1
        {
            self.stats.agent_finished = self
                .view
                .own
                .goals
                .done
                .iter()
                .flatten()
                .max()
                .copied()
                .or(Some(self.stats.turns));
        }
        if let Some(rival) = self.view.rivals.first() {
            if self.stats.opponent_finished.is_none() && rival.phase != PlayerPhase::Phase1 {
                self.stats.opponent_finished = rival
                    .goals_done
                    .iter()
                    .flatten()
                    .max()
                    .copied()
                    .or(Some(self.stats.turns));
            }
        }

        let agent_done = self.stats.agent_finished.is_some();
        let opp_done = self.stats.opponent_finished.is_some();
        let hit_cap = self.stats.turns >= self.cfg.max_turns;
        let asi_ended = self.stats.asi_total_defeat
            || self.stats.asi_eliminated
            || (self.cfg.asi_crisis && !st.asi_winners().is_empty());

        let terminated = asi_ended
            || agent_done
            || (!self.cfg.asi_crisis
                && self.cfg.reward.mode == RewardMode::Relative
                && self.cfg.stop_on_opponent_finish
                && opp_done);
        let truncated = !terminated && hit_cap;

        if terminated || truncated {
            self.done = true;
            if self.cfg.asi_crisis {
                self.stats.won = self.stats.asi_crisis_won;
                self.stats.tied = false;
            } else if self.stats.asi_total_defeat || self.stats.asi_eliminated {
                self.stats.won = false;
                self.stats.tied = false;
            } else {
                match (self.stats.agent_finished, self.stats.opponent_finished) {
                    (Some(a), Some(b)) => {
                        self.stats.won = a < b;
                        self.stats.tied = a == b;
                    }
                    (Some(_), None) => {
                        self.stats.won = true;
                        self.stats.tied = false;
                    }
                    _ => {
                        self.stats.won = false;
                        self.stats.tied = false;
                    }
                }
            }
            if let Some(fin_turn) = self.stats.agent_finished {
                let t_max = self.cfg.max_turns.max(1) as f32;
                let earliness = (t_max - (fin_turn as f32)).max(0.0) / t_max;
                reward += self.cfg.reward.r_done * (1.0 + earliness);
            } else if self.stats.asi_total_defeat || self.stats.asi_eliminated {
                reward -= self.cfg.reward.r_done;
            }
            if self.cfg.asi_crisis {
                if self.stats.asi_crisis_won {
                    reward += self.cfg.reward.r_win;
                }
            } else if self.cfg.reward.mode == RewardMode::Relative {
                if self.stats.won {
                    reward += self.cfg.reward.r_win;
                } else if self.stats.tied {
                    reward += 0.5 * self.cfg.reward.r_win;
                }
            }
            return StepOutcome {
                reward,
                terminated,
                truncated,
                turn_ended: true,
                episode_stats: Some(self.stats.clone()),
            };
        }

        StepOutcome {
            reward,
            terminated: false,
            truncated: false,
            turn_ended: true,
            episode_stats: None,
        }
    }
}

/// Builds a 2-player Phase 1 (or AsiCrisis) game, deterministically resampling seeds on `MapGenError::NoValidStarts`.
fn build_game(cfg: &EnvConfig, initial_seed: u64) -> Result<(Game, u64, u32), SetupError> {
    let mut seed = initial_seed;
    let mut resamples: u32 = 0;
    loop {
        let mut setup = if cfg.asi_crisis {
            GameSetup::asi_crisis(seed, 2)
        } else {
            let mut s = GameSetup::standard(seed, 2);
            s.victory_mode = VictoryMode::Phase1Only;
            s.asi_enabled = cfg.asi_enabled;
            s
        };
        setup.radius = cfg.radius;
        setup.superpowers[0] = Some(cfg.agent_superpower);
        setup.superpowers[1] = Some(cfg.opponent_superpower);
        match Game::new(setup) {
            Ok(game) => return Ok((game, seed, resamples)),
            Err(SetupError::Map(_)) if resamples < 64 => {
                resamples += 1;
                seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            }
            Err(e) => return Err(e),
        }
    }
}
