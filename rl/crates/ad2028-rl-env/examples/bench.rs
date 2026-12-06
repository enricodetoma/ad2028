//! Throughput benchmark for `RustVecEnv` (RL.1 acceptance).

use std::time::Instant;

use ad2028_core::Pcg32;
use ad2028_rl_env::actions::{action_space_size, grid_size};
use ad2028_rl_env::env::{EnvConfig, OpponentDifficulty};
use ad2028_rl_env::obs::{MAP_CHANNELS, SCALAR_DIM};
use ad2028_rl_env::vec_env::RustVecEnv;

fn main() {
    let n_envs = 8usize;
    let radius = 24u32;
    let cfg = EnvConfig {
        radius,
        max_turns: 300,
        opponent_difficulty: OpponentDifficulty::Normal,
        ..EnvConfig::default()
    };
    let g = grid_size(radius);
    let a = action_space_size(radius);

    let mut vec = RustVecEnv::new(n_envs, cfg, 1000, 10_000).expect("vec");
    let mut map = vec![0.0f32; n_envs * MAP_CHANNELS * g * g];
    let mut scalar = vec![0.0f32; n_envs * SCALAR_DIM];
    let mut mask = vec![false; n_envs * a];
    vec.write_obs_and_masks(&mut map, &mut scalar, &mut mask);

    let mut rng = Pcg32::new(42, 1);
    let mut actions = vec![0usize; n_envs];

    // Warm-up
    for _ in 0..50 {
        for i in 0..n_envs {
            let m = &mask[i * a..(i + 1) * a];
            let legal: Vec<usize> = m
                .iter()
                .enumerate()
                .filter_map(|(idx, &ok)| ok.then_some(idx))
                .collect();
            actions[i] =
                legal[rng.below(std::num::NonZeroU32::new(legal.len() as u32).unwrap()) as usize];
        }
        vec.step(&actions, true, &mut map, &mut scalar, &mut mask);
    }

    let iters = 500usize;
    let t0 = Instant::now();
    let mut total_val_rej = 0u32;
    for _ in 0..iters {
        for i in 0..n_envs {
            let m = &mask[i * a..(i + 1) * a];
            let legal: Vec<usize> = m
                .iter()
                .enumerate()
                .filter_map(|(idx, &ok)| ok.then_some(idx))
                .collect();
            actions[i] =
                legal[rng.below(std::num::NonZeroU32::new(legal.len() as u32).unwrap()) as usize];
        }
        let batch = vec.step(&actions, true, &mut map, &mut scalar, &mut mask);
        for (_, st) in batch.finished_episodes {
            total_val_rej += st.validation_rejections;
        }
    }
    let dt = t0.elapsed().as_secs_f64();
    let total_steps = (iters * n_envs) as f64;
    println!(
        "radius={radius} n_envs={n_envs} steps={} elapsed={dt:.3}s total_sps={:.0} val_rej={total_val_rej}",
        iters * n_envs,
        total_steps / dt
    );
}
