"""Behaviour-cloning warm start from the scripted AI (DAgger-style), before PPO.

Pure PPO from a random policy never completes a Phase 1 goal in 300 turns (the reward is
too sparse), so the policy is first trained to imitate `ad2028_ai::decide` through the
same action interface (`Ad2028VecEnv.expert_actions`). Each step executes the expert
action with probability `beta` (annealed from `beta_start` to `beta_end`) and the
learner's own sample otherwise, and every visited state is labelled with the expert
action, so the learner also sees (and is corrected on) states its own mistakes lead to.
The value head is trained on GAE returns of the true env reward at the same time, so PPO
starts with a useful critic. The checkpoint has the PPO format and is loaded with
`ad2028_rl.train --init-checkpoint`.
"""

from __future__ import annotations

import argparse
import json
import time
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

import numpy as np
import torch
import torch.nn as nn
import yaml

from ad2028_rl.env import Ad2028VecEnv, EnvSpec
from ad2028_rl.model import SpatialActorCritic
from ad2028_rl.ppo import PPOConfig, _git_commit
from ad2028_rl.train import load_yaml_config


@dataclass
class BCConfig:
    total_timesteps: int = 200_000
    num_steps: int = 64
    learning_rate: float = 1e-3
    update_epochs: int = 2
    num_minibatches: int = 4
    vf_coef: float = 0.5
    max_grad_norm: float = 0.5
    # Probability of executing the expert action (else the learner's sample), annealed linearly.
    beta_start: float = 1.0
    beta_end: float = 0.3
    log_interval: int = 5
    checkpoint_path: str | None = None
    report_path: str | None = None


def load_bc_config(path: str | Path) -> BCConfig:
    raw: dict[str, Any] = yaml.safe_load(Path(path).read_text(encoding="utf-8")) or {}
    return BCConfig(**raw.get("bc", {}))


