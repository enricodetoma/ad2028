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
At 4 players seats take superpowers 0–3, so Private Consortium is not in this table; see [`superpowers.md`](superpowers.md) for all five, with the scripted AI and the RL agent.

## Against the exit numbers

| Exit number (`docs/stage-4-plan.md` 4.3)                     | Measured                                                                                           | Met?                               |
| ------------------------------------------------------------ | -------------------------------------------------------------------------------------------------- | ---------------------------------- |
| Every superpower within ±5 % of its fair share               | before: superpower 3 (India) 32 %; after the India change below: 22–29 % on two seeds              | yes, within the noise of 600 games |
| ≥ 95 % of default games have a finisher between turn 100–150 | first finisher of each game, 400 games: 91 % (2 players), 89 % (4), 35 % (8; p50 is 97, too early) | **no**                             |
| Ignoring L1 is punished but not hopeless                     | climate level ≥ 1 in every game; level 2–3 only at 2 players; nobody is eliminated                 | yes                                |
| Phase 1 length in the target window                          | 2 players run long (p50 139, p90 159); 4 and 8 players fit                                         | partly                             |

## What to do next

1. The sim now prints the first finisher's turn and the share of games inside turn 100–150 (`first finisher:` line). Still to add: the pioneer share with a confidence interval.
2. Games with many players finish too early (8 players: p50 97) and two-player games run long; look at that together with superpower 3's perk table (`data/superpowers.rs`) before changing anything else; one small step, then re-run this table.
3. Re-measure after human playtests: the AI does not use diplomacy proposals, sabotage or Mars well, so none of this covers those systems.

## Change made: India's construction discount 5 % → 2.5 % (`RULES_VERSION` 8)

India won the pioneer race in 31–32 % of 4-player games (fair share 25 %), on two seeds with 600 games each. With a 2.5 % discount the share is 24–25 % (the other three seats
between 22 % and 29 %); with no discount it falls to 15–18 %. The cargo discount (−30 %) is unchanged. The nightly baseline still passes. Golden hash
`GOLDEN_SCRIPTED_GAME` updated to `16_278_529_435_694_849_974`; old saves are refused by design. Still open: the finish-window numbers above.

## Experiment: flattening the per-player shade quota (reverted)

Hypothesis: the window fails because the quota `ceil(warming / players)` makes small games slow and large games fast. Tried
`quota = ceil(warming * scale / (base + players))` (normal AI, 200 games per cell, `--seed 42`; share of games whose first finisher lands in turns 100–150):

| scale / base | 2 players      | 4 players      | 8 players                                |
| ------------ | -------------- | -------------- | ---------------------------------------- |
| 1 / 0 (now)  | 91 % (p50 133) | 91 % (p50 110) | 32 % (p50 96)                            |
| 1 / 2        | 95 % (p50 119) | 78 % (p50 105) | 27 % (p50 95)                            |
| 2 / 3        | 98 % (p50 127) | 92 % (p50 111) | 35 % (p50 97), only 84 % of seats finish |

Result: a base of 2–3 fixes the two-player case but does nothing for eight players, and it makes the eight-player quota heavy enough that seats stop finishing.
The eight-player problem is mostly an order statistic: the first of eight finishers is earlier than the first of two even when each seat's own mean finish turn is
similar (4 players 128, 8 players about 115). It needs a lever that slows _every_ seat as the table fills (for example a larger map for more players, or slot scarcity),
which is a design decision for the owner, not a number to nudge. The experiment was reverted; rules and `RULES_VERSION` are unchanged.

## Experiment: map radius (no rule change)

`--radius R`, normal AI, 200 games per cell, `--seed 42`; share of games whose first finisher lands in turns 100–150 (first finisher p50 in brackets).

