"""CLI entry point for YAML-configured PPO training (RL.3, RL.4)."""

from __future__ import annotations

import argparse
from pathlib import Path
from typing import Any

import yaml

from ad2028_rl.env import EnvSpec
from ad2028_rl.ppo import PPOConfig, train_ppo


def load_yaml_config(path: str | Path) -> tuple[EnvSpec, PPOConfig, str | None]:
    raw: dict[str, Any] = yaml.safe_load(Path(path).read_text(encoding="utf-8")) or {}
    env_dict = raw.get("env", {})
    ppo_dict = raw.get("ppo", {})
    init_ckpt = raw.get("init_checkpoint")
    return EnvSpec(**env_dict), PPOConfig(**ppo_dict), init_ckpt


def main() -> None:
    p = argparse.ArgumentParser(description="Train masked PPO for A.D. 2028 Phase 1 balance probing.")
    p.add_argument("--config", type=str, required=True, help="Path to YAML config file")
    p.add_argument("--init-checkpoint", type=str, default=None, help="Optional checkpoint to resume/curriculum from")
    p.add_argument("--total-timesteps", type=int, default=None, help="Override total_timesteps")
    p.add_argument("--seed", type=int, default=None, help="Override RNG seed")
    p.add_argument("--report", type=str, default=None, help="Override JSON report path")
    args = p.parse_args()

    env_spec, ppo_cfg, yaml_ckpt = load_yaml_config(args.config)
    if args.total_timesteps is not None:
        ppo_cfg.total_timesteps = args.total_timesteps
    if args.seed is not None:
        ppo_cfg.seed = args.seed
    if args.report is not None:
        ppo_cfg.report_path = args.report

    init_ckpt = args.init_checkpoint or yaml_ckpt
    summary = train_ppo(env_spec, ppo_cfg, init_checkpoint=init_ckpt)
    print(
        f"Done: steps={summary['global_steps']} elapsed={summary['elapsed_sec']}s "
        f"params={summary['param_count']} val_rej={summary['total_validation_rejections']} "
        f"ckpt={summary['checkpoint']}"
    )


if __name__ == "__main__":
    main()
