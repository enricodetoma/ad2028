//! Parallel Rust-native `VecEnv` stepping `N` environments with `rayon`.

use rayon::prelude::*;

use crate::actions::{action_space_size, grid_size};
use crate::env::{EnvConfig, EpisodeStats, SingleEnv};
use crate::obs::{MAP_CHANNELS, SCALAR_DIM};

/// Batched step outputs for `N` environments.
pub struct VecStepBatch {
    pub rewards: Vec<f32>,
    pub terminated: Vec<bool>,
    pub truncated: Vec<bool>,
    pub turn_ended: Vec<bool>,
    pub finished_episodes: Vec<(usize, EpisodeStats)>,
}

/// Parallel vectorised environment with auto-reset on episode completion.
pub struct RustVecEnv {
    envs: Vec<SingleEnv>,
    radius: u32,
    next_seed: u64,
    seed_range_start: u64,
    seed_range_len: u64,
}

impl RustVecEnv {
    /// Creates `num_envs` parallel environments sampling seeds from
    /// `[seed_start, seed_start + seed_range_len)`.
    pub fn new(
        num_envs: usize,
        cfg: EnvConfig,
        seed_start: u64,
        seed_range_len: u64,
    ) -> Result<Self, ad2028_core::SetupError> {
        let range = seed_range_len.max(1);
        let mut envs = Vec::with_capacity(num_envs);
        for i in 0..num_envs {
            let s = seed_start + ((i as u64) % range);
            envs.push(SingleEnv::new(cfg, s)?);
        }
        Ok(Self {
            envs,
            radius: cfg.radius,
            next_seed: num_envs as u64,
            seed_range_start: seed_start,
            seed_range_len: range,
        })
    }

    pub fn num_envs(&self) -> usize {
        self.envs.len()
    }

    pub fn radius(&self) -> u32 {
        self.radius
    }

    pub fn set_shaping_weights(&mut self, minerals: f32, shade: f32, streak: f32) {
        for env in &mut self.envs {
            env.set_shaping_weights(minerals, shade, streak);
        }
    }

    /// Scripted-demonstrator action for every environment (see [`SingleEnv::expert_action`]).
    pub fn expert_actions(&mut self) -> Vec<usize> {
        self.envs
            .par_iter_mut()
            .map(SingleEnv::expert_action)
            .collect()
    }

    /// Resets all environments with explicit seeds (length `num_envs`).
    pub fn reset_seeds(
        &mut self,
        seeds: &[u64],
        map_out: &mut [f32],
        scalar_out: &mut [f32],
        mask_out: &mut [bool],
    ) {
        let g = grid_size(self.radius);
        let map_stride = MAP_CHANNELS * g * g;
        let act_stride = action_space_size(self.radius);

        self.envs
            .par_iter_mut()
            .zip(seeds.par_iter())
            .zip(map_out.par_chunks_mut(map_stride))
            .zip(scalar_out.par_chunks_mut(SCALAR_DIM))
            .zip(mask_out.par_chunks_mut(act_stride))
            .for_each(|((((env, &seed), m), sc), mk)| {
                env.reset(seed)
                    .expect("reset with valid radius must succeed");
                env.write_obs_and_mask(m, sc, mk);
            });
    }

    /// Writes current observations and masks for all environments.
    pub fn write_obs_and_masks(
        &self,
        map_out: &mut [f32],
        scalar_out: &mut [f32],
        mask_out: &mut [bool],
    ) {
        let g = grid_size(self.radius);
        let map_stride = MAP_CHANNELS * g * g;
        let act_stride = action_space_size(self.radius);

        self.envs
            .par_iter()
            .zip(map_out.par_chunks_mut(map_stride))
            .zip(scalar_out.par_chunks_mut(SCALAR_DIM))
            .zip(mask_out.par_chunks_mut(act_stride))
            .for_each(|(((env, m), sc), mk)| {
                env.write_obs_and_mask(m, sc, mk);
            });
    }

    /// Steps all environments in parallel. Finished episodes are auto-reset using
    /// deterministic seeds from `[seed_range_start, seed_range_start + seed_range_len)`.
    pub fn step(
        &mut self,
        actions: &[usize],
        auto_reset: bool,
        map_out: &mut [f32],
        scalar_out: &mut [f32],
        mask_out: &mut [bool],
    ) -> VecStepBatch {
        let n = self.envs.len();
        debug_assert_eq!(actions.len(), n);
        let g = grid_size(self.radius);
        let map_stride = MAP_CHANNELS * g * g;
        let act_stride = action_space_size(self.radius);

        // Pre-allocate deterministic reset seeds for any env that finishes this step.
        let reset_seeds: Vec<u64> = (0..n)
            .map(|i| self.seed_range_start + ((self.next_seed + i as u64) % self.seed_range_len))
            .collect();

        let results: Vec<(f32, bool, bool, bool, Option<EpisodeStats>)> = self
            .envs
            .par_iter_mut()
            .zip(actions.par_iter())
            .zip(reset_seeds.par_iter())
            .zip(map_out.par_chunks_mut(map_stride))
            .zip(scalar_out.par_chunks_mut(SCALAR_DIM))
            .zip(mask_out.par_chunks_mut(act_stride))
            .map(|(((((env, &act), &rseed), m), sc), mk)| {
                let out = env.step(act);
                let finished = out.terminated || out.truncated;
                if finished && auto_reset {
                    env.reset(rseed).expect("auto-reset must succeed");
                }
                env.write_obs_and_mask(m, sc, mk);
                (
                    out.reward,
                    out.terminated,
                    out.truncated,
                    out.turn_ended,
                    out.episode_stats,
                )
            })
            .collect();

        let mut rewards = Vec::with_capacity(n);
        let mut terminated = Vec::with_capacity(n);
        let mut truncated = Vec::with_capacity(n);
        let mut turn_ended = Vec::with_capacity(n);
        let mut finished_episodes = Vec::new();
        let mut resets_used: u64 = 0;

        for (i, (r, term, trunc, te, stats)) in results.into_iter().enumerate() {
            rewards.push(r);
            terminated.push(term);
            truncated.push(trunc);
            turn_ended.push(te);
            if let Some(st) = stats {
                finished_episodes.push((i, st));
                resets_used += 1;
            }
        }
        self.next_seed = self.next_seed.wrapping_add(resets_used);

        VecStepBatch {
            rewards,
            terminated,
            truncated,
            turn_ended,
            finished_episodes,
        }
    }
}
