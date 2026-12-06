//! Fast Rust RL environment and parallel `VecEnv` for A.D. 2028 Phase 1 balance probing.

pub mod actions;
pub mod env;
pub mod obs;
pub mod plan;
pub mod vec_env;

#[cfg(feature = "python")]
mod py {
    use ad2028_ai::selfplay::{play_game_with_mode, SimMode};
    use ad2028_core::{GameSetup, Superpower, VictoryMode};
    use numpy::{PyArray1, PyArray2, PyArray4, PyArrayMethods, PyReadonlyArray1};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::{PyDict, PyList};
    use rayon::prelude::*;

    use crate::actions::{
        action_space_size, end_turn_action, grid_size, num_hexes, NUM_BUILD_KINDS,
        NUM_GLOBAL_ACTIONS, NUM_SPATIAL_CHANNELS,
    };
    use crate::env::{
        EnvConfig, EpisodeStats, OpponentDifficulty, RewardConfig, RewardMode, SingleEnv,
    };
    use crate::obs::{MAP_CHANNELS, SCALAR_DIM};
    use crate::vec_env::RustVecEnv;

    fn parse_superpower(name: &str) -> PyResult<Superpower> {
        match name {
            "usa" => Ok(Superpower::Usa),
            "china" => Ok(Superpower::China),
            "eu" => Ok(Superpower::Eu),
            "india" => Ok(Superpower::India),
            "private_consortium" => Ok(Superpower::PrivateConsortium),
            _ => Err(PyValueError::new_err(format!("unknown superpower: {name}"))),
        }
    }

