"""CleanRL-style masked PPO with END_TURN-only discounting and shaping decay."""

from __future__ import annotations

import json
import subprocess
import time
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

import numpy as np
import torch
import torch.nn as nn

from ad2028_rl.env import Ad2028VecEnv, EnvSpec
from ad2028_rl.model import SpatialActorCritic


@dataclass
class PPOConfig:
    seed: int = 42
    total_timesteps: int = 100_000
    num_steps: int = 128
    learning_rate: float = 3e-4
    anneal_lr: bool = True
    gamma_turn: float = 0.995
    gae_lambda: float = 0.95
    num_minibatches: int = 4
    update_epochs: int = 4
    clip_coef: float = 0.2
    ent_coef: float = 0.01
    vf_coef: float = 0.5
    max_grad_norm: float = 0.5
    conv_channels: int = 48
    scalar_hidden: int = 128
    torch_threads: int = 2
    shaping_decay_fraction: float = 0.5
    log_interval: int = 5
    checkpoint_dir: str = "checkpoints"
    report_path: str | None = None


def _git_commit() -> str:
    try:
        out = subprocess.check_output(
            ["git", "rev-parse", "--short", "HEAD"], stderr=subprocess.DEVNULL
        )
        return out.decode().strip()
    except Exception:
        return "unknown"


