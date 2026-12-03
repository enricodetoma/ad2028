# Superpower balance — scripted AI vs RL agent (Phase 1)

Status: **measured, then tuned** (2026-12-03). Sections 1–2 are the measurement at `RULES_VERSION` 11 (commit `c5d35f1`);
section 0 records what changed afterwards (`RULES_VERSION` 12). It compares how the five superpowers do when played by the scripted AI (`crates/ai`)
and by the RL balance probe (`rl/`, BC warm start + PPO). Both are machine players; human play is still unmeasured.

## 0. Changes made (`RULES_VERSION` 12, 2026-12-03)

**Hard AI learns the RL route (`AiParams::phase1_rush`, hard preset only).** Easy and normal are unchanged, so the committed 4-player baselines still pass.
The rush opening (until 8 mines and 4 habitats, at most 32 turns) lives off the starting life-support stock (a deficit is fixed only when a resource would run dry
within 12 turns), founds outposts towards mineral deposits, and builds mines first (Minerals are the first bottleneck), then habitats (Credits are the next one);
industry waits for the end of the opening, then the Mass Driver and Shipyard. It may order two more lunar builds a turn than before.
Two placement bugs that the rush exposed are fixed for it: a structure ordered this turn no longer counts for build range (the engine rejects such orders as `OutOfRange`),
and an exploration outpost no longer lands on the deposit it is reaching for. The opening never ends on affordability, so extra starting resources grow the economy
(an earlier version ended it at the first Factory, and then a bigger starting bonus made the AI *slower*).
China needed no special rule: once the AI builds continuously, China's one-turn construction bonus pays off by itself.

| Hard AI, 2 players (USA vs China, seed 42) | Before | After |
|---|---:|---:|
| Finish turn p50 / p90 | 95 / 127 (1000 games) | 78 / 115 (400 games) |
| Goal p50: closed loop / shield / mass driver / shipyard | 7 / 49 / 69 / 95 | 38 / 51 / 66 / 78 |
| Rejected orders | 287 in 117 837 | 18 in ~56 000 |

For comparison, the fine-tuned RL agent reaches the same goals at about 38 / 54 / 66 / 76.

**Private Consortium starting bonus +400 Credits / +40 Minerals → +250 / +20** (`data/superpowers.rs`; its Mars and Titan perks are unchanged).
With the old AI the bonus looked too strong; with the improved AI it is worth much less, so the cut is moderate.

| Hard vs hard, 300 seeds per pairing, both seat orders | Old AI, old bonus | New AI, old bonus | New AI, new bonus |
|---|---:|---:|---:|
| USA | 43.6 % | 50.1 % | 50.9 % |
| China | **34.4 %** | 47.8 % | 48.6 % |
| EU | 47.9 % | 48.2 % | 49.1 % |
| India | 55.2 % | 50.4 % | 51.1 % |
| Private Consortium | **68.8 %** | 53.4 % | 50.3 % |

5 players, hard, 1000 games: pioneer share 19 / 19 / 21 / 25 / 20 % (USA / China / EU / India / Consortium; it was 15 / 6 / 18 / 28 / 43 %).
India is at the edge of the ±5 % band; leave it until more data. The new 5-player hard baseline (`docs/balance/baseline-5p.json`, nightly) has every superpower's mean
finish turn at 75.

RL check of the cut (Private Consortium agent fine-tuned 200k PPO steps from the same USA agent under the new bonus, 100 held-out seeds vs easy USA):
still running when this was committed; the result will be added here. Before the cut the same setup gave a median finish of 69.5 (mean 73.3 ± 3.6),
against 75–76 for USA, EU and India.

Golden hash `GOLDEN_SCRIPTED_GAME` updated to `13_770_232_214_394_259_746` (the rules version is part of the state hash); old saves are refused by design.

Still open: the normal AI has the same build-range bug (it occasionally orders a building next to an outpost ordered the same turn); it was left alone so the committed
baselines stay valid. Human playtests remain the real test.

## Summary of the measurement at `RULES_VERSION` 11

1. **Private Consortium is too strong.** It is the fastest superpower with both kinds of player: first finisher in 43 % of 5-player scripted games (fair share 20 %),
   69 % average head-to-head score, and the fastest RL median finish (turn 69.5). With the scripted AI it builds the Mass Driver about 20 turns earlier than the others.
   Its perks (more starting Credits, stronger propellant/reactor output) are the first thing to scale back.
2. **China is not weak; the scripted AI plays it badly.** It is last with the scripted AI (34 % head-to-head, 6 % pioneer share at 5 players)
   but ties for first with a fine-tuned RL agent (median turn 71). Buffing China from the scripted numbers would make it too strong for good players;
   the fix belongs in the AI (it does not exploit the one-turn construction bonus).
3. **USA, EU and India are close** (RL median 75–76), 4–6 turns behind the top two.
4. **The two players rank the superpowers differently**, so tuning against the scripted AI alone gives a wrong signal. The Stage 4 fairness check (`stage-4.md`)
   ran at 4 players, where seats take superpowers 0–3, so **Private Consortium was never in it**.
5. **The scripted AI is far from optimal.** The RL agent finishes Phase 1 about 27 turns earlier (median 76 vs 103 for scripted hard on the same seeds) by delaying
   the closed loop (turn ~37 instead of 7) and building the Mass Driver and Shipyard first. That route is open to human players too.

## 1. Scripted AI

### 5 players, hard (1000 games, `--seed 42`)