    fn stats_to_dict<'py>(py: Python<'py>, s: &EpisodeStats) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        d.set_item("seed", s.seed)?;
        d.set_item("map_resamples", s.map_resamples)?;
        d.set_item("turns", s.turns)?;
        d.set_item("agent_steps", s.agent_steps)?;
        d.set_item("agent_finished", s.agent_finished)?;
        d.set_item("opponent_finished", s.opponent_finished)?;
        d.set_item("won", s.won)?;
        d.set_item("tied", s.tied)?;
        d.set_item("goal_turns", s.goal_turns.to_vec())?;
        d.set_item("validation_rejections", s.validation_rejections)?;
        d.set_item("conflict_rejections", s.conflict_rejections)?;
        d.set_item("orders_build", s.orders_build)?;
        d.set_item("orders_demolish", s.orders_demolish)?;
        d.set_item("orders_launch", s.orders_launch)?;
        d.set_item("orders_cargo", s.orders_cargo)?;
        d.set_item("orders_asi_defense", s.orders_asi_defense)?;
        d.set_item("orders_asi_strike", s.orders_asi_strike)?;
        d.set_item("builds_by_kind", s.builds_by_kind.to_vec())?;
        d.set_item("shortages", s.shortages)?;
        d.set_item("anomaly_peak", s.anomaly_peak)?;
        d.set_item("climate_level_max", s.climate_level_max)?;
        d.set_item("asi_discovered", s.asi_discovered)?;
        d.set_item("asi_uprising", s.asi_uprising)?;
        d.set_item("asi_total_defeat", s.asi_total_defeat)?;
        d.set_item("asi_eliminated", s.asi_eliminated)?;
        d.set_item("asi_bases_purged", s.asi_bases_purged)?;
        d.set_item("asi_probes_intercepted", s.asi_probes_intercepted)?;
        d.set_item("asi_crisis_won", s.asi_crisis_won)?;
        d.set_item("final_hash", s.final_hash)?;
        Ok(d)
    }

    #[pyclass]
    pub struct PyVecEnv {
        inner: RustVecEnv,
        num_envs: usize,
        radius: u32,
        grid: usize,
        action_dim: usize,
    }

    #[pymethods]
    impl PyVecEnv {
        #[new]
        #[pyo3(signature = (
            num_envs = 8,
            radius = 24,
            max_turns = 300,
            agent_superpower = "usa",
            opponent_superpower = "usa",
            opponent_difficulty = "easy",
            reward_mode = "absolute",
            r_done = 10.0,
            r_goal = 1.0,
            r_turn = -0.01,
            r_win = 5.0,
            shape_minerals = 0.0,
            shape_shade = 0.0,
            shape_streak = 0.0,
            stop_on_opponent_finish = false,
            seed_start = 1000,
            seed_range_len = 10000,
            expert_difficulty = "hard",
            asi_enabled = false,
            asi_crisis = false
        ))]
        #[allow(clippy::too_many_arguments)]
        fn new(
            num_envs: usize,
            radius: u32,
            max_turns: u32,
            agent_superpower: &str,
            opponent_superpower: &str,
            opponent_difficulty: &str,
            reward_mode: &str,
            r_done: f32,
            r_goal: f32,
            r_turn: f32,
            r_win: f32,
            shape_minerals: f32,
            shape_shade: f32,
            shape_streak: f32,
            stop_on_opponent_finish: bool,
            seed_start: u64,
            seed_range_len: u64,
            expert_difficulty: &str,
            asi_enabled: bool,
            asi_crisis: bool,
        ) -> PyResult<Self> {
            let cfg = EnvConfig {
                radius,
                max_turns,
                agent_superpower: parse_superpower(agent_superpower)?,
                opponent_superpower: parse_superpower(opponent_superpower)?,
                opponent_difficulty: OpponentDifficulty::parse(opponent_difficulty).ok_or_else(
                    || {
                        PyValueError::new_err(format!(
                            "unknown opponent_difficulty: {opponent_difficulty}"
                        ))
                    },
                )?,
                reward: RewardConfig {
                    mode: RewardMode::parse(reward_mode).ok_or_else(|| {
                        PyValueError::new_err(format!("unknown reward_mode: {reward_mode}"))
                    })?,
                    r_done,
                    r_goal,
                    r_turn,
                    r_win,
                    shape_minerals,
                    shape_shade,
                    shape_streak,
                },
                stop_on_opponent_finish,
                expert_difficulty: OpponentDifficulty::parse(expert_difficulty).ok_or_else(
                    || {
                        PyValueError::new_err(format!(
                            "unknown expert_difficulty: {expert_difficulty}"
                        ))
                    },
                )?,
                asi_enabled: asi_enabled || asi_crisis,
                asi_crisis,
            };
            let inner = RustVecEnv::new(num_envs, cfg, seed_start, seed_range_len)
                .map_err(|e| PyValueError::new_err(format!("env setup failed: {e:?}")))?;
            Ok(Self {
                inner,
                num_envs,
                radius,
                grid: grid_size(radius),
                action_dim: action_space_size(radius),
            })
        }

        #[getter]
        fn num_envs(&self) -> usize {
            self.num_envs
        }

        #[getter]
        fn radius(&self) -> u32 {
            self.radius
        }

        #[getter]
        fn grid_size(&self) -> usize {
            self.grid
        }

        #[getter]
        fn num_hexes(&self) -> usize {
            num_hexes(self.radius)
        }

        #[getter]
        fn action_dim(&self) -> usize {
            self.action_dim
        }

        #[getter]
        fn map_channels(&self) -> usize {
            MAP_CHANNELS
        }

        #[getter]
        fn scalar_dim(&self) -> usize {
            SCALAR_DIM
        }

        fn set_shaping_weights(&mut self, minerals: f32, shade: f32, streak: f32) {
            self.inner.set_shaping_weights(minerals, shade, streak);
        }

        /// Scripted-demonstrator action per environment for the current state (`(N,)` int64).
        fn expert_actions<'py>(&mut self, py: Python<'py>) -> Bound<'py, PyArray1<i64>> {
            let acts = py.allow_threads(|| self.inner.expert_actions());
            PyArray1::from_vec(py, acts.into_iter().map(|a| a as i64).collect())
        }

        /// Returns `(map_obs, scalar_obs, action_mask)` as contiguous NumPy arrays.
        #[pyo3(signature = (seeds = None))]
        fn reset<'py>(
            &mut self,
            py: Python<'py>,
            seeds: Option<Vec<u64>>,
        ) -> PyResult<(
            Bound<'py, PyArray4<f32>>,
            Bound<'py, PyArray2<f32>>,
            Bound<'py, PyArray2<bool>>,
        )> {
            let n = self.num_envs;
            let g = self.grid;
            let a = self.action_dim;
            let mut map_buf = vec![0.0f32; n * MAP_CHANNELS * g * g];
            let mut scalar_buf = vec![0.0f32; n * SCALAR_DIM];
            let mut mask_buf = vec![false; n * a];

            py.allow_threads(|| {
                if let Some(s) = seeds {
                    self.inner
                        .reset_seeds(&s, &mut map_buf, &mut scalar_buf, &mut mask_buf);
                } else {
                    self.inner
                        .write_obs_and_masks(&mut map_buf, &mut scalar_buf, &mut mask_buf);
                }
            });

            let map_arr = PyArray1::from_vec(py, map_buf).reshape([n, MAP_CHANNELS, g, g])?;
            let scalar_arr = PyArray1::from_vec(py, scalar_buf).reshape([n, SCALAR_DIM])?;
            let mask_arr = PyArray1::from_vec(py, mask_buf).reshape([n, a])?;
            Ok((map_arr, scalar_arr, mask_arr))
        }

        /// Steps all environments in parallel.
        /// Returns `(map_obs, scalar_obs, action_mask, rewards, terminated, truncated, turn_ended, infos)`.
        #[pyo3(signature = (actions, auto_reset = true))]
        fn step<'py>(
            &mut self,
            py: Python<'py>,
            actions: PyReadonlyArray1<'py, i64>,
            auto_reset: bool,
        ) -> PyResult<(
            Bound<'py, PyArray4<f32>>,
            Bound<'py, PyArray2<f32>>,
            Bound<'py, PyArray2<bool>>,
            Bound<'py, PyArray1<f32>>,
            Bound<'py, PyArray1<bool>>,
            Bound<'py, PyArray1<bool>>,
            Bound<'py, PyArray1<bool>>,
            Bound<'py, PyList>,
        )> {
            let act_slice = actions.as_slice()?;
            if act_slice.len() != self.num_envs {
                return Err(PyValueError::new_err(format!(
                    "expected {} actions, got {}",
                    self.num_envs,
                    act_slice.len()
                )));
            }
            let act_usize: Vec<usize> = act_slice.iter().map(|&x| x.max(0) as usize).collect();
            let n = self.num_envs;
            let g = self.grid;
            let a = self.action_dim;
            let mut map_buf = vec![0.0f32; n * MAP_CHANNELS * g * g];
            let mut scalar_buf = vec![0.0f32; n * SCALAR_DIM];
            let mut mask_buf = vec![false; n * a];

            let batch = py.allow_threads(|| {
                self.inner.step(
                    &act_usize,
                    auto_reset,
                    &mut map_buf,
                    &mut scalar_buf,
                    &mut mask_buf,
                )
            });

            let map_arr = PyArray1::from_vec(py, map_buf).reshape([n, MAP_CHANNELS, g, g])?;
            let scalar_arr = PyArray1::from_vec(py, scalar_buf).reshape([n, SCALAR_DIM])?;
            let mask_arr = PyArray1::from_vec(py, mask_buf).reshape([n, a])?;
            let rew_arr = PyArray1::from_vec(py, batch.rewards);
            let term_arr = PyArray1::from_vec(py, batch.terminated);
            let trunc_arr = PyArray1::from_vec(py, batch.truncated);
            let te_arr = PyArray1::from_vec(py, batch.turn_ended);

            let infos = PyList::empty(py);
            for (env_idx, st) in batch.finished_episodes {
                let d = stats_to_dict(py, &st)?;
                d.set_item("env_idx", env_idx)?;
                infos.append(d)?;
            }
            Ok((
                map_arr, scalar_arr, mask_arr, rew_arr, term_arr, trunc_arr, te_arr, infos,
            ))
        }
    }

    /// Returns `(H, 2)` `(row, col)` grid coordinates for every disc hex in row-major order.
    #[pyfunction]
    fn hex_grid_coords<'py>(py: Python<'py>, radius: u32) -> PyResult<Bound<'py, PyArray2<i64>>> {
        let rr = radius as i32;
        let mut out = Vec::with_capacity(num_hexes(radius) * 2);
        for r in -rr..=rr {
            for q in (-rr).max(-rr - r)..=rr.min(rr - r) {
                out.push(i64::from(r + rr));
                out.push(i64::from(q + rr));
            }
        }
        let h = out.len() / 2;
        PyArray1::from_vec(py, out).reshape([h, 2])
    }

    /// Runs the scripted AI (`ad2028_ai::selfplay::play_game`) on `seeds` in parallel
    /// for like-for-like comparison against an RL agent.
    #[pyfunction]
    #[pyo3(signature = (
        seeds,
        radius = 24,
        max_turns = 300,
        seat0_superpower = "usa",
        seat1_superpower = "usa",
        seat0_difficulty = "normal",
        seat1_difficulty = "normal",
        asi_enabled = false,
        asi_crisis = false
    ))]
    fn eval_scripted_batch<'py>(
        py: Python<'py>,
        seeds: Vec<u64>,
        radius: u32,
        max_turns: u32,
        seat0_superpower: &str,
        seat1_superpower: &str,
        seat0_difficulty: &str,
        seat1_difficulty: &str,
        asi_enabled: bool,
        asi_crisis: bool,
    ) -> PyResult<Bound<'py, PyList>> {
        let sp0 = parse_superpower(seat0_superpower)?;
        let sp1 = parse_superpower(seat1_superpower)?;
        let d0 = OpponentDifficulty::parse(seat0_difficulty)
            .ok_or_else(|| PyValueError::new_err("unknown seat0_difficulty"))?;
        let d1 = OpponentDifficulty::parse(seat1_difficulty)
            .ok_or_else(|| PyValueError::new_err("unknown seat1_difficulty"))?;
        let sim_mode = if asi_crisis {
            SimMode::AsiCrisis
        } else {
            SimMode::Phase1
        };

        let results: Vec<(u64, Option<ad2028_ai::selfplay::GameOutcome>)> =
            py.allow_threads(|| {
                seeds
                    .par_iter()
                    .map(|&seed| {
                        let mut setup = if asi_crisis {
                            GameSetup::asi_crisis(seed, 2)
                        } else {
                            let mut s = GameSetup::standard(seed, 2);
                            s.victory_mode = VictoryMode::Phase1Only;
                            s.asi_enabled = asi_enabled;
                            s
                        };
                        setup.radius = radius;
                        setup.superpowers[0] = Some(sp0);
                        setup.superpowers[1] = Some(sp1);
                        let params = [d0.params(seed ^ 0x5EED_0000), d1.params(seed ^ 0xA1_5EED)];
                        let outcome =
                            play_game_with_mode(&setup, &params, max_turns, sim_mode).ok();
                        (seed, outcome)
                    })
                    .collect()
            });

        let list = PyList::empty(py);
        for (seed, maybe) in results {
            if let Some(o) = maybe {
                let p0 = &o.players[0];
                let p1 = &o.players[1];
                let d = PyDict::new(py);
                d.set_item("seed", seed)?;
                d.set_item("turns", o.turns)?;
                d.set_item("agent_finished", p0.finished)?;
                d.set_item("opponent_finished", p1.finished)?;
                let won = if asi_crisis {
                    o.asi_crisis_winners.contains(&p0.id)
                } else {
                    match (p0.finished, p1.finished) {
                        (Some(a), Some(b)) => a < b,
                        (Some(_), None) => true,
                        _ => false,
                    }
                };
                let tied = !asi_crisis
                    && matches!((p0.finished, p1.finished), (Some(a), Some(b)) if a == b);
                d.set_item("won", won)?;
                d.set_item("tied", tied)?;
                d.set_item("goal_turns", p0.goal_turns.to_vec())?;
                d.set_item("shortages", o.shortages)?;
                d.set_item("anomaly_peak", o.anomaly_peak)?;
                d.set_item("climate_level_max", o.climate_level_max)?;
                d.set_item("asi_discovered", o.asi_discovered)?;
                d.set_item("asi_uprising", o.asi_uprising)?;
                d.set_item("asi_total_defeat", o.asi_total_defeat)?;
                d.set_item("asi_bases_purged", o.asi_bases_purged)?;
                d.set_item("asi_probes_intercepted", o.asi_probes_intercepted)?;
                d.set_item("final_hash", o.final_hash)?;
                list.append(d)?;
            }
        }
        Ok(list)
    }

    /// Replays `ad2028_ai::decide` through `SingleEnv` on `seed` and returns `(env_hash, sim_hash, env_finish, sim_finish, validation_rejections)`.
    #[pyfunction]
    #[pyo3(signature = (seed = 2028, radius = 24, max_turns = 300, difficulty = "normal"))]
    fn scripted_parity_check(
        seed: u64,
        radius: u32,
        max_turns: u32,
        difficulty: &str,
    ) -> PyResult<(u64, u64, Option<u32>, Option<u32>, u32)> {
        let diff = OpponentDifficulty::parse(difficulty)
            .ok_or_else(|| PyValueError::new_err("unknown difficulty"))?;
        let (env_h, sim_h, env_fin, sim_fin, val_rej) =
            crate::run_scripted_parity(seed, radius, max_turns, diff)
                .map_err(|e| PyValueError::new_err(e))?;
        Ok((env_h, sim_h, env_fin, sim_fin, val_rej))
    }

    #[pymodule]
    fn ad2028_rl_env(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_class::<PyVecEnv>()?;
        m.add_function(wrap_pyfunction!(hex_grid_coords, m)?)?;
        m.add_function(wrap_pyfunction!(eval_scripted_batch, m)?)?;
        m.add_function(wrap_pyfunction!(scripted_parity_check, m)?)?;
        m.add("MAP_CHANNELS", MAP_CHANNELS)?;
        m.add("SCALAR_DIM", SCALAR_DIM)?;
        m.add("NUM_BUILD_KINDS", NUM_BUILD_KINDS)?;
        m.add("NUM_SPATIAL_CHANNELS", NUM_SPATIAL_CHANNELS)?;
        m.add("NUM_GLOBAL_ACTIONS", NUM_GLOBAL_ACTIONS)?;
        m.add("END_TURN_GLOBAL_OFFSET", end_turn_action(0))?;
        let _ = SingleEnv::new;
        Ok(())
    }
}