| Radius   | 2 players  | 4 players  | 8 players  |
| -------- | ---------- | ---------- | ---------- |
| 14       | 93 % (128) | 69 % (103) | 12 % (93)  |
| 17       | 93 % (129) | 80 % (105) | 10 % (93)  |
| 20       | 90 % (130) | 83 % (106) | 22 % (94)  |
| 24 (now) | 91 % (133) | 91 % (110) | 32 % (96)  |
| 30       | –          | 92 % (112) | 53 % (100) |
| 36       | –          | 92 % (112) | 50 % (100) |
| 44       | –          | 91 % (115) | 57 % (101) |

Smaller maps make every case worse (more crowding, yet earlier finishes); larger maps help eight players up to about radius 30 and then flatten at roughly 55 %.
A bigger map alone cannot reach 95 % at eight players. What remains to try is a lever that scales with the number of players (for example per-seat costs or slot scarcity) combined
with a larger default radius for large tables; both change the rules and need an owner decision and a new baseline.

## Early-game friendliness pass (`RULES_VERSION` 9, 2026-11-29)

Goal: make the opening gentler for a human player without breaking mid/late-game pacing.

Changes:
- **Start accessibility (`crates/core/src/data/mapgen.rs`):** `START_ICE_RADIUS` 4 → 3 and `START_MINERALS_RADIUS` 5 → 3 (matching `BUILD_MAX_RANGE = 3`). Golden hash `GOLDEN_MAP_2028_4P` updated to `9_264_584_364_685_894_764`.
- **Early economy & late-milestone offset (`crates/core/src/data/rules.rs`, `buildings.rs`):** starting `Minerals` 200 → 240, `IceMiner` Water output 6 → 8 (so one of each life-support building yields positive net Water `+1/turn`), `MassDriver` cost 420/560 → 480/600, `Shipyard` cost 350/420 → 400/460.
- **Climate grace (`crates/core/src/data/climate.rs`):** `THRESHOLDS` `[600, 1500, 3000]` → `[700, 1600, 3100]` (with no shade, disaster levels arrive at turns 43 / 71 / 103). Golden hash `GOLDEN_SCRIPTED_GAME` updated to `15_722_497_380_145_160_739`.
- **AI `easy` & client UX (`crates/ai/src/lib.rs`, `web/`):** added `AiParams::opening_delay` (10 turns for `easy`, 0 for `normal`/`hard`), tuned `easy` (`idle_permille` 250, `mine_bonus` -1, `emergency_cargo` true, `shade_lookahead` 6), defaulted single-player new games to `easy`, added Turn-1 projected net balance (`projectedNet`) in the Colony panel, and updated the `lifesupport` tutorial to require 1 Ice Miner.

Sim matrix (`--games 50 --players 2,4 --difficulty easy,normal,hard --seed 2028 --jobs auto`):

| Players / Difficulty | Finished seats | Finish turn min / p50 / p90 | First finisher p50 | Climate level 0/1/2/3 games |
| -------------------- | -------------- | --------------------------- | ------------------ | --------------------------- |
| 2 / `easy`           | 100 %          | 128 / 184 / 194             | 173                | 0 / 0 / 49 / 1              |
| 4 / `easy`           | 100 %          | 112 / 161 / 172             | 147                | 0 / 32 / 18 / 0             |
| 2 / `normal`         | 99 %           | 105 / 144 / 156             | 134                | 0 / 45 / 5 / 0              |
| 4 / `normal`         | 100 %          | 84 / 122 / 148              | 107                | 0 / 50 / 0 / 0              |
| 2 / `hard`           | 99 %           | 82 / 94 / 144               | 91                 | 23 / 26 / 1 / 0             |
| 4 / `hard`           | 92 %           | 70 / 80 / 110               | 75                 | 46 / 4 / 0 / 0              |

Refreshed `docs/balance/baseline.json` (300 games, 4 players, `--seed 7000`, `normal`): 98.5 % seats finished, `finish_p50` 122, `finish_p90` 132, pioneer share per superpower 23 / 30 / 20 / 28 %, `anomaly_peak_mean` 928, 0 shortages, `--check` passes.
