# Phase 3 / Titan balance report (`RULES_VERSION` = 11)

Balance check against our deterministic AI (`crates/ai`) across standalone Titan (`--mode titan`) and full three-phase Moon → Mars → Titan campaigns (`--mode grand`), run with the release build of `ad2028-sim`.

> Note: these numbers validate AI progression, difficulty monotonicity, methane weather pressure, isolated life support, two-stage `Hydrocarbons` pacing, and superpower parity against our own AI. Human playtesting will still guide final feel and pacing.

## Regression baselines

- Phase 1 regression check (`docs/balance/baseline.json`): **passed** (`16 metrics within 60 permille`).
- Mars standalone regression check (`docs/balance/mars-baseline.json`, 4 players, Normal, 120 games, seed `2028`, max turns `180`): **passed** (`15 metrics within 60 permille`).
- Titan standalone baseline (`docs/balance/titan-baseline.json`, 4 players, Normal, 120 games, seed `2028`, max turns `180`): **recorded** (`16 metrics`, `titan_finish_p50 = 74`, `titan_finished_seats_permille = 964`, `titan_games_with_winner_permille = 1000`).

## Tuning changes applied

After an initial 500-game sweep where `PrivateConsortium` won up to 68% of 5-player standalone Titan games (4 stacked Titan perks), `MarsStart`/`TitanStart` Mars infrastructure caused Mars life-support shortages in `TitanStart` when `Geothermal` vents were outside radius 6, `HydrocarbonSea` flooding could isolate ~5–6% of starts without enough nearby buildable land, and `OceanDrill` global targets dragged p50 finishes to ~78–82 turns, we tuned the Titan tables (`crates/core/src/data/`) and AI build order without modifying Phase 1 or Phase 2 rules (`baseline.json` and `mars-baseline.json` preserved):

1. **Titan mapgen peninsula & deposit guarantees (`crates/core/src/layer.rs`, `titan_mapgen.rs`):**
   - Protected hexes within distance 2 of each start from being flooded into `HydrocarbonSea`, added `ensure_titan_deposit_near` land fallback when all nearby tiles are flooded or unbuildable, and tightened `TITAN_START_VENT_RADIUS` from `5` to `4`.
2. **Mars stability in `ScenarioKit::TitanStart` (`crates/core/src/data/kits.rs`):**
   - Included `3 × SolarArray`, `GeothermalPlant`, and `2 × IceMiner` (removing the unnecessary `AtmoProcessor` drain on already Phase-2-complete Mars), dropping Mars shortages in standalone Titan from >13,000 per 500 games to **0**.
3. **Goal pacing & AI sequencing (`crates/core/src/data/rules.rs`, `titan_climate.rs`, `crates/ai/src/lib.rs`):**
   - Tuned `TITAN_PROPELLANT_EXPORT_TARGET` to `56`, `OCEAN_SCIENCE_PER_DRILL` to `8`, `OCEAN_SCIENCE_PER_AERO_HUB` to `4`, `TITAN_OCEAN_PLAYER_TARGET` to `36`, and `titan_ocean_global_target` to `36 + 15 * (players - 1)`.
   - Sequenced `TitanSpaceport(1)` and `OceanDrill(1)` right after `TholinRefinery(1)` before secondary `RtgArray`/`RegolithMine`/orbitals so Normal and Hard AI consistently outpace Easy (`hard < normal < easy`).
4. **Superpower Titan parity (`crates/core/src/data/superpowers.rs`):**
   - Tuned Titan bonuses (`USA`: `1250` science, `1150` tholin; `China`: `-1` build/drill turns, `1150` hydrocarbons; `EU`: `1250` science, `1250` turbine, `1100` hydrocarbons; `India`: `965` cost bonus, `1100` tholin; `PrivateConsortium`: `1000` cost bonus, `1125` tholin, `1150` hydrocarbons, `+25` landing life support).

## Standalone Titan (`--mode titan --games 500 --players 2,4,5 --difficulty easy,normal,hard --seed 9000 --max-turns 180`)

| Players | Difficulty | Titan seats done | Games w/ winner | Winner p50 (p90) | All finish p50 (p90) | Cryo Foothold p50 | Hydrocarbon Hub p50 | Subsurface Ocean p50 | Titan squalls | Titan shortages |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | easy | 96% | 99% | 88 (92) | 89 (97) | 52 | 81 | 89 | 1575 | 5 |
| 2 | normal | 96% | 99% | 84 (90) | 87 (93) | 53 | 80 | 87 | 1551 | 0 |
| 2 | hard | 96% | 99% | 59 (67) | 60 (80) | 38 | 57 | 60 | 1238 | 0 |
| 4 | easy | 96% | 100% | 72 (75) | 75 (81) | 41 | 69 | 75 | 1489 | 13 |
| 4 | normal | 96% | 100% | 69 (74) | 74 (80) | 44 | 68 | 74 | 1498 | 0 |
| 4 | hard | 96% | 100% | 53 (56) | 55 (71) | 34 | 52 | 55 | 1350 | 0 |
| 5 | easy | 96% | 100% | 70 (72) | 73 (79) | 41 | 67 | 73 | 1569 | 13 |
| 5 | normal | 95% | 100% | 67 (71) | 72 (78) | 42 | 67 | 72 | 1609 | 0 |
| 5 | hard | 95% | 100% | 52 (55) | 55 (72) | 34 | 52 | 55 | 1556 | 0 |

- Every batch finished with **0** lunar shortages, **0** Mars shortages, strict difficulty ordering (`hard < normal < easy`), and superpower mean finish spread within **3–6 turns** in 5-player matches (`72–75` Easy, `71–75` Normal, `56–62` Hard).

## Grand Campaign (`--mode grand --games 60 --players 4 --difficulty normal --seed 9500 --max-turns 350`)

- **Completion:** Phase 1 finished `239/240` seats (`99%`), Mars finished `238/240` seats (`99%`), Titan finished `222/240` seats (`92%`), **100% of games (60/60)** produced a Titan campaign winner.
- **Pacing (medians):** Phase 1 `124` → Mars finish `172` → Titan arrival `181` → Titan winner `179` (`p90 = 207`) → all Titan finish `210` (`p90 = 225`).
- **Saturnian Pioneer & parity:** First-to-Mars/Titan Pioneers won **100%** (`60/60`) of Grand campaigns, while 4-player win rates across superpowers were virtually flat: **USA 25%, China 25%, EU 26%, India 28%** (mean finish `204–211`), with `0` shortages on Moon, Mars, and Titan and `34/19,677` (`0.17%`) rejected orders.
