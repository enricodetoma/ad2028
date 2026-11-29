# Stage 2 balance pass (step 2.11)

All numbers are **placeholders tuned against our own AI**, not against human play. They make the loop completable in a
sensible window and keep the perks roughly even; they are not a final balance (Stage 4 does that with real playtests).
Reproduce with `cargo run -p ad2028-sim --release -- --games N --players P --seed S --jobs auto`.

## Targets (from `docs/stage-2-plan.md` 2.11)

1. A competent AI finishes Phase 1 in roughly turns 100–150.
2. Ignoring the climate has visible penalties.
3. No superpower far from its fair share.

## Decisions and what they were based on

| Change                                                                                                                        | Why                                                                                                                                          | Evidence                                   |
| ----------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------ |
| Map fairness counts only **buildable** He-3, minerals and light hexes                                                         | AI found starts whose nearest mineral deposit was 11 hexes away (deposit on a crater rim). Golden map hash unchanged for seed 2028/4 players | seed 99, player 0 never finished           |
| Habitat yields Credits +12                                                                                                    | otherwise it is a pure cost                                                                                                                  | AI never built it                          |
| Base income is never stopped by a shortage (only the other goods are)                                                         | a shortage cut Credits to zero, so the greenhouse that fixes it became unaffordable: a death spiral                                          | seed 125, 220 shortage events for one seat |
| Mass Driver 420/560, Shipyard 350/420, satellites 70/60 and module 170/50/90, mine +6, base minerals +4                       | first AI runs finished at turn ~85 (p50), too fast                                                                                           | p50 now 112–138 depending on player count  |
| L1 slots 30 → 36                                                                                                              | at 4 players the shade fleet needs 32 satellites; with 30 slots the last seat could never complete goal 3                                    | 34 of 320 seats unfinished                 |
| India: construction −5 % (and cargo −30 %)                                                                                    | cargo discount is useless to a player who must avoid cargo                                                                                   | India won 48 % of games with −10 %         |
| Private Consortium: +400 Credits, +40 Minerals                                                                                | +300 minerals was overpowered (82 % wins), credits alone useless (5 %)                                                                       | mean finish 99 vs 123                      |
| AI: exploration outposts capped (10) with a Credits reserve; never adds a consumer that makes a life-support balance negative | the death-spiral and starvation cases above                                                                                                  | 0 shortages in 400 games after the fix     |

## Results (final tables, deterministic per seed)

Normal AI, 300 games per row, `--seed 7000`:

| Players | Finished Phase 1 | Finish turn min / p50 / p90 |
| ------- | ---------------- | --------------------------- |
| 2       | 97 % of seats    | 103 / 138 / 157             |
| 3       | 98 %             | 92 / 126 / 148              |
| 4       | 98 %             | 89 / 122 / 139              |
| 6       | 98 %             | 82 / 114 / 135              |
| 8       | 95 %             | 72 / 112 / 134              |

Difficulty ladder (4 players, 100 games): easy p50 148, normal p50 122, hard p50 90.

Superpowers (5 players, 400 games, `--seed 11000`): mean finish turn 121 / 122 / 123 / 121 / 120 (USA, China, EU, India, Consortium);
share of games in which the seat was a Martian pioneer 19 / 19 / 15 / 26 / 26 % (fair share 20 %).
The pioneer share is very sensitive to small time differences, so mean finish turn is the better indicator.

Climate: with no shade at all the disaster levels arrive at turns 39 / 69 / 101 (guarded by a core test). With the AI shading,
the mean anomaly peak is ~1100, almost all games reach level 1 and a few reach level 2–3.

## Known limits

- The acceptance criterion "≥ 90 % of seeds within the window" is **not fully met**: the median is inside 100–150 for 2–6 players, but p90 is
  157 at 2 players and below 100 for the fastest seats at 6–8 players, and 2–5 % of seats do not finish within 300 turns (a few maps have
  poor mineral access for the AI). A human may play very differently.
- Pioneer shares at 5 players range 15–26 %: acceptable for a placeholder, not for release.
- Satellites, relays and He-3 are barely used by the AI economy; He-3 has no sink yet.

## Regression check (Stage 4 step 4.4)

`docs/balance/baseline.json` records the metrics of a fixed 300-game batch (4 players, seed 7000, normal AI) with a 6 % tolerance
(absolute slack of 2 for small counts). `cargo run -p ad2028-sim --release -- --check docs/balance/baseline.json` fails with the drifted
metrics; the nightly workflow `.github/workflows/balance.yml` runs it. Any intentional rule or table change must refresh the baseline in
the same commit (`--write-baseline`) and say why.
