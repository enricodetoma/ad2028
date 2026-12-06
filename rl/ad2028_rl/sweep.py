"""Superpower sweep runner (RL.6) against a fixed opponent superpower."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
from typing import Any

import torch

import ad2028_rl_env as _rust
from ad2028_rl.env import EnvSpec
from ad2028_rl.eval import evaluate_policy, summarize_episodes
from ad2028_rl.model import SpatialActorCritic
from ad2028_rl.ppo import PPOConfig, train_ppo
from ad2028_rl.train import load_yaml_config

SUPERPOWERS = ["usa", "china", "eu", "india", "private_consortium"]


def main() -> None:
    p = argparse.ArgumentParser(description="Run RL.6 superpower parity sweep.")
    p.add_argument("--config", type=str, required=True, help="Base YAML config")
    p.add_argument("--train-seeds", type=int, nargs="+", default=[1, 2, 3])
    p.add_argument("--eval-games", type=int, default=200)
    p.add_argument("--eval-seed-start", type=int, default=60_000)
    p.add_argument("--fixed-opponent-sp", type=str, default="usa")
    p.add_argument("--out-json", type=str, default="reports/superpower_sweep.json")
    args = p.parse_args()

    base_env, base_ppo, _ = load_yaml_config(args.config)
    eval_seeds = list(range(args.eval_seed_start, args.eval_seed_start + args.eval_games))
    rows: list[dict[str, Any]] = []

    for sp in SUPERPOWERS:
        all_agent_eps: list[dict[str, Any]] = []
        for s in args.train_seeds:
            env_spec = EnvSpec(
                **{
                    **base_env.__dict__,
                    "agent_superpower": sp,
                    "opponent_superpower": args.fixed_opponent_sp,
                }
            )
            ppo_cfg = PPOConfig(**{**base_ppo.__dict__, "seed": s, "report_path": None})
            res = train_ppo(env_spec, ppo_cfg)
            ckpt = torch.load(res["checkpoint"], map_location="cpu", weights_only=True)
            model = SpatialActorCritic(
                radius=env_spec.radius,
                conv_channels=ppo_cfg.conv_channels,
                scalar_hidden=ppo_cfg.scalar_hidden,
            )
            model.load_state_dict(ckpt["model"])
            model.eval()
            all_agent_eps.extend(evaluate_policy(model, env_spec, eval_seeds, deterministic=True))

        scripted_eps = _rust.eval_scripted_batch(
            seeds=eval_seeds,
            radius=base_env.radius,
            max_turns=base_env.max_turns,
            seat0_superpower=sp,
            seat1_superpower=args.fixed_opponent_sp,
            seat0_difficulty=base_env.opponent_difficulty,
            seat1_difficulty=base_env.opponent_difficulty,
            asi_enabled=base_env.asi_enabled,
            asi_crisis=base_env.asi_crisis,
        )
        rows.append(
            {
                "superpower": sp,
                "fixed_opponent": args.fixed_opponent_sp,
                "train_seeds": args.train_seeds,
                "agent": summarize_episodes(all_agent_eps),
                "scripted": summarize_episodes(scripted_eps),
            }
        )

    out_path = Path(args.out_json)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps({"rows": rows}, indent=2), encoding="utf-8")
    print(f"Wrote superpower sweep report to {out_path}")


if __name__ == "__main__":
    main()