/// RL.2 parity check: replays `ad2028_ai::decide` for seat 0 through `SingleEnv`'s action
/// interface and compares the final `state_hash` and finish turn against direct `Game::resolve`.
pub fn run_scripted_parity(
    seed: u64,
    radius: u32,
    max_turns: u32,
    diff: env::OpponentDifficulty,
) -> Result<(u64, u64, Option<u32>, Option<u32>, u32), String> {
    use ad2028_ai::decide;
    use ad2028_core::{
        Game, GameSetup, PlayerId, PlayerPhase, PlayerView, Submission, VictoryMode,
    };

    let cfg = env::EnvConfig {
        radius,
        max_turns,
        opponent_difficulty: diff,
        ..env::EnvConfig::default()
    };
    let mut env = env::SingleEnv::new(cfg, seed).map_err(|e| format!("env setup: {e:?}"))?;
    let used_seed = env.stats().seed;
    let p0_params = diff.params(used_seed ^ 0x1234_5678);
    let p1_params = diff.params(used_seed ^ 0xA1_5EED);

    let h = env.coords().len();
    let act_dim = actions::action_space_size(radius);
    let g = actions::grid_size(radius);
    let mut map_buf = vec![0.0f32; obs::MAP_CHANNELS * g * g];
    let mut scalar_buf = vec![0.0f32; obs::SCALAR_DIM];
    let mut mask_buf = vec![false; act_dim];

    while !env.is_done() {
        let orders = decide(env.view(), &p0_params);
        let mut turn_advanced = false;
        for order in orders {
            env.write_obs_and_mask(&mut map_buf, &mut scalar_buf, &mut mask_buf);
            if let Some(act) = actions::encode_order(&order, h, |c| env.view().index_of(c)) {
                if mask_buf[act] {
                    let out = env.step(act);
                    if out.turn_ended {
                        turn_advanced = true;
                        break;
                    }
                }
            }
        }
        if !turn_advanced && !env.is_done() {
            env.step(actions::end_turn_action(h));
        }
    }

    // Now run the exact same game directly through `Game::resolve` for the same number of turns.
    let mut setup = GameSetup::standard(used_seed, 2);
    setup.radius = radius;
    setup.victory_mode = VictoryMode::Phase1Only;
    setup.superpowers[0] = Some(cfg.agent_superpower);
    setup.superpowers[1] = Some(cfg.opponent_superpower);
    let mut direct = Game::new(setup).map_err(|e| format!("direct setup: {e:?}"))?;
    let mut direct_fin: Option<u32> = None;

    for t in 1..=env.stats().turns {
        let v0 = PlayerView::of(direct.state(), PlayerId(0)).expect("p0");
        let v1 = PlayerView::of(direct.state(), PlayerId(1)).expect("p1");
        let subs = [
            Submission {
                player: PlayerId(0),
                orders: decide(&v0, &p0_params),
            },
            Submission {
                player: PlayerId(1),
                orders: decide(&v1, &p1_params),
            },
        ];
        direct
            .resolve(&subs)
            .map_err(|e| format!("resolve: {e:?}"))?;
        let p0 = &direct.state().players()[0];
        if direct_fin.is_none() && p0.phase != PlayerPhase::Phase1 {
            direct_fin = p0.goals.done.iter().flatten().max().copied().or(Some(t));
        }
    }

    Ok((
        env.state_hash(),
        direct.state().state_hash(),
        env.stats().agent_finished,
        direct_fin,
        env.stats().validation_rejections,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::{action_space_size, end_turn_action, grid_size};
    use crate::env::{EnvConfig, OpponentDifficulty, SingleEnv};
    use crate::obs::{MAP_CHANNELS, SCALAR_DIM};
    use ad2028_core::Pcg32;

    #[test]
    fn determinism_same_seed_same_actions_same_hash() {
        let cfg = EnvConfig {
            radius: 12,
            max_turns: 40,
            ..EnvConfig::default()
        };
        let act_dim = action_space_size(cfg.radius);
        let g = grid_size(cfg.radius);
        let mut map = vec![0.0f32; MAP_CHANNELS * g * g];
        let mut scalar = vec![0.0f32; SCALAR_DIM];
        let mut mask = vec![false; act_dim];

        let mut run = || {
            let mut env = SingleEnv::new(cfg, 2028).expect("env");
            let mut rng = Pcg32::new(777, 1);
            while !env.is_done() {
                env.write_obs_and_mask(&mut map, &mut scalar, &mut mask);
                let legal: Vec<usize> = mask
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &ok)| ok.then_some(i))
                    .collect();
                let pick = legal
                    [rng.below(std::num::NonZeroU32::new(legal.len() as u32).unwrap()) as usize];
                env.step(pick);
            }
            (env.state_hash(), env.stats().validation_rejections)
        };

        let (h1, r1) = run();
        let (h2, r2) = run();
        assert_eq!(h1, h2);
        assert_eq!(r1, 0);
        assert_eq!(r2, 0);
    }

    #[test]
    fn random_masked_play_1000_episodes_zero_validation_rejections() {
        let cfg = EnvConfig {
            radius: 12,
            max_turns: 25,
            opponent_difficulty: OpponentDifficulty::Normal,
            ..EnvConfig::default()
        };
        let act_dim = action_space_size(cfg.radius);
        let g = grid_size(cfg.radius);
        let mut map = vec![0.0f32; MAP_CHANNELS * g * g];
        let mut scalar = vec![0.0f32; SCALAR_DIM];
        let mut mask = vec![false; act_dim];
        let mut env = SingleEnv::new(cfg, 1).expect("env");
        let mut rng = Pcg32::new(42, 99);
        let mut total_val_rej = 0u32;

        for ep in 0..1000u64 {
            env.reset(10_000 + ep).expect("reset");
            while !env.is_done() {
                env.write_obs_and_mask(&mut map, &mut scalar, &mut mask);
                let legal: Vec<usize> = mask
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &ok)| ok.then_some(i))
                    .collect();
                assert!(!legal.is_empty());
                let pick = legal
                    [rng.below(std::num::NonZeroU32::new(legal.len() as u32).unwrap()) as usize];
                env.step(pick);
            }
            total_val_rej += env.stats().validation_rejections;
        }
        assert_eq!(
            total_val_rej, 0,
            "mask must prevent all validation rejections"
        );
    }

    #[test]
    fn rl2_scripted_parity_reproduces_finish_turn_and_hash() {
        for seed in [2028u64, 7000, 7001, 7002] {
            let (env_h, sim_h, env_fin, sim_fin, val_rej) =
                run_scripted_parity(seed, 24, 300, OpponentDifficulty::Normal).expect("parity");
            assert_eq!(val_rej, 0);
            assert_eq!(env_fin, sim_fin, "finish turn mismatch on seed {seed}");
            assert_eq!(env_h, sim_h, "state_hash mismatch on seed {seed}");
            assert!(
                env_fin.is_some(),
                "normal AI should finish Phase 1 on seed {seed}"
            );
        }
    }

    #[test]
    fn expert_actions_are_legal_and_reproduce_scripted_finish() {
        let (a, g) = (action_space_size(24), grid_size(24));
        let mut map = vec![0.0f32; MAP_CHANNELS * g * g];
        let mut scalar = vec![0.0f32; SCALAR_DIM];
        let mut mask = vec![false; a];
        for (seed, diff) in [
            (2028u64, OpponentDifficulty::Normal),
            (7001, OpponentDifficulty::Hard),
        ] {
            let cfg = EnvConfig {
                expert_difficulty: diff,
                opponent_difficulty: diff,
                ..EnvConfig::default()
            };
            let mut env = SingleEnv::new(cfg, seed).expect("env");
            while !env.is_done() {
                env.write_obs_and_mask(&mut map, &mut scalar, &mut mask);
                let act = env.expert_action();
                assert!(mask[act], "expert action {act} must be legal (seed {seed})");
                env.step(act);
            }
            assert_eq!(env.stats().validation_rejections, 0);
            let (_, _, _, sim_fin, _) = run_scripted_parity(seed, 24, 300, diff).expect("parity");
            assert_eq!(
                env.stats().agent_finished,
                sim_fin,
                "expert finish on seed {seed}"
            );
            assert!(sim_fin.is_some());
        }
    }

    #[test]
    fn expert_actions_stay_legal_after_off_expert_actions() {
        let cfg = EnvConfig {
            radius: 12,
            ..EnvConfig::default()
        };
        let (a, g) = (action_space_size(12), grid_size(12));
        let mut map = vec![0.0f32; MAP_CHANNELS * g * g];
        let mut scalar = vec![0.0f32; SCALAR_DIM];
        let mut mask = vec![false; a];
        let mut rng = Pcg32::new(99, 1);
        let mut env = SingleEnv::new(cfg, 4242).expect("env");
        for _ in 0..3000 {
            if env.is_done() {
                env.reset(4243).expect("reset");
            }
            env.write_obs_and_mask(&mut map, &mut scalar, &mut mask);
            let expert = env.expert_action();
            assert!(mask[expert], "expert action {expert} must be legal");
            let legal: Vec<usize> = (0..a).filter(|&i| mask[i]).collect();
            let act = if rng.chance(1, 2) {
                expert
            } else {
                legal[rng.below(std::num::NonZeroU32::new(legal.len() as u32).unwrap()) as usize]
            };
            env.step(act);
        }
    }

    #[test]
    fn vec_env_parallel_steps_and_autoreset() {
        let cfg = EnvConfig {
            radius: 12,
            max_turns: 10,
            ..EnvConfig::default()
        };
        let n = 4;
        let g = grid_size(cfg.radius);
        let a = action_space_size(cfg.radius);
        let end = end_turn_action(actions::num_hexes(cfg.radius));
        let mut vec_env = vec_env::RustVecEnv::new(n, cfg, 500, 100).expect("vec_env");
        let mut map = vec![0.0f32; n * MAP_CHANNELS * g * g];
        let mut scalar = vec![0.0f32; n * SCALAR_DIM];
        let mut mask = vec![false; n * a];

        vec_env.write_obs_and_masks(&mut map, &mut scalar, &mut mask);
        let mut finished = 0usize;
        for _ in 0..25 {
            let batch = vec_env.step(&vec![end; n], true, &mut map, &mut scalar, &mut mask);
            finished += batch.finished_episodes.len();
        }
        assert!(
            finished >= 8,
            "auto-reset should produce multiple finished episodes"
        );
    }

    #[test]
    fn asi_disabled_masks_all_asi_actions_and_buildings() {
        let cfg = EnvConfig {
            radius: 12,
            asi_enabled: false,
            asi_crisis: false,
            ..EnvConfig::default()
        };
        let env = SingleEnv::new(cfg, 42).expect("env");
        let h = env.coords().len();
        let g = grid_size(12);
        let a = action_space_size(12);
        let mut map = vec![0.0f32; MAP_CHANNELS * g * g];
        let mut scalar = vec![0.0f32; SCALAR_DIM];
        let mut mask = vec![false; a];
        env.write_obs_and_mask(&mut map, &mut scalar, &mut mask);

        // ComputeCore (ch 12) & PointDefense (ch 13) must be masked when ASI is disabled.
        for ch in [12, 13] {
            for hex in 0..h {
                assert!(!mask[ch * h + hex], "ASI building ch {ch} should be masked");
            }
        }
        let spatial_total = crate::actions::NUM_SPATIAL_CHANNELS * h;
        for g_off in [4usize, 7, 8, 9] {
            assert!(
                !mask[spatial_total + g_off],
                "ASI global {g_off} should be masked"
            );
        }
    }

    #[test]
    fn asi_crisis_expert_actions_are_legal_and_zero_rejections() {
        let cfg = EnvConfig {
            radius: 16,
            max_turns: 45,
            asi_enabled: true,
            asi_crisis: true,
            ..EnvConfig::default()
        };
        let mut env = SingleEnv::new(cfg, 42).expect("asi env");
        let (a, g) = (action_space_size(16), grid_size(16));
        let mut map = vec![0.0f32; MAP_CHANNELS * g * g];
        let mut scalar = vec![0.0f32; SCALAR_DIM];
        let mut mask = vec![false; a];
        while !env.is_done() {
            env.write_obs_and_mask(&mut map, &mut scalar, &mut mask);
            let act = env.expert_action();
            assert!(mask[act], "expert action {act} must be legal in AsiCrisis");
            env.step(act);
        }
        assert_eq!(env.stats().validation_rejections, 0);
        assert!(env.stats().asi_discovered);
    }
}
