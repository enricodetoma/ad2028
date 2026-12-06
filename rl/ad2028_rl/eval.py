"""Held-out evaluation and side-by-side scripted-AI comparison (§8)."""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
from typing import Any

import numpy as np
import torch

import ad2028_rl_env as _rust
from ad2028_rl.env import Ad2028VecEnv, EnvSpec
from ad2028_rl.model import SpatialActorCritic

GOAL_NAMES = ["closed_loop", "mass_driver", "solar_shield", "cislunar_shipyard"]
BUILD_NAMES = [
    "outpost",
    "habitat",
    "solar_array",
    "ice_miner",
    "electrolyzer",
    "greenhouse",
    "regolith_mine",
    "he3_extractor",
    "factory",
    "launchpad",
    "mass_driver",
    "shipyard",
    "compute_core",
    "point_defense",
]


def _ci95(values: list[float]) -> tuple[float, float] | None:
    if not values:
        return None
    arr = np.asarray(values, dtype=np.float64)
    mean = float(arr.mean())
    if len(arr) < 2:
        return (round(mean, 2), 0.0)
    se = float(arr.std(ddof=1)) / math.sqrt(len(arr))
    return (round(mean, 2), round(1.96 * se, 2))


def summarize_episodes(episodes: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(episodes)
    finishes = [int(e["agent_finished"]) for e in episodes if e.get("agent_finished") is not None]
    wins = sum(1 for e in episodes if e.get("won"))
    ties = sum(1 for e in episodes if e.get("tied"))

    fin_stats: dict[str, Any] = {
        "completed_count": len(finishes),
        "completed_rate": round(len(finishes) / max(1, n), 4),
    }
    if finishes:
        arr = np.asarray(finishes, dtype=np.float64)
        ci = _ci95([float(x) for x in finishes])
        fin_stats.update(
            {
                "min": int(arr.min()),
                "p10": round(float(np.percentile(arr, 10)), 1),
                "p50": round(float(np.percentile(arr, 50)), 1),
                "p90": round(float(np.percentile(arr, 90)), 1),
                "mean": ci[0] if ci else None,
                "ci95": ci[1] if ci else None,
            }
        )

    goal_medians: dict[str, float | None] = {}
    for gi, name in enumerate(GOAL_NAMES):
        turns = [
            int(e["goal_turns"][gi])
            for e in episodes
            if e.get("goal_turns") and e["goal_turns"][gi] is not None
        ]
        goal_medians[name] = round(float(np.median(turns)), 1) if turns else None

    out: dict[str, Any] = {
        "games": n,
        "win_rate": round((wins + 0.5 * ties) / max(1, n), 4),
        "wins": wins,
        "ties": ties,
        "finish_turn": fin_stats,
        "goal_p50_turn": goal_medians,
        "shortages_mean": round(float(np.mean([e.get("shortages", 0) for e in episodes])), 2)
        if n
        else 0.0,
        "anomaly_peak_mean": round(
            float(np.mean([e.get("anomaly_peak", 0) for e in episodes])), 1
        )
        if n
        else 0.0,
        "climate_level_max_mean": round(
            float(np.mean([e.get("climate_level_max", 0) for e in episodes])), 2
        )
        if n
        else 0.0,
    }
    if episodes and "orders_build" in episodes[0]:
        out["orders_mean"] = {
            "build": round(float(np.mean([e["orders_build"] for e in episodes])), 2),
            "demolish": round(float(np.mean([e["orders_demolish"] for e in episodes])), 2),
            "launch": round(float(np.mean([e["orders_launch"] for e in episodes])), 2),
            "cargo": round(float(np.mean([e["orders_cargo"] for e in episodes])), 2),
        }
        build_totals = np.mean([e["builds_by_kind"] for e in episodes], axis=0)
        out["builds_per_game"] = {
            name: round(float(build_totals[i]), 2) for i, name in enumerate(BUILD_NAMES)
        }
        out["validation_rejections_total"] = int(
            sum(e["validation_rejections"] for e in episodes)
        )
        out["conflict_rejections_total"] = int(sum(e["conflict_rejections"] for e in episodes))
        if "asi_uprising" in episodes[0]:
            out["asi_discovered_rate"] = round(
                float(np.mean([1.0 if e.get("asi_discovered") else 0.0 for e in episodes])), 4
            )
            out["asi_uprising_rate"] = round(
                float(np.mean([1.0 if e.get("asi_uprising") else 0.0 for e in episodes])), 4
            )
            out["asi_total_defeat_rate"] = round(
                float(np.mean([1.0 if e.get("asi_total_defeat") else 0.0 for e in episodes])), 4
            )
            out["asi_crisis_win_rate"] = round(
                float(np.mean([1.0 if e.get("asi_crisis_won") else 0.0 for e in episodes])), 4
            )
            out["asi_bases_purged_mean"] = round(
                float(np.mean([e.get("asi_bases_purged", 0) for e in episodes])), 2
            )
            out["asi_probes_intercepted_mean"] = round(
                float(np.mean([e.get("asi_probes_intercepted", 0) for e in episodes])), 2
            )
    return out


def evaluate_policy(
    model: SpatialActorCritic | None,
    spec: EnvSpec,
    seeds: list[int],
    deterministic: bool = True,
    rng_seed: int = 123,
) -> list[dict[str, Any]]:
    """Evaluates a trained policy (or random masked policy if `model is None`) on exact `seeds`."""
    eval_spec = EnvSpec(
        **{
            **spec.__dict__,
            "num_envs": min(spec.num_envs, max(1, len(seeds))),
            "stop_on_opponent_finish": False,
        }
    )
    vec = Ad2028VecEnv(eval_spec)
    rng = np.random.default_rng(rng_seed)
    results: list[dict[str, Any]] = []

    for offset in range(0, len(seeds), vec.num_envs):
        batch_seeds = seeds[offset : offset + vec.num_envs]
        active = len(batch_seeds)
        padded = batch_seeds + [batch_seeds[-1]] * (vec.num_envs - active)
        m_np, sc_np, mk_np = vec.reset(padded)
        done_flags = [False] * active
        collected: dict[int, dict[str, Any]] = {}

        while not all(done_flags):
            if model is None:
                acts = np.empty(vec.num_envs, dtype=np.int64)
                for i in range(vec.num_envs):
                    legal = np.flatnonzero(mk_np[i])
                    acts[i] = int(rng.choice(legal))
            else:
                with torch.no_grad():
                    act_t, _, _, _ = model.get_action_and_value(
                        torch.from_numpy(m_np),
                        torch.from_numpy(sc_np),
                        torch.from_numpy(mk_np),
                        deterministic=deterministic,
                    )
                acts = act_t.numpy()

            m_np, sc_np, mk_np, _, _, _, _, infos = vec.step(acts, auto_reset=False)
            for info in infos:
                idx = int(info["env_idx"])
                if idx < active and not done_flags[idx]:
                    done_flags[idx] = True
                    collected[idx] = info

        for i in range(active):
            results.append(collected[i])
    return results


def format_markdown_report(report: dict[str, Any]) -> str:
    rl = report["agent"]
    sc = report["scripted_baseline"]
    rl_f = rl["finish_turn"]
    sc_f = sc["finish_turn"]
    lines = [
        "# RL Balance Probe Evaluation",
        "",
        f"- **Checkpoint:** `{report.get('checkpoint', 'random')}`",
        f"- **Held-out seeds:** `{report['seed_start']}..{report['seed_start'] + report['num_games']}` ({report['num_games']} games)",
        f"- **Matchup:** `{report['agent_superpower']}` vs `{report['opponent_superpower']}` ({report['opponent_difficulty']})",
        "",
        "| Metric | RL Agent | Scripted AI (same seeds) |",
        "|---|---:|---:|",
        f"| Win rate | {rl['win_rate']:.1%} | {sc['win_rate']:.1%} |",
        f"| Phase 1 completion rate | {rl_f['completed_rate']:.1%} | {sc_f['completed_rate']:.1%} |",
        f"| Finish turn min / p10 / p50 / p90 | {rl_f.get('min')} / {rl_f.get('p10')} / {rl_f.get('p50')} / {rl_f.get('p90')} | {sc_f.get('min')} / {sc_f.get('p10')} / {sc_f.get('p50')} / {sc_f.get('p90')} |",
        f"| Mean finish ± 95% CI | {rl_f.get('mean')} ± {rl_f.get('ci95')} | {sc_f.get('mean')} ± {sc_f.get('ci95')} |",
        f"| Mean shortages | {rl['shortages_mean']} | {sc['shortages_mean']} |",
        f"| Mean anomaly peak | {rl['anomaly_peak_mean']} | {sc['anomaly_peak_mean']} |",
        "",
        "## Goal completion p50 turns",
        "",
        "| Goal | RL Agent | Scripted AI |",
        "|---|---:|---:|",
    ]
    for g in GOAL_NAMES:
        lines.append(
            f"| `{g}` | {rl['goal_p50_turn'].get(g)} | {sc['goal_p50_turn'].get(g)} |"
        )
    return "\n".join(lines) + "\n"


def main() -> None:
    p = argparse.ArgumentParser(description="Evaluate an RL checkpoint vs scripted AI on held-out seeds.")
    p.add_argument("--checkpoint", type=str, default=None, help="Path to .pt checkpoint (omit for random masked baseline)")
    p.add_argument("--games", type=int, default=200)
    p.add_argument("--seed-start", type=int, default=50_000)
    p.add_argument("--opponent", type=str, default="normal", choices=["easy", "normal", "hard"])
    p.add_argument("--scripted-baseline", type=str, default="normal", choices=["easy", "normal", "hard"])
    p.add_argument("--radius", type=int, default=24)
    p.add_argument("--max-turns", type=int, default=300)
    p.add_argument("--num-envs", type=int, default=8)
    p.add_argument("--agent-sp", type=str, default="usa")
    p.add_argument("--opp-sp", type=str, default="usa")
    p.add_argument("--asi-enabled", action="store_true")
    p.add_argument("--asi-crisis", action="store_true")
    p.add_argument("--out-json", type=str, default=None)
    p.add_argument("--out-md", type=str, default=None)
    p.add_argument(
        "--sample",
        action="store_true",
        help="Sample actions from the policy instead of argmax (BC-initialised policies need it)",
    )
    args = p.parse_args()

    model: SpatialActorCritic | None = None
    spec = EnvSpec(
        num_envs=args.num_envs,
        radius=args.radius,
        max_turns=args.max_turns,
        agent_superpower=args.agent_sp,
        opponent_superpower=args.opp_sp,
        opponent_difficulty=args.opponent,
        asi_enabled=bool(args.asi_enabled or args.asi_crisis),
        asi_crisis=bool(args.asi_crisis),
    )
    if args.checkpoint:
        ckpt = torch.load(args.checkpoint, map_location="cpu", weights_only=True)
        saved_env = ckpt["env_spec"]
        saved_ppo = ckpt["ppo_cfg"]
        spec = EnvSpec(
            num_envs=args.num_envs,
            radius=saved_env["radius"],
            max_turns=saved_env["max_turns"],
            agent_superpower=args.agent_sp or saved_env["agent_superpower"],
            opponent_superpower=args.opp_sp or saved_env["opponent_superpower"],
            opponent_difficulty=args.opponent,
            asi_enabled=bool(
                args.asi_enabled or args.asi_crisis or saved_env.get("asi_enabled", False)
            ),
            asi_crisis=bool(args.asi_crisis or saved_env.get("asi_crisis", False)),
        )
        model = SpatialActorCritic(
            radius=spec.radius,
            conv_channels=saved_ppo["conv_channels"],
            scalar_hidden=saved_ppo["scalar_hidden"],
        )
        model.load_state_dict(ckpt["model"])
        model.eval()

    seeds = list(range(args.seed_start, args.seed_start + args.games))
    agent_eps = evaluate_policy(model, spec, seeds, deterministic=not args.sample)
    scripted_eps = _rust.eval_scripted_batch(
        seeds=seeds,
        radius=spec.radius,
        max_turns=spec.max_turns,
        seat0_superpower=spec.agent_superpower,
        seat1_superpower=spec.opponent_superpower,
        seat0_difficulty=args.scripted_baseline,
        seat1_difficulty=args.opponent,
        asi_enabled=spec.asi_enabled,
        asi_crisis=spec.asi_crisis,
    )

    report = {
        "checkpoint": args.checkpoint,
        "seed_start": args.seed_start,
        "num_games": args.games,
        "agent_superpower": spec.agent_superpower,
        "opponent_superpower": spec.opponent_superpower,
        "opponent_difficulty": spec.opponent_difficulty,
        "agent": summarize_episodes(agent_eps),
        "scripted_baseline": summarize_episodes(scripted_eps),
    }

    md = format_markdown_report(report)
    print(md)
    if args.out_json:
        Path(args.out_json).parent.mkdir(parents=True, exist_ok=True)
        Path(args.out_json).write_text(json.dumps(report, indent=2), encoding="utf-8")
    if args.out_md:
        Path(args.out_md).parent.mkdir(parents=True, exist_ok=True)
        Path(args.out_md).write_text(md, encoding="utf-8")


if __name__ == "__main__":
    main()
