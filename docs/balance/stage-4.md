# Stage 4 balance pass (step 4.3) — AI-only measurement

Status: **measured, not tuned.** This pass records where the game stands after the Stage 3–5 rule changes (conflict rules, diplomacy, Mars slice, `RULES_VERSION` 7)
against the Stage 4 exit numbers. It uses only our own AI, so it says nothing about human play; the real 4.3 pass needs the playtests of 4.14.
Phase 1 behaviour did not change with the Mars work (the nightly baseline `docs/balance/baseline.json` still passes).

Reproduce: `cargo run -p ad2028-sim --release -- --games 400 --players 2,4,8 --difficulty normal --seed 42 --jobs auto`

## Results (normal AI, 400 games per row)

| Players | Seats finishing Phase 1 | Finish turn min / p50 / p90 | Climate level reached (0/1/2/3 games) | Shortages | Rejected orders |
| ------- | ----------------------- | --------------------------- | ------------------------------------- | --------- | --------------- |
| 2       | 97 %                    | 97 / 139 / 159              | 0 / 215 / 166 / 19                    | 0         | 0.9 %           |
| 4       | 98 %                    | 82 / 122 / 147              | 0 / 376 / 24 / 0                      | 0         | 1.0 %           |
| 8       | 95 %                    | 75 / 112 / 132              | 0 / 400 / 0 / 0                       | 0         | 1.4 %           |

Share of games where somebody becomes the Martian Pioneer first, per superpower index (4 players, fair share 25 %): 25 / 24 / 25 / **32** %.
Mean finish turn per superpower at 4 players: 128 / 128 / 129 / 130 (the spread in speed is small; the pioneer share is what differs).

## Against the exit numbers

| Exit number (`docs/stage-4-plan.md` 4.3)                     | Measured                                                                                           | Met?   |
| ------------------------------------------------------------ | -------------------------------------------------------------------------------------------------- | ------ |
| Every superpower within ±5 % of its fair share               | superpower 3 wins the pioneer race in 32 % of 4-player games (+7 points); the others are within 1  | **no** |
| ≥ 95 % of default games have a finisher between turn 100–150 | first finisher of each game, 400 games: 91 % (2 players), 89 % (4), 35 % (8; p50 is 97, too early) | **no** |
| Ignoring L1 is punished but not hopeless                     | climate level ≥ 1 in every game; level 2–3 only at 2 players; nobody is eliminated                 | yes    |
| Phase 1 length in the target window                          | 2 players run long (p50 139, p90 159); 4 and 8 players fit                                         | partly |

## What to do next

1. The sim now prints the first finisher's turn and the share of games inside turn 100–150 (`first finisher:` line). Still to add: the pioneer share with a confidence interval.
2. Games with many players finish too early (8 players: p50 97) and two-player games run long; look at that together with superpower 3's perk table (`data/superpowers.rs`) before changing anything else; one small step, then re-run this table.
3. Re-measure after human playtests: the AI does not use diplomacy proposals, sabotage or Mars well, so none of this covers those systems.
