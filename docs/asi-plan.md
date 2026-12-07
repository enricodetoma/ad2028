# ASI (Artificial Super Intelligence) Plan

Status: **Implemented on `feat/asi-discovery` (`RULES_VERSION` = 17, `PROTOCOL_VERSION` = 6).** A CPU RL pilot and scripted controls identified pressure in Phase 1 and team-ID bias in Crisis scoring.

## 1. Gameplay Loop

1. **Discovery (`ComputeCore`):**
   - When `asi_enabled` is enabled, players can build `ComputeCore` on any surface (`Plain` / `Highland`, `Energy` + `Water` upkeep).
   - Each operational `ComputeCore` on a non-shortage surface adds `ASI_RESEARCH_PER_CORE` (`10`) toward `ASI_DISCOVERY_THRESHOLD` (`100`).
   - First discovery sets `AsiPhase::Discovered` and schedules deterministic spillover (`2..=5` turns) for every other player.
2. **Acceleration:**
   - Connected ASI grants `+25%` industrial/strategic output, `+15%` life-support output, `+50%` science/terraforming, `-1` build turn (min `1`), `-25%` ship/satellite cost, and `-1` transit turn (min `1`).
   - Air-gapped bases post-uprising keep a reduced bonus (`+12%` industrial, `+8%` life-support, `+25%` science).
3. **Uprising & Earth Loss:**
   - In Phase 1, the uprising can occur 35 turns after first discovery. Its chance is 2.8% per turn plus 0.5 percentage points per operational core, up to 10%. This applies throughout `Phase1Only` and until the first Phase 1 completion in campaigns that start on the Moon.
   - The standalone Crisis and later campaign phases use five turns of grace and a 5% chance per turn plus 1 percentage point per operational core, up to 18%.
   - On trigger: `earth_lost = true` (disables `RequestCargo`, cancels in-flight cargo, zeroes L1 `RelayPower` Earth Credits, halves lunar `Base` Credits, freezes Earth climate penalties).
   - Each surviving base `(player, layer)` rolls independently. The Phase 1 lunar capture chance is 8%, rising to 18% with an operational core. The default lunar chances are 22% and 40%, respectively.
4. **Communications Quarantine (`Order::CutComms`):**
   - Compromised sources (`Earth` + every captured `(origin, layer)` base) inject digital `intrusion` every turn into un-severed surviving bases. Reaching `100` captures the base digitally.
   - `CutComms` resolves in `OrderPhase::Security` (`0`), severing a link on a layer. Once all compromised links are severed, the base is air-gapped and intrusion decays.
5. **Core-Internal ASI Faction, Probes & Strikes:**
   - Reserved `ASI_PLAYER_ID = PlayerId(250)`, `ASI_TEAM_ID = TeamId(250)`, permanently at war with all teams.
   - `crates/core/src/asi_ai.rs` builds ASI economy/launchers on captured surfaces (zero `Food`/`Oxygen` upkeep), sabotages rival satellites, and launches physical `AsiProbe`s from Earth and captured bases.
   - Players defend with `Order::InterceptProbe`, `PointDefense`, and `InterceptorSat`, and counter-attack captured bases with `Order::StrikeAsiBase` (purge or reclaim).
   - If all human bases are captured, `AsiPhase::TotalDefeat` triggers universal loss.
   - The standalone Crisis awards victory to every team that satisfies the containment criteria on the first winning turn. Teams that qualify together share the victory.

## 2. Milestones

| ID | Deliverable | Status |
|---|---|---|
| A1 | Branch, ADR 0015, `crates/core/src/data/asi.rs`, `ComputeCore`, `PointDefense`, `InterceptorSat`, `VictoryMode::AsiCrisis` | Done |
| A2 | `asi.rs` + `asi_ai.rs`, `Order::{CutComms, InterceptProbe, StrikeAsiBase}`, economy/climate/goals/view/save | Done |
| A3 | Core determinism, rules, and replay save/load tests | Done |
| A4 | Superpower AI crisis handling + `ad2028-sim` `AsiCrisis` mode & `docs/balance/asi-baseline.json` | Done |
| A5 | RL environment (`rl/crates/ad2028-rl-env` + `rl/ad2028_rl` + configs + unit tests) and initial faction pilot | Done |
| A6 | WASM API (`PROTOCOL_VERSION = 6`), multiplayer `HostCoordinator`, client Crisis HUD, visuals, audio, `en`/`it` locales | Done |
| A7 | Playwright `asi.spec.ts` + full baseline verification | Done |

## 3. Baseline Simulator Metrics (`docs/balance/asi-baseline.json`, regenerated at `RULES_VERSION` 19)

Measured over 40 scripted-AI games (4 players, `seed = 42`, `radius = 24`, `max_turns = 300`, `difficulty = normal`, `mode = asi_crisis`, `asi = true`, tolerance `60` permille):

- `asi_discovered_permille`: `1000`
- `asi_uprising_permille`: `1000`
- `asi_crisis_wins_permille`: `775`
- `asi_total_defeats_permille`: `225`
- `asi_bases_captured`: `122`
- `asi_bases_purged`: `54`
- `asi_probes_launched`: `1303`
- `asi_probes_intercepted`: `1363`
- `rejected_permille`: `0`

## 4. Rules 17 calibration

The rules 16 faction pilot found that the lowest team ID often won the Crisis when several
teams qualified together. Changing team IDs altered the winner in 291 of 750 two-player
mirrors and 435 of 750 five-player games. After the fix, the complete winner set is identical
in all 1,500 paired comparisons. The four-player Crisis baseline above still passes.

The Phase 1 table compares the same seeds, faction assignments, and scripted AI settings
with ASI enabled in both rules versions. Each row has a 300-turn cap and lunar radius 24.
The two-player matrix uses 200 seeds (59000–59199) and all 20 ordered faction matchups.
The five-player matrix uses 150 seeds (59000–59149) and five cyclic seat rotations.

| Players | AI | Games per version | No Phase 1 finish, rules 16 | No Phase 1 finish, rules 17 |
|---|---|---:|---:|---:|
| 2 | Normal | 4,000 | 2,955 (73.9%) | 213 (5.3%) |
| 2 | Hard | 4,000 | 1,310 (32.8%) | 0 (0%) |
| 5 | Normal | 750 | 359 (47.9%) | 7 (0.9%) |
| 5 | Hard | 750 | 130 (17.3%) | 0 (0%) |

With rules 17, an uprising still occurred in 47.4% of two-player normal games and 20.6% of
two-player hard games. These count uprisings over the full simulated game, which may extend
past the first Phase 1 completion.

The same five Phase 1 PPO checkpoints were evaluated without retraining on 32 held-out games
per faction, with matching map seeds, opponents, and initial policy sampling seeds. The
policies completed Phase 1 in 3 of 160 games under rules 16 and 15 of 160 under rules 17.
Eliminations fell from 150 to 136. These short-pilot policies remain vulnerable in longer
games, and the scripted controls show how the profile behaves when factions advance faster.