def train_ppo(
    env_spec: EnvSpec,
    ppo_cfg: PPOConfig,
    init_checkpoint: str | Path | None = None,
) -> dict[str, Any]:
    """Runs masked PPO on CPU and returns training summary + learning curve."""
    torch.set_num_threads(max(1, ppo_cfg.torch_threads))
    np.random.seed(ppo_cfg.seed)
    torch.manual_seed(ppo_cfg.seed)

    vec = Ad2028VecEnv(env_spec)
    model = SpatialActorCritic(
        radius=vec.radius,
        map_channels=vec.map_channels,
        scalar_dim=vec.scalar_dim,
        conv_channels=ppo_cfg.conv_channels,
        scalar_hidden=ppo_cfg.scalar_hidden,
    )
    if init_checkpoint is not None:
        state = torch.load(init_checkpoint, map_location="cpu", weights_only=True)
        model.load_state_dict(state["model"])

    optimizer = torch.optim.Adam(model.parameters(), lr=ppo_cfg.learning_rate, eps=1e-5)

    n_envs = vec.num_envs
    n_steps = ppo_cfg.num_steps
    batch_size = n_envs * n_steps
    minibatch_size = max(1, batch_size // ppo_cfg.num_minibatches)
    num_updates = max(1, ppo_cfg.total_timesteps // batch_size)

    # Rollout storage (compact bool masks!)
    obs_map = torch.zeros(
        (n_steps, n_envs, vec.map_channels, vec.grid_size, vec.grid_size), dtype=torch.float32
    )
    obs_scalar = torch.zeros((n_steps, n_envs, vec.scalar_dim), dtype=torch.float32)
    obs_mask = torch.zeros((n_steps, n_envs, vec.action_dim), dtype=torch.bool)
    actions = torch.zeros((n_steps, n_envs), dtype=torch.long)
    logprobs = torch.zeros((n_steps, n_envs), dtype=torch.float32)
    rewards = torch.zeros((n_steps, n_envs), dtype=torch.float32)
    dones = torch.zeros((n_steps, n_envs), dtype=torch.float32)
    turn_ended = torch.zeros((n_steps, n_envs), dtype=torch.float32)
    values = torch.zeros((n_steps, n_envs), dtype=torch.float32)

    m_np, sc_np, mk_np = vec.reset()
    next_map = torch.from_numpy(m_np)
    next_scalar = torch.from_numpy(sc_np)
    next_mask = torch.from_numpy(mk_np)
    next_done = torch.zeros(n_envs, dtype=torch.float32)

    global_step = 0
    start_time = time.perf_counter()
    recent_finishes: list[int] = []
    recent_wins: list[float] = []
    total_episodes = 0
    total_val_rejections = 0
    curve: list[dict[str, Any]] = []

    for update in range(1, num_updates + 1):
        frac = 1.0 - (update - 1.0) / max(1, num_updates)
        if ppo_cfg.anneal_lr:
            optimizer.param_groups[0]["lr"] = frac * ppo_cfg.learning_rate

        # Linearly decay optional shaping weights to 0 over `shaping_decay_fraction` of training.
        if ppo_cfg.shaping_decay_fraction > 0.0:
            progress = (update - 1.0) / max(1.0, num_updates * ppo_cfg.shaping_decay_fraction)
            shaping_scale = max(0.0, 1.0 - progress)
            vec.set_shaping_weights(
                env_spec.shape_minerals * shaping_scale,
                env_spec.shape_shade * shaping_scale,
                env_spec.shape_streak * shaping_scale,
            )

        for step in range(n_steps):
            global_step += n_envs
            obs_map[step] = next_map
            obs_scalar[step] = next_scalar
            obs_mask[step] = next_mask
            dones[step] = next_done

            with torch.no_grad():
                act, lp, _, val = model.get_action_and_value(
                    next_map, next_scalar, next_mask
                )
            values[step] = val
            actions[step] = act
            logprobs[step] = lp

            m_np, sc_np, mk_np, rew_np, term_np, trunc_np, te_np, infos = vec.step(
                act.numpy(), auto_reset=True
            )
            rewards[step] = torch.from_numpy(rew_np)
            turn_ended[step] = torch.from_numpy(te_np.astype(np.float32))
            next_done = torch.from_numpy((term_np | trunc_np).astype(np.float32))
            next_map = torch.from_numpy(m_np)
            next_scalar = torch.from_numpy(sc_np)
            next_mask = torch.from_numpy(mk_np)

            for info in infos:
                total_episodes += 1
                total_val_rejections += int(info["validation_rejections"])
                fin = info["agent_finished"]
                if fin is not None:
                    recent_finishes.append(int(fin))
                recent_wins.append(1.0 if info["won"] else (0.5 if info["tied"] else 0.0))

        # GAE with END_TURN-only discounting: gamma = gamma_turn on turn advance, 1.0 within a turn.
        with torch.no_grad():
            next_value = model.get_value(next_map, next_scalar)
            advantages = torch.zeros_like(rewards)
            last_gae = torch.zeros(n_envs, dtype=torch.float32)
            for t in reversed(range(n_steps)):
                if t == n_steps - 1:
                    next_nonterminal = 1.0 - next_done
                    next_val = next_value
                else:
                    next_nonterminal = 1.0 - dones[t + 1]
                    next_val = values[t + 1]
                step_gamma = torch.where(
                    turn_ended[t] > 0.5,
                    torch.full_like(turn_ended[t], ppo_cfg.gamma_turn),
                    torch.ones_like(turn_ended[t]),
                )
                delta = rewards[t] + step_gamma * next_val * next_nonterminal - values[t]
                last_gae = delta + step_gamma * ppo_cfg.gae_lambda * next_nonterminal * last_gae
                advantages[t] = last_gae
            returns = advantages + values

        # Flatten batch
        b_map = obs_map.reshape((-1, vec.map_channels, vec.grid_size, vec.grid_size))
        b_scalar = obs_scalar.reshape((-1, vec.scalar_dim))
        b_mask = obs_mask.reshape((-1, vec.action_dim))
        b_actions = actions.reshape(-1)
        b_logprobs = logprobs.reshape(-1)
        b_advantages = advantages.reshape(-1)
        b_returns = returns.reshape(-1)

        inds = np.arange(batch_size)
        last_pg_loss = 0.0
        last_v_loss = 0.0
        last_ent = 0.0
        for _ in range(ppo_cfg.update_epochs):
            np.random.shuffle(inds)
            for start in range(0, batch_size, minibatch_size):
                mb = inds[start : start + minibatch_size]
                _, new_lp, ent, new_val = model.get_action_and_value(
                    b_map[mb], b_scalar[mb], b_mask[mb], b_actions[mb]
                )
                logratio = new_lp - b_logprobs[mb]
                ratio = logratio.exp()

                mb_adv = b_advantages[mb]
                mb_adv = (mb_adv - mb_adv.mean()) / (mb_adv.std() + 1e-8)

                pg1 = -mb_adv * ratio
                pg2 = -mb_adv * torch.clamp(ratio, 1.0 - ppo_cfg.clip_coef, 1.0 + ppo_cfg.clip_coef)
                pg_loss = torch.max(pg1, pg2).mean()
                v_loss = 0.5 * ((new_val - b_returns[mb]) ** 2).mean()
                ent_loss = ent.mean()
                loss = pg_loss - ppo_cfg.ent_coef * ent_loss + ppo_cfg.vf_coef * v_loss

                optimizer.zero_grad()
                loss.backward()
                nn.utils.clip_grad_norm_(model.parameters(), ppo_cfg.max_grad_norm)
                optimizer.step()

                last_pg_loss = float(pg_loss.item())
                last_v_loss = float(v_loss.item())
                last_ent = float(ent_loss.item())

        if update % max(1, ppo_cfg.log_interval) == 0 or update == num_updates:
            elapsed = max(1e-6, time.perf_counter() - start_time)
            sps = global_step / elapsed
            win_rate = float(np.mean(recent_wins[-50:])) if recent_wins else 0.0
            mean_fin = float(np.mean(recent_finishes[-50:])) if recent_finishes else None
            point = {
                "update": update,
                "global_step": global_step,
                "sps": round(sps, 1),
                "episodes": total_episodes,
                "win_rate_recent": round(win_rate, 4),
                "mean_finish_recent": round(mean_fin, 2) if mean_fin is not None else None,
                "pg_loss": round(last_pg_loss, 5),
                "v_loss": round(last_v_loss, 5),
                "entropy": round(last_ent, 4),
            }
            curve.append(point)
            print(
                f"[update {update}/{num_updates}] step={global_step} sps={sps:.0f} "
                f"eps={total_episodes} win={win_rate:.2%} fin={mean_fin} ent={last_ent:.3f}",
                flush=True,
            )

    ckpt_dir = Path(ppo_cfg.checkpoint_dir)
    ckpt_dir.mkdir(parents=True, exist_ok=True)
    ckpt_path = ckpt_dir / f"ppo_{env_spec.agent_superpower}_vs_{env_spec.opponent_difficulty}_s{ppo_cfg.seed}.pt"
    torch.save(
        {
            "model": model.state_dict(),
            "env_spec": asdict(env_spec),
            "ppo_cfg": asdict(ppo_cfg),
            "git_commit": _git_commit(),
        },
        ckpt_path,
    )

    summary = {
        "git_commit": _git_commit(),
        "param_count": model.param_count(),
        "global_steps": global_step,
        "elapsed_sec": round(time.perf_counter() - start_time, 2),
        "total_episodes": total_episodes,
        "total_validation_rejections": total_val_rejections,
        "checkpoint": str(ckpt_path),
        "env_spec": asdict(env_spec),
        "ppo_cfg": asdict(ppo_cfg),
        "curve": curve,
    }
    if ppo_cfg.report_path:
        rp = Path(ppo_cfg.report_path)
        rp.parent.mkdir(parents=True, exist_ok=True)
        rp.write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return summary
