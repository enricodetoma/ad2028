"""Head-to-head superpower table with the scripted AI (both seats, all 25 pairings).

Usage (from rl/, with the extension built): python scripts/superpower_pairs.py [easy|normal|hard]

A game is won by the first seat to finish Phase 1; same-turn finishes and games where nobody
finishes count as half a point. The second table averages both seat orders, so seat bias cancels.
"""

from __future__ import annotations

import statistics as st
import sys

import ad2028_rl_env as rust

SUPERPOWERS = ["usa", "china", "eu", "india", "private_consortium"]
SEEDS = list(range(70_000, 70_300))
RADIUS = 24
MAX_TURNS = 300


def score(seat0: str, seat1: str, difficulty: str) -> float:
    eps = rust.eval_scripted_batch(
        seeds=SEEDS,
        radius=RADIUS,
        max_turns=MAX_TURNS,
        seat0_superpower=seat0,
        seat1_superpower=seat1,
        seat0_difficulty=difficulty,
        seat1_difficulty=difficulty,
    )
    pts = 0.0
    for ep in eps:
        a, b = ep["agent_finished"], ep["opponent_finished"]
        if a is not None and (b is None or a < b):
            pts += 1.0
        elif (a is not None and a == b) or (a is None and b is None):
            pts += 0.5
    return pts / len(eps)


def main() -> None:
    difficulty = sys.argv[1] if len(sys.argv) > 1 else "hard"
    table = {(a, b): score(a, b, difficulty) for a in SUPERPOWERS for b in SUPERPOWERS}
    print(f"seat 0 score vs seat 1 ({difficulty} vs {difficulty}, {len(SEEDS)} seeds, radius {RADIUS})")
    for a in SUPERPOWERS:
        print(f"{a:>18} " + " ".join(f"{table[(a, b)]:6.1%}" for b in SUPERPOWERS))
    print("average over both seat orders (mean, then per opponent):")
    for a in SUPERPOWERS:
        row = [(table[(a, b)] + 1.0 - table[(b, a)]) / 2.0 for b in SUPERPOWERS]
        print(f"{a:>18} {st.mean(row):6.1%}  " + " ".join(f"{v:6.1%}" for v in row))


if __name__ == "__main__":
    main()