| Superpower | Pioneer share (fair 20 %) | Mean finish turn |
|---|---:|---:|
| USA | 15 % | 83 |
| China | **6 %** | 85 |
| EU | 18 % | 82 |
| India | 28 % | 84 |
| Private Consortium | **43 %** | 83 |

Mean finish turns differ by only 2–3 turns, but the pioneer race is decided by a turn or two, so a small edge becomes a large share.
At 2 players the sim seats USA against China: pioneer share 63 % vs 39 % (ties count for both).

### Head-to-head, hard vs hard (300 seeds per pairing, radius 24, both seat orders averaged)

Score = share of games won by finishing Phase 1 first (ties and no-finish games count ½). 50 % is even.

| Superpower | Average | vs USA | vs China | vs EU | vs India | vs Consortium |
|---|---:|---:|---:|---:|---:|---:|
| USA | 43.6 % | — | 61.5 % | 44.2 % | 36.5 % | 26.0 % |
| China | **34.4 %** | 38.5 % | — | 35.1 % | 28.2 % | 20.3 % |
| EU | 47.9 % | 55.8 % | 64.9 % | — | 41.1 % | 27.7 % |
| India | 55.2 % | 63.5 % | 71.8 % | 58.9 % | — | 31.7 % |
| Private Consortium | **68.8 %** | 74.0 % | 79.7 % | 72.2 % | 68.3 % | — |

Mirror matches score 43–49 % for seat 0, a small seat bias that the averaging removes.

## 2. RL agent

Setup: 2 players, radius 24, Phase 1, opponent scripted **easy** USA. Agent trained as USA (BC from scripted hard, 300k steps, then 1M PPO steps;
`rl/configs/phase1_bc.yaml`), then **fine-tuned 200k PPO steps as each superpower** (USA included, so all five get the same extra training).
Evaluated on 100 held-out seeds (50000–50099) with sampled actions; the scripted column is scripted hard playing that superpower against the same opponent and seeds.

| Superpower | RL median finish | RL mean ± 95 % CI | RL win rate | Scripted hard median |
|---|---:|---:|---:|---:|
| Private Consortium | **69.5** | 73.3 ± 3.6 | 100 % | **88.5** |
| China | **71** | 73.4 ± 2.5 | 100 % | 105 |
| India | 75 | 78.9 ± 4.9 | 100 % | 98 |
| USA | 76 | 77.6 ± 2.0 | 99 % | 101.5 |
| EU | 76 | 77.7 ± 1.7 | 100 % | 102 |

Before fine-tuning (the USA policy playing each superpower zero-shot, 50 seeds) the medians were 71 / 79 / 78.5 / 75.5 / 80.5 in the same order:
China gained the most from training as itself (−8 turns).

Goal completion, median turn (RL fine-tuned vs scripted hard):

| Superpower | Closed loop | Solar shield | Mass driver | Shipyard |
|---|---|---|---|---|
| Private Consortium | 37 / 7 | 49 / 45 | 60.5 / **58** | 69 / 88.5 |
| China | 38 / 7 | 53 / 50 | 63 / 80 | 71 / 105 |
| India | 37 / 7 | 53 / 46 | 64 / 74 | 74.5 / 98 |
| USA | 40 / 7 | 55 / 47.5 | 68 / 78 | 76 / 101.5 |
| EU | 38 / 7 | 54 / 47 | 67 / 77.5 | 76 / 102 |

## Limits

- One training seed per superpower; differences of 1–2 turns are noise, 4 or more are meaningful at these confidence intervals.
- RL trained and evaluated against **easy** only, 2 players, Phase 1 only. Mars and Titan are not covered by the RL probe.
- The RL agent ignores diplomacy and sabotage (it has no such actions), like the scripted AI.

## Suggested next steps (all three done in section 0)

1. ~~Scale back one Private Consortium perk at a time~~: starting bonus cut to +250 Credits / +20 Minerals.
2. ~~Teach the scripted AI to use China's construction bonus and the RL agent's goal order~~: `AiParams::phase1_rush` on the hard preset.
3. ~~Add a 5-player run to the nightly baseline~~: `docs/balance/baseline-5p.json` in `.github/workflows/balance.yml`.

## Reproduce

```bash
# 5-player and 2-player scripted sim
cargo run -p ad2028-sim --release -- --games 1000 --players 2,5 --difficulty hard --seed 42 --jobs auto
# head-to-head table (from rl/, extension built with `maturin develop --release`)
python scripts/superpower_pairs.py hard
# RL: BC + PPO as USA (~5 h on 16 threads), then per superpower: copy configs/phase1_bc.yaml with
# env.agent_superpower=<sp>, ppo.total_timesteps=200000, ppo.checkpoint_dir=checkpoints/ft, and run
python -m ad2028_rl.bc --config configs/phase1_bc.yaml
python -m ad2028_rl.train --config configs/phase1_bc.yaml --init-checkpoint checkpoints/bc_r24.pt
python -m ad2028_rl.train --config <sp config> --init-checkpoint checkpoints/ppo_usa_vs_easy_s42.pt
python -m ad2028_rl.eval --checkpoint checkpoints/ft/ppo_<sp>_vs_easy_s42.pt --games 100 --opponent easy \
  --scripted-baseline hard --sample --radius 24 --num-envs 16 --agent-sp <sp>
```

The eval command writes its raw report with `--out-json` (for this note: `rl/reports/eval_ft_<sp>.json`, which is gitignored and stays local).
