# Phase 2 / Mars balance report (`RULES_VERSION` = 10)

Balance check against our deterministic AI (`crates/ai`) across standalone Mars (`--mode mars`) and full Moon → Mars campaigns (`--mode full`), run with the release build of `ad2028-sim`.

> Note: these numbers validate AI progression, difficulty monotonicity, dust-storm pressure, and superpower parity against our own AI. Human playtesting will still guide final feel and pacing.

## Regression baselines

- Phase 1 regression check (`docs/balance/baseline.json`): **passed** (`16 metrics within 60 permille`).
- Mars standalone regression check (`docs/balance/mars-baseline.json`, 4 players, Normal, 120 games, seed `2028`, max turns `180`): **passed** (`15 metrics within 60 permille`).

## Tuning changes applied

After an initial simulation sweep where `India` won up to 72% of 5-player standalone Mars games (combined Moon + Mars construction discounts of ~12.3%) and zero Mars shortages occurred across 1,800+ seats (`MARS_LANDING_LIFE_SUPPORT = 80`), we adjusted the Mars Phase 2 constants without modifying Phase 1 perks (`docs/balance/baseline.json` preserved):

1. **Mars life-support tightness (`crates/core/src/data/rules.rs`, `mars_climate.rs`):**
   - Lowered `MARS_LANDING_LIFE_SUPPORT` from `80` to `36` per resource (`MARS_PIONEER_LANDING_BONUS` from `40` to `18`).
   - Lowered `MARS_COLONY_OUTPUT` baseline Energy from `6` to `3`.
   - Raised dust storm frequency (`DUST_GRACE_TURNS`: `8 -> 6`, `DUST_COOLDOWN_TURNS`: `6 -> 5`, `DUST_START_CHANCE_PM`: `120 -> 180`, `DUST_GLOBAL_CHANCE_PM`: `300 -> 350`).
   - Result: slow Easy economies suffer real Mars shortages (`8`–`21` incidents across 120-game batches), whereas Normal and Hard AI prioritize Geothermal, MOXIE, Solar, and Reactor power quickly enough to clear dust storms with `0` shortages.
2. **Mars superpower parity (`crates/core/src/data/superpowers.rs`):**
   - Kept `USA` Mars cost multiplier at `1000` (clean 1.5× surcharge) while adding `mars_atmo_permille = 1200` and `mars_propellant_permille = 1200` (alongside existing `800` colony-ship and `750` supply-pod discounts).
   - Tuned `India` `mars_cost_permille_bonus` from `900` to `975` (~5% net Mars build discount with `build_cost_permille = 975`).
   - Tuned `EU` `mars_atmo_permille` from `1250` to `1200`; kept `China` at `mars_build_turns_bonus = 1` + `mars_atmo_permille = 1050`; tuned `PrivateConsortium` to `mars_cost_permille_bonus = 985`, `mars_atmo_permille = 1125`, `mars_propellant_permille = 1250`, and `mars_landing_bonus = 25`.

## Standalone Mars (`--mode mars --games 120 --seed 2028 --max-turns 180`)

All 9 cells completed 120/120 games with 100% seat finish rates and strict difficulty ordering (`hard < normal < easy` on every player count):

| Players | Difficulty | Mars seats done | Winner p50 (p90) | All finish p50 (p90) | Foothold p50 | Propellant Link p50 | Terraforming p50 | Dust storms | Mars shortages |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | easy | 100% | 90 (97) | 92 (105) | 45 | 80 | 92 | 794 | 8 |
| 2 | normal | 100% | 76 (81) | 78 (90) | 41 | 73 | 78 | 675 | 0 |
| 2 | hard | 100% | 63 (68) | 65 (92) | 29 | 56 | 65 | 620 | 0 |
| 4 | easy | 100% | 73 (76) | 76 (82) | 34 | 67 | 76 | 663 | 21 |
| 4 | normal | 100% | 62 (65) | 65 (72) | 36 | 61 | 65 | 579 | 0 |
| 4 | hard | 100% | 55 (59) | 57 (78) | 29 | 51 | 57 | 605 | 0 |
| 5 | easy | 100% | 71 (73) | 74 (80) | 32 | 64 | 74 | 658 | 21 |
| 5 | normal | 100% | 60 (62) | 63 (69) | 34 | 60 | 63 | 584 | 0 |
| 5 | hard | 100% | 54 (57) | 57 (78) | 31 | 50 | 57 | 630 | 0 |

### 5-player Mars superpower win share (ties counted for all co-winners)

| Difficulty | USA wins (mean) | China wins (mean) | EU wins (mean) | India wins (mean) | Private Cons. wins (mean) |
|---|---:|---:|---:|---:|---:|
| easy | 13% (75) | 15% (74) | 38% (73) | 29% (74) | 26% (76) |
| normal | 6% (66) | 16% (63) | 22% (64) | 46% (64) | 28% (66) |
| hard | 15% (61) | 40% (59) | 40% (60) | 20% (63) | 15% (65) |

Mean finish turn spread across all 5 superpowers stays within **3–6 turns** on every difficulty (`73–76` Easy, `63–66` Normal, `59–65` Hard).

## Full campaign (`--mode full --games 60 --players 2,4 --difficulty easy,normal,hard --seed 2028 --max-turns 320`)

| Players | Difficulty | Phase 1 done | Mars seats done | Games w/ Mars winner | Pioneer won Mars | Phase 1 p50 | Mars arrival p50 | Mars winner p50 | All Mars p50 |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | easy | 99% | 97% | 100% | 100% | 184 | 193 | 229 | 241 |
| 4 | easy | 100% | 97% | 100% | 96% | 161 | 172 | 201 | 219 |
| 2 | normal | 99% | 98% | 100% | 100% | 147 | 153 | 177 | 188 |
| 4 | normal | 100% | 98% | 100% | 98% | 124 | 135 | 153 | 172 |
| 2 | hard | 99% | 98% | 100% | 100% | 95 | 118 | 129 | 134 |
| 4 | hard | 92% | 92% | 100% | 95% | 81 | 102 | 114 | 120 |

- In 4-player Normal full campaigns, Mars superpower wins are nearly flat across all four seats: **USA 28%, China 28%, EU 30%, India 31%** (mean finish 168–174).
- **Catch-up vs Pioneer:** Phase 1 Pioneers win Mars 95–100% of games (supported by the 25% cheaper ship launch, −2 transit turns, and +18 landing life support), while catch-up launches still let trailing seats reach Mars and finish 92–98% of seats within 320 turns. Note that in 4-player Hard, 18/240 seats timed out waiting for Phase 1 `Solar shield` (`goal 2`: 222/240 seats), after which 100% of Phase 1 finishers completed Mars.