def train_bc(env_spec: EnvSpec, ppo_cfg: PPOConfig, bc_cfg: BCConfig) -> dict[str, Any]:
    """Imitates the scripted expert and returns a summary with the checkpoint path."""
    torch.set_num_threads(max(1, ppo_cfg.torch_threads))
    rng = np.random.default_rng(ppo_cfg.seed)
    torch.manual_seed(ppo_cfg.seed)

    vec = Ad2028VecEnv(env_spec)
    model = SpatialActorCritic(
        radius=vec.radius,
        map_channels=vec.map_channels,
        scalar_dim=vec.scalar_dim,
        conv_channels=ppo_cfg.conv_channels,
        scalar_hidden=ppo_cfg.scalar_hidden,
    )
    optimizer = torch.optim.Adam(model.parameters(), lr=bc_cfg.learning_rate, eps=1e-5)

    n_envs, n_steps = vec.num_envs, bc_cfg.num_steps
    batch_size = n_envs * n_steps
    minibatch_size = max(1, batch_size // bc_cfg.num_minibatches)
    num_updates = max(1, bc_cfg.total_timesteps // batch_size)

    obs_map = torch.zeros((n_steps, n_envs, vec.map_channels, vec.grid_size, vec.grid_size))
    obs_scalar = torch.zeros((n_steps, n_envs, vec.scalar_dim))
    obs_mask = torch.zeros((n_steps, n_envs, vec.action_dim), dtype=torch.bool)
    expert = torch.zeros((n_steps, n_envs), dtype=torch.long)
    rewards = torch.zeros((n_steps, n_envs))
    dones = torch.zeros((n_steps, n_envs))
    turn_ended = torch.zeros((n_steps, n_envs))
    values = torch.zeros((n_steps, n_envs))

    m_np, sc_np, mk_np = vec.reset()
    next_done = torch.zeros(n_envs)
    global_step = 0
    start = time.perf_counter()
    recent_fin: list[int] = []
    recent_done: list[float] = []
    total_episodes = 0
    total_val_rej = 0
    curve: list[dict[str, Any]] = []
    last_ce = last_v = last_acc = 0.0

    for update in range(1, num_updates + 1):
        frac = (update - 1.0) / max(1, num_updates - 1)
        beta = bc_cfg.beta_start + frac * (bc_cfg.beta_end - bc_cfg.beta_start)
        optimizer.param_groups[0]["lr"] = (1.0 - 0.9 * frac) * bc_cfg.learning_rate
        n_expert_exec = 0

        for step in range(n_steps):
            global_step += n_envs
            obs_map[step] = torch.from_numpy(m_np)
            obs_scalar[step] = torch.from_numpy(sc_np)
            obs_mask[step] = torch.from_numpy(mk_np)
            dones[step] = next_done
            exp_np = vec.expert_actions()
            expert[step] = torch.from_numpy(exp_np)

            with torch.no_grad():
                act, _, _, val = model.get_action_and_value(
                    obs_map[step], obs_scalar[step], obs_mask[step]
                )
            values[step] = val
            use_expert = rng.random(n_envs) < beta
            n_expert_exec += int(use_expert.sum())
            exec_np = np.where(use_expert, exp_np, act.numpy())

            m_np, sc_np, mk_np, rew_np, term_np, trunc_np, te_np, infos = vec.step(
                exec_np, auto_reset=True
            )
            rewards[step] = torch.from_numpy(rew_np)
            turn_ended[step] = torch.from_numpy(te_np.astype(np.float32))
            next_done = torch.from_numpy((term_np | trunc_np).astype(np.float32))
            for info in infos:
                total_episodes += 1
                total_val_rej += int(info["validation_rejections"])
                fin = info["agent_finished"]
                recent_done.append(1.0 if fin is not None else 0.0)
                if fin is not None:
                    recent_fin.append(int(fin))

        # Value targets: GAE returns of the env reward under the behaviour policy.
        with torch.no_grad():
            next_val = model.get_value(
                torch.from_numpy(m_np), torch.from_numpy(sc_np)
            )
            adv = torch.zeros_like(rewards)
            last = torch.zeros(n_envs)
            for t in reversed(range(n_steps)):
                nonterm = 1.0 - (next_done if t == n_steps - 1 else dones[t + 1])
                nv = next_val if t == n_steps - 1 else values[t + 1]
                gamma = torch.where(
                    turn_ended[t] > 0.5,
                    torch.full_like(turn_ended[t], ppo_cfg.gamma_turn),
                    torch.ones_like(turn_ended[t]),
                )
                delta = rewards[t] + gamma * nv * nonterm - values[t]
                last = delta + gamma * ppo_cfg.gae_lambda * nonterm * last
                adv[t] = last
            returns = (adv + values).reshape(-1)

        b_map = obs_map.reshape((-1, vec.map_channels, vec.grid_size, vec.grid_size))
        b_scalar = obs_scalar.reshape((-1, vec.scalar_dim))
        b_mask = obs_mask.reshape((-1, vec.action_dim))
        b_expert = expert.reshape(-1)
        inds = np.arange(batch_size)
        for _ in range(bc_cfg.update_epochs):
            rng.shuffle(inds)
            for s in range(0, batch_size, minibatch_size):
                mb = inds[s : s + minibatch_size]
                logits, new_val = model.forward_logits_and_value(b_map[mb], b_scalar[mb])
                logits = logits.masked_fill(~b_mask[mb], -1e8)
                ce = nn.functional.cross_entropy(logits, b_expert[mb])
                v_loss = 0.5 * ((new_val - returns[mb]) ** 2).mean()
                loss = ce + bc_cfg.vf_coef * v_loss
                optimizer.zero_grad()
                loss.backward()
                nn.utils.clip_grad_norm_(model.parameters(), bc_cfg.max_grad_norm)
                optimizer.step()
                last_ce = float(ce.item())
                last_v = float(v_loss.item())
                last_acc = float((logits.argmax(-1) == b_expert[mb]).float().mean().item())

        if update % max(1, bc_cfg.log_interval) == 0 or update == num_updates:
            sps = global_step / max(1e-6, time.perf_counter() - start)
            done_rate = float(np.mean(recent_done[-50:])) if recent_done else 0.0
            mean_fin = float(np.mean(recent_fin[-50:])) if recent_fin else None
            point = {
                "update": update,
                "global_step": global_step,
                "beta": round(beta, 3),
                "expert_exec_frac": round(n_expert_exec / batch_size, 3),
                "episodes": total_episodes,
                "finish_rate_recent": round(done_rate, 4),
                "mean_finish_recent": round(mean_fin, 2) if mean_fin is not None else None,
                "ce": round(last_ce, 4),
                "acc": round(last_acc, 4),
                "v_loss": round(last_v, 5),
            }
            curve.append(point)
            print(
                f"[bc {update}/{num_updates}] step={global_step} sps={sps:.0f} beta={beta:.2f} "
                f"eps={total_episodes} finish={done_rate:.0%} fin={mean_fin} "
                f"ce={last_ce:.3f} acc={last_acc:.2%} v={last_v:.4f}",
                flush=True,
            )

    ckpt_path = Path(
        bc_cfg.checkpoint_path
        or Path(ppo_cfg.checkpoint_dir)
        / f"bc_{env_spec.agent_superpower}_{env_spec.expert_difficulty}_s{ppo_cfg.seed}.pt"
    )
    ckpt_path.parent.mkdir(parents=True, exist_ok=True)
    torch.save(
        {
            "model": model.state_dict(),
            "env_spec": asdict(env_spec),
            "ppo_cfg": asdict(ppo_cfg),
            "bc_cfg": asdict(bc_cfg),
            "git_commit": _git_commit(),
        },
        ckpt_path,
    )
    summary = {
        "git_commit": _git_commit(),
        "global_steps": global_step,
        "elapsed_sec": round(time.perf_counter() - start, 2),
        "total_episodes": total_episodes,
        "total_validation_rejections": total_val_rej,
        "checkpoint": str(ckpt_path),
        "env_spec": asdict(env_spec),
        "bc_cfg": asdict(bc_cfg),
        "curve": curve,
    }
    if bc_cfg.report_path:
        rp = Path(bc_cfg.report_path)
        rp.parent.mkdir(parents=True, exist_ok=True)
        rp.write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return summary


def main() -> None:
    p = argparse.ArgumentParser(description="Behaviour-cloning warm start from the scripted AI.")
    p.add_argument("--config", type=str, required=True, help="YAML config (env, ppo, bc blocks)")
    p.add_argument("--total-timesteps", type=int, default=None, help="Override bc.total_timesteps")
    args = p.parse_args()
    env_spec, ppo_cfg, _ = load_yaml_config(args.config)
    bc_cfg = load_bc_config(args.config)
    if args.total_timesteps is not None:
        bc_cfg.total_timesteps = args.total_timesteps
    summary = train_bc(env_spec, ppo_cfg, bc_cfg)
    print(
        f"Done: steps={summary['global_steps']} elapsed={summary['elapsed_sec']}s "
        f"val_rej={summary['total_validation_rejections']} ckpt={summary['checkpoint']}"
    )


if __name__ == "__main__":
    main()
