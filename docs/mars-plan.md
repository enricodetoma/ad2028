# Mars scenario plan — Phase 2 development

## Status (2026-11-29)

**All Phase 2 / Mars development deliverables (`P2.1`–`P2.15`) are implemented in code and verified across automated Rust, WASM, Web, and simulator suites (`RULES_VERSION` = 10, `PROTOCOL_VERSION` = 2); `P2.16` human browser/online playtesting remains open (AI simulation baseline in [`docs/balance/mars.md`](balance/mars.md)).**

Implemented scope:
- ADRs [`0004`](adr/0004-phase-2-economy.md)–[`0006`](adr/0006-scenario-kits.md), catch-up `LaunchColonyShip`, and `DemolishMars`.
- Fair Mars generator (`mars_mapgen.rs`, `DepositKind::Geothermal`), Mars fog of war (`mars_explored`, filtered `MarsView` & events), and deterministic dust storms + terraforming atmosphere (`mars_climate.rs`).
- 6 Mars buildings (`MoxiePlant`, `SabatierPlant`, `GeothermalPlant`, `Reactor` He-3 sink, `MarsLaunchpad`, `AtmoProcessor`), local Mars life support + `SendMarsSupply`, `OrbitalNode::MarsOrbit` (`OrbitalMirror`, `MarsComms`), 3 Mars goals (`Foothold`, `PropellantLink`, `Terraforming`), superpower Mars perks, and `VictoryMode::{FullCampaign, Phase1Only, MarsScenario}` + `ScenarioKit::{MarsStart, MarsLesson}`.
- `PlayerView`-only Phase 2 AI (`crates/ai`), `--mode full|mars` sim harness + [`docs/balance/mars-baseline.json`](balance/mars-baseline.json), procedural Mars palette/dust overlay/shapes/models, Mars 3D orbital marker, full `en`/`it` copy, and the playable `mars` tutorial lesson (`data/scenarios/mars.json`).

### Concrete gaps in the current implementation

1. **Catch-up blocked (`crates/core/src/turn.rs`):** `Order::LaunchColonyShip` checks `!state.pioneers.contains(&player)` and rejects with `RejectReason::NotReady`, so any team that finishes Phase 1 second can never reach Mars.
2. **No Mars demolition (`crates/core/src/turn.rs`):** `Order::Demolish` only reads `state.structures` (Moon); structures in `state.mars_structures` cannot be demolished.
3. **No Mars fog of war (`crates/core/src/view.rs`):** `MarsView` sends all Mars tiles, colonies, and structures to every arrived player with no `mars_explored` or `visible` mask.
4. **Shared life support across Moon and Mars (`crates/core/src/economy.rs`):** lunar and Martian structures write into one global `Stock` and one `in_shortage` check, so excess lunar Oxygen/Water/Food/Energy silently pays for Mars upkeep.
5. **No Martian geology or climate (`crates/core/src/layer.rs`):** `martianize` only strips `EternalLight` / `PermanentShadow` / `Helium3` and scatters `WaterIce` (`1/6` of flat hexes); there are no Mars-specific deposits, terrain profile, dust storms, or atmosphere meter.
6. **Single milestone, no campaign victory (`crates/core/src/goals.rs`):** only `MarsFootholdEstablished` exists; there are no Phase 2 goals beyond the foothold, no Mars superpower perks, and no Phase 2 victory state.
7. **Grey lunar visuals on Mars (`web/src/canvas-renderer.ts`):** on Mars, the client disables `lunar-terrain.webp` and falls back to the grey lunar `TERRAIN_FILL` palette; there is no Martian palette, terrain atlas, or dust-storm overlay.
8. **No Mars in the orbital schematic (`web/src/orbit-view.ts`):** Three.js orbit view only renders Earth, Moon, Lunar Orbit, and L1–L5.
9. **Placeholder copy (`locales/en.json`, `locales/it.json`):** `event.mars_arrived` still states `"(Mars itself is not playable yet.)"`.
10. **No standalone Mars scenario or Phase 2 sim metrics (`crates/sim/src/lib.rs`, `docs/tutorial-plan.md` T.7):** reaching Mars requires playing 100+ Moon turns first, and `crates/sim` only aggregates Phase 1 metrics.

---

## 0. Design goals and hard constraints (`AGENTS.md` §4, §5, §9)

Every Phase 2 step must preserve the project invariants:

1. **Determinism (`crates/core`):** integer and fixed-point (`Permille` / `mul_div`) arithmetic only (`scripts/check-no-float.sh` must stay green). Single seeded `Pcg32` in `GameState`, `BTreeMap` iteration only, canonical order resolution `(phase, player id, command index)`. Any intentional golden hash change must be called out in the commit message.
2. **Language-agnostic core & i18n:** Rust emits stable enum codes/keys only — never prose. Every new key goes into `locales/en.json` and `locales/it.json` in the same change (`npm run check:locales`), using ICU plurals where needed.
3. **Host-authoritative multiplayer & fog of war:** `server/` relay remains completely stateless w.r.t. game rules. Host enforces Mars fog of war in `MarsView` and `visible_events`, keeping `BUILD_MAX_RANGE <= VISION_RADIUS` at compile time so order rejections never leak hidden Mars hexes.
4. **Centralized content tables:** all Mars costs, storm tables, deposits, buildings, perks, and goals live in `crates/core/src/data/` `const`/`match` tables; JSON in `data/` is reserved for scenarios.
5. **Saves, versioning, CSP, accessibility & bundle budgets:** replay saves (ADR 0001) and version bumps (ADR 0003) stay clean; zero inline `style` attributes in HTML/TS (CSSOM only via `web/src/dom.ts`); WCAG 2.2 AA (no colour-only or sound-only cues for dust storms or shortages); `scripts/check-bundle.mjs` budgets stay green.

---

## 1. Architecture decisions (ADRs required before implementation)

Three short ADRs under `docs/adr/` resolve the open questions before rules code lands:

- **ADR 0004 — Phase 2 economy & per-layer life support:**
  Keep `Credits`, `Minerals` (until/with shipment friction), `Propellant`, and `Helium3` in the player's global strategic ledger (`Stock`), while isolating **Mars life support** (`Oxygen`, `Water`, `Food`, `Energy`) into a Mars-local balance (`mars_last_net`, `mars_in_shortage`, and a local Mars buffer or per-layer life-support ledger) so a Mars colony cannot survive solely on lunar air without explicit supply shipments (`SendMarsSupply`). Lunar construction stays at ×1.0; Mars construction stays at `MARS_COST_PERMILLE` until a local industry/propellant link mitigates it.
- **ADR 0005 — Mars unlock, Martian Pioneer perk, catch-up & campaign victory:**
  Allow **any** player/team in `PlayerPhase::Phase1Complete` to execute `Order::LaunchColonyShip` (not only `state.pioneers`). Grant the first finisher(s) (`state.pioneers`) concrete mechanical perks: faster colony ship transit (e.g. −2 turns), reduced `MARS_SHIP_COST` (e.g. 75 %), and a larger initial landing stockpile/grace buffer. Define campaign victory as the first player/team to complete all Phase 2 goals (`PlayerPhase::Phase2Complete` / `Event::MarsCampaignWon`), with a match-mode option in `GameSetup` (`Phase1Only`, `FullCampaign`, `MarsScenario`).
- **ADR 0006 — Scenario starting kits (shared with `docs/tutorial-plan.md` T.7):**
  Add a deterministic `ScenarioKit` enum/table in `crates/core/src/data/kits.rs` referenced by `GameSetup`. When set, turn 1 starts from a curated, balanced mid-game or Mars-arrival state (pre-built structures, satellites, stocks, explored tiles, and `PlayerPhase`), hashed in `GameState::state_hash()` and serialized in replay saves. Standard games (`kit: None`) stay untouched.

---

## 2. Tracks and dependency ordering

```
Track A (Foundations & map):   P2.1 ADRs & core fixes ─► P2.2 Mars map generator ─► P2.3 Mars fog of war
                                                                                           │
Track B (Mars simulation):     P2.4 Mars climate (dust & atmo) ─► P2.5 Buildings & local life support
                                       │                                                   │
                                       └──────────────────────► P2.6 Goals, perks & victory ◄┘
                                                                           │
                                                                           ▼
                                                                P2.7 Transit, Mars orbit & Phase 1↔2 link
                                                                           │
Track C (Scenario, AI & sim):  P2.8 Starting kits & Mars scenario ─► P2.9 AI Phase 2 ─► P2.10 Sim & balance
                                                                           │
Track D (Client, art & UX):    P2.11 Protocol, WASM & saves ─► P2.12 Mars visuals ─► P2.13 Mars HUD & orbit
                                                                           │
                                                                           ▼
                                                                P2.14 i18n, audio & accessibility
                                                                           │
Track E (Tutorial & exit):     P2.15 Mars tutorial (T.8) & E2E ────────► P2.16 Phase 2 acceptance
```

---

## 3. Deliverables (`P2.1`–`P2.16`)

| Step | Deliverable | Track | Needs |
| ---- | ----------- | ----- | ----- |
| P2.1 | ADRs 0004–0006, unlock catch-up launches, Mars demolish | A | — |
| P2.2 | Dedicated Mars surface generator & Martian deposits | A | P2.1 |
| P2.3 | Mars fog of war (`mars_explored`, filtered `MarsView` & events) | A | P2.2 |
| P2.4 | Mars climate (deterministic dust storms & atmosphere meter) | B | P2.2 |
| P2.5 | Per-layer building availability, Mars buildings, He-3 sink, local life support | B | P2.1, P2.4 |
| P2.6 | Phase 2 goals (3), Pioneer & Mars superpower perks, victory mode | B | P2.4, P2.5 |
| P2.7 | Interplanetary supply orders, Mars orbit node, Phase 1↔2 interaction | B | P2.5, P2.6 |
| P2.8 | Scenario starting kits (`T.7`) & standalone Mars Scenario | C | P2.1, P2.6 |
| P2.9 | Phase 2 AI (`PlayerView`-only, exploration, storms, 3 goals) | C | P2.3, P2.7, P2.8 |
| P2.10 | Sim CLI Phase 2 mode, metrics & Mars balance pass (`docs/balance/mars.md`) | C | P2.9 |
| P2.11 | `RULES_VERSION` & `protocol_version` bump, saves, WASM `rules()`, TS protocol | D | P2.7, P2.8 |
| P2.12 | Mars palette, terrain atlas, 3D building models, dust overlay | D | P2.11 |
| P2.13 | Mars HUD, dust/atmosphere & goals panels, Three.js Mars/transit view | D | P2.11, P2.12 |
| P2.14 | Complete `en`/`it` locales, Mars Web Audio cues, WCAG 2.2 AA pass | D | P2.13 |
| P2.15 | Mars tutorial lesson (`T.8`) & Playwright E2E specs (single + online) | E | P2.8, P2.14 |
| P2.16 | Phase 2 acceptance, manual playthrough & docs update | E | all |

### Track A — Foundations and Mars map

#### P2.1 ADRs and immediate core fixes
- **Goal:** unblock catch-up play, support demolishing on Mars, and lock core architectural choices before adding new state fields.
- **Work:**
  - Write `docs/adr/0004-phase-2-economy.md`, `docs/adr/0005-mars-victory-and-perks.md`, and `docs/adr/0006-scenario-kits.md`.
  - In `crates/core/src/turn.rs`, remove the `!state.pioneers.contains(&player)` rejection in `Order::LaunchColonyShip` validation so any `Phase1Complete` player can launch (keeping `state.pioneers` as the bonus recipient).
  - Add `Order::DemolishMars { coord: HexCoord }` (or layer-aware demolition) in `crates/core/src/orders.rs` and `turn.rs`, rejecting demolition of another player's structure (`NotYours`) or of the founding colony site (`CannotDemolishBase`), and refunding at `DEMOLISH_REFUND_DIVISOR` of the Mars construction price.
  - Extract shared hex-validation and contest helpers in `turn.rs` so Moon and Mars construction/demolition share one code path.
- **Tests:** unit tests proving a non-pioneer `Phase1Complete` player can launch to Mars, and `DemolishMars` refunds correctly and refuses foreign/colony hexes.

#### P2.2 Dedicated Mars surface generator
- **Goal:** replace the `martianize` patch over the lunar generator with an authentic, fair Martian map while keeping the Moon's golden map hash untouched.
- **Work:**
  - Create `crates/core/src/data/mars_mapgen.rs` and refactor `crates/core/src/layer.rs` (`generate_mars`) using a dedicated seeded PRNG stream (`MARS_SEED_SALT`), keeping `generate` for the Moon intact.
  - Model Martian surface conditions: `Light::Variable` across the map, broad dust basins (`Plain`), fractured mesas (`Highland`), canyons/impact craters (`CraterFloor` / `CraterRim` without lunar permanent shadow), and volcanic ridges (`Peak`), plus subsurface `DepositKind::WaterIce`, `DepositKind::Minerals`, new `DepositKind::Geothermal` vents, and zero `DepositKind::Helium3`.
  - Enforce fair start checks per seat: buildable landing hex, `WaterIce` and `Minerals` within `BUILD_MAX_RANGE`, and `Geothermal` within balanced exploration range.
- **Tests:** determinism tests (same seed ⇒ identical Mars `state_hash`, Moon `GOLDEN_MAP_2028_4P` unchanged), fairness invariant tests across player counts 2–8 and radii in `MARS_RADII`.

#### P2.3 Mars fog of war and exploration
- **Goal:** bring host-enforced fog of war (`AGENTS.md` §4.3) to the Mars layer.
- **Work:**
  - Add `mars_explored: Vec<bool>` to `PlayerState` in `crates/core/src/state.rs` (hashed in `state_hash`) and extend `GameState::update_vision()` to mark hexes within `VISION_RADIUS` of own/allied Mars colonies and `mars_structures` as explored.
  - Update `MarsView` in `crates/core/src/view.rs` to carry `tiles: Vec<Option<Tile>>`, `visible: Vec<bool>`, `row_starts: Vec<u32>`, and only own + currently visible rival structures/colonies. Keep `MarsView` `None` until the viewer's ship arrives.
  - Extend `visible_events()` in `crates/core/src/view.rs` so `MarsConstructionStarted`, `MarsConstructionCompleted`, `MarsStructureDemolished`, and `MarsHexContested` only reach players who own or currently see the target hex (or participated in the contest).
- **Tests:** `view.rs` tests verifying unexplored Mars tiles are `None`, rival Mars structures are hidden outside `VISION_RADIUS`, allied/teammate vision is shared, and Mars order errors never leak hidden tiles.

### Track B — Mars simulation

#### P2.4 Mars climate (dust storms and atmosphere)
- **Goal:** introduce Mars's signature environmental hazard and terraforming target without any floating-point math.
- **Work:**
  - Add `crates/core/src/data/mars_climate.rs` and `crates/core/src/mars_climate.rs`.
  - Add deterministic dust-storm state to `GameState` (hashed in `state_hash`): `mars_dust_level: DustLevel` (`Clear = 0`, `Regional = 1`, `Global = 2`), `mars_dust_turns_left: u8`, `mars_dust_cooldown: u8`, plus `mars_atmosphere: i64` (shared or per-planet terraforming meter).
  - Advance storms using `GameState::rng` with bounded duration and cooldown tables: during `Regional` / `Global` storms, scale down Mars `SolarArray` output in permille (e.g. 500 / 250 permille) and block/delay surface-to-orbit Mars launches or add hazard penalties.
  - Emit keyed events (`Event::MarsDustStormStarted { level, duration }`, `Event::MarsDustStormEnded`, `Event::MarsAtmosphereMilestone { level }`).
- **Tests:** deterministic storm progression tests, solar output reduction checks during storms, and cooldown invariants.

#### P2.5 Per-layer building availability, Mars buildings, He-3 sink, and local life support
- **Goal:** differentiate Martian infrastructure from the Moon base, close the open He-3 sink gap (`AGENTS.md` §0), and prevent lunar surpluses from silently running Mars life support.
- **Work:**
  - Replace `MARS_BUILDABLE` ad-hoc checks with `available_on(kind: StructureKind, layer: LayerId) -> bool` in `crates/core/src/data/buildings.rs`.
  - Add Mars-specific `StructureKind` variants (keeping existing enum codes stable):
    - `MoxiePlant` (consumes Energy, extracts `Oxygen` from Mars's CO₂ atmosphere without needing water electrolysis).
    - `SabatierPlant` (consumes `Water` + `Energy`, produces `Propellant` for the Mars–Moon link).
    - `GeothermalPlant` (only on `DepositKind::Geothermal`; produces steady `Energy` unaffected by dust storms).
    - `FusionReactor` / `Reactor` (consumes `Helium3` shipped from the Moon + minor Water/Minerals to produce high steady `Energy` during global dust storms — giving lunar `He3Extractor` strategic value in Phase 2).
    - `MarsLaunchpad` (launches Mars-made propellant/cargo or Mars orbit payloads).
    - `AtmoProcessor` (consumes Energy + Minerals/Water upkeep to raise `mars_atmosphere` each turn).
  - Split life-support accounting in `crates/core/src/economy.rs` per ADR 0004: evaluate Mars `Oxygen`, `Water`, `Food`, `Energy` against a Mars-local life-support stock (seeded on `MarsArrived` and replenished only by Mars production or explicit `SendMarsSupply` deliveries) while keeping `Credits`, `Minerals`, `Propellant`, and `Helium3` in the shared strategic stockpile. Track `mars_last_net` and `mars_in_shortage`.
- **Tests:** unit tests for `available_on`, each new building's `allowed_on` / `output` / `upkeep`, He-3 consumption stopping when `Helium3` runs out, and lunar surplus failing to prevent a Mars life-support shortage.

#### P2.6 Phase 2 goals, Pioneer & superpower perks, and campaign victory
- **Goal:** expand Phase 2 from a single foothold check into a complete three-goal strategic race with asymmetric superpower strengths.
- **Work:**
  - Define Phase 2 goals in `crates/core/src/goals.rs` (keeping `GoalId` codes 0–3 for Phase 1 untouched and adding Phase 2 goal tracking):
    1. **Self-Sufficient Mars Colony (`MarsFoothold`)**: positive Mars `Oxygen`, `Water`, `Food`, and `Energy` net balances with zero `mars_in_shortage` and no `SendMarsSupply` arrival for `MARS_FOOTHOLD_TURNS` consecutive turns.
    2. **Mars–Moon Propellant Link (`MarsPropellantLink`)**: operational `SabatierPlant` + `MarsLaunchpad` achieving cumulative propellant export quota (or sustained surplus).
    3. **Terraforming Milestone (`MarsTerraforming`)**: player's cumulative atmosphere contribution + global `mars_atmosphere` reaching `MARS_TERRAFORM_THRESHOLD` (shared pressure lever analogous to Earth climate in Phase 1).
  - Add Mars perk methods on `Superpower` in `crates/core/src/data/superpowers.rs` for all 5 superpowers (e.g. USA: cheaper colony ship / supply transit; China: faster Mars construction; EU: higher `MoxiePlant` / `AtmoProcessor` yield; India: lower `MARS_COST_PERMILLE` penalty; Private Consortium: bonus starting Mars landing kit / Reactor efficiency).
  - Implement Martian Pioneer perks per ADR 0005 (`MARS_PIONEER_TRANSIT_BONUS`, `MARS_PIONEER_SHIP_PERMILLE`, bonus landing buffer).
  - Add `PlayerPhase::Phase2Complete`, `Event::MarsCampaignWon { winner }`, and `VictoryMode` (`Phase1Only`, `FullCampaign`, `MarsScenario`) on `GameSetup` so players/hosts can choose Phase 1 or full Moon-to-Mars games.
- **Tests:** goal completion & latching tests, co-op team shared unlock/victory tests, superpower perk application tests, and `Phase1Only` vs `FullCampaign` victory tests.

#### P2.7 Interplanetary transit, Mars orbit, and Phase 1↔2 interaction
- **Goal:** keep the Moon, Earth climate, and rivals relevant throughout Phase 2.
- **Work:**
  - Add `Order::SendMarsSupply` (uses an operational lunar `Launchpad` or `MassDriver` to send a life-support/mineral emergency pod to Mars arriving after `MARS_SUPPLY_TRANSIT_TURNS`, resetting the Mars self-sufficiency streak just as `RequestCargo` resets Phase 1's `closed_loop_streak`).
  - Evaluate adding `OrbitalNode::MarsOrbit` (or `OrbitalNode` extension) with `OrbitalMirror` (boosts Mars solar/atmosphere) and `MarsComms` (expands Mars vision/reduces build penalty), contested under ADR 0002 and sabotagable during `Relation::War`.
  - Ensure Earth's `climate_penalty` continues to reduce global `Credits` income in Phase 2, and allow `Order::Sabotage` or orbital competition at L1/Mars orbit so players still in Phase 1 can pressure or bargain with Mars pioneers (`docs/phase-2-design.md`).
- **Tests:** supply transit & streak-reset tests, Mars orbit slot-contest & war-sabotage tests, Earth climate penalty affecting a Phase 2 pioneer.

### Track C — Scenario, AI, and balance

#### P2.8 Scenario starting kits (`T.7`) and standalone Mars Scenario
- **Goal:** let players and testers jump straight into Mars without playing 100+ Moon turns, while also unblocking `docs/tutorial-plan.md` T.7.
- **Work:**
  - Implement `crates/core/src/data/kits.rs` (`ScenarioKit`) and `kit: Option<ScenarioKit>` on `GameSetup` per ADR 0006.
  - Define the **"Mars Scenario"** kit (`ScenarioKit::MarsStart`): every player starts at turn 1 with `PlayerPhase::Phase2`, a pre-built self-sustaining Moon base (mines, He-3 extractor, electrolyzer, factory, mass driver, shipyard, L1 shades) and an arrived Mars colony with fair starting stocks, so Turn 1 opens directly on the Mars race.
  - Also include the tutorial starting kits needed by `docs/tutorial-plan.md` T.7 (`MassDriverKit`, `ShieldKit`, `ShipyardKit`, `MarsLessonKit`).
  - Wire scenario/mode selection into `crates/wasm/src/game.rs` (`new_game` config) and the New Game dialog in `web/`.
- **Tests:** replay save/load round-trips for every `ScenarioKit`, plus verification that `kit: None` produces bit-identical hashes to existing games.

#### P2.9 Phase 2 AI strategy and difficulty levels
- **Goal:** make AI opponents play a full Phase 2 game competently from `PlayerView` only (`crates/ai/src/lib.rs`).
- **Work:**
  - Extend `crates/ai/src/lib.rs` to:
    - Launch `Order::LaunchColonyShip` as soon as `Phase1Complete` (both pioneer and catch-up seats).
    - Maintain Moon He-3 / Credits / supply production while shifting build budget (`max_builds`) to Mars once arrived.
    - Explore Mars fog of war via `Outpost` chains toward `WaterIce`, `Minerals`, and `Geothermal` deposits.
    - Counteract Mars dust storms by prioritizing `GeothermalPlant` / `Reactor` and using `Order::SendMarsSupply` only for true life-support emergencies.
    - Pursue all three Phase 2 goals (`MarsFoothold`, `MarsPropellantLink`, `MarsTerraforming`) with difficulty scaling across `AiParams::{easy, normal, hard}` (e.g. storm preparedness, supply discipline, multi-layer budgeting).
- **Tests:** deterministic AI decision tests across `PlayerView` snapshots (before arrival, clear Mars, regional/global dust storm, catch-up launch) and full AI-vs-AI Phase 2 completion tests.

#### P2.10 Sim CLI Phase 2 mode and balance pass
- **Goal:** measure and tune Phase 2 pacing, superpower balance, and pioneer vs catch-up fairness using `crates/sim`.
- **Work:**
  - Extend `crates/ai/src/selfplay.rs` (`PlayerOutcome`, `GameOutcome`, `play_game`) and `crates/sim/src/lib.rs` with `--mode phase1|full|mars`.
  - Add Phase 2 statistics: Mars arrival turn distribution, turns from arrival to each Mars goal and campaign win, pioneer vs non-pioneer campaign win rate, superpower Mars win-rate parity, dust-storm frequency and Mars shortage rate.
  - Run large batches (`--games 500 --players 2,4,8 --difficulty easy,normal,hard`), tune `crates/core/src/data/` tables until target windows are met (target: 35–60 turns on Mars in standalone `mars` mode; catch-up players win a meaningful share when pioneers stall), document results in `docs/balance/mars.md`, and commit `docs/balance/mars-baseline.json` for CI checks.
- **Tests:** `crates/sim` report schema tests, job-count determinism tests (`--jobs 1` vs `--jobs 4`), and baseline regression check.

### Track D — Client, visuals, and audio

#### P2.11 Protocol, WASM API, saves, and golden hash
- **Goal:** expose the complete Phase 2 state cleanly across the WASM and multiplayer boundaries (`AGENTS.md` §4.3, ADR 0003).
- **Work:**
  - Bump `RULES_VERSION` (in `crates/core/src/data/rules.rs`) and `PROTOCOL_VERSION` (in `crates/wasm/src/game.rs`, `web/src/protocol.ts`, `web/src/net-protocol.ts`).
  - Extend `crates/core/src/save.rs` order tokens (e.g. `DemolishMars`, `SendMarsSupply`, `ScenarioKit` & `VictoryMode` header fields) and add save round-trip + version-mismatch tests.
  - Add a golden scripted full-campaign game test in `crates/core/src/tests.rs` covering Phase 1 → LaunchColonyShip → dust storm → Mars build/demolish → Mars campaign win.
  - Expose new Mars rules tables (`mars_climate`, `mars_buildings`, `mars_goals`, `kits`, `victory_modes`) via `GameHandle::rules()` and add `valid_sites_mars` support for all Mars buildings.
  - Update TypeScript wire types (`web/src/protocol.ts`, `web/src/net-protocol.ts`), `web/src/host-coordinator.ts`, `web/src/net-session.ts`, and `docs/protocol.md`. Keep `server/` relay untouched (it forwards opaque JSON).
- **Tests:** `cargo test --workspace`, `web/src/core-game` & `net-session` unit tests.

#### P2.12 Mars visual identity (palette, terrain atlas, models, and dust overlay)
- **Implemented:** layered terrain textures via the shared settings toggle, a Mars colony and six dedicated textured models, a geothermal outcrop,
  and static dust veils. The orbital schematic has a textured Mars globe, a ring and a transfer curve. See [art and audio style](art/style.md).
- **Goal:** make Mars immediately unmistakable on screen while preserving accessibility and bundle budgets.
- **Work:**
  - Add a Martian palette (`MARS_TERRAIN_FILL`: dusty ochre plains, rust-red highlands, dark basalt crater floors, pale iron-oxide ridges) and warm dusty ambient/side-wall shading in `web/src/canvas-renderer.ts` and `web/src/relief.ts` (keyed by active layer in `ViewState`).
  - Generate an original MIT-licensed `web/src/assets/mars-terrain.webp` atlas (matching the 3×2 grid layout of `lunar-terrain.webp`), document its prompt and license in `docs/art/style.md`, and add a Settings toggle (or reuse the terrain textures toggle) plus lazy loading if needed to stay under the 260 KiB gzip initial bundle budget (`scripts/check-bundle.mjs`).
  - Add faceted 3D geometry (`web/src/building-models.ts`) and silhouettes (`web/src/building-shapes.ts`) for `MoxiePlant`, `SabatierPlant`, `GeothermalPlant`, `Reactor`, `MarsLaunchpad`, `AtmoProcessor`, and `DepositKind::Geothermal` (distinct steam-vent shape so colour is never the only cue).
  - Draw a subtle animated/static dust-haze overlay on the Mars canvas during `Regional` / `Global` dust storms (respecting `prefers-reduced-motion`).
- **Tests:** extend the building-shape/model completeness guard tests in `web/` and run `npm run check:bundle`.

#### P2.13 Mars HUD, climate/goal panels, and Three.js orbit view
- **Goal:** give players clear controls for dual-layer management and Mars climate/goals without cluttering Phase 1.
- **Work:**
  - Enhance the layer switcher in `web/src/game-ui.ts` with keyboard shortcut (`M` or `Tab`-accessible buttons) and non-colour-only alert badges when Mars has an active shortage, dust storm, or completed construction while viewing the Moon (and vice versa).
  - Update `web/src/view-model.ts` and `web/index.html` to display Mars-local life-support net/shortage when on the Mars layer, a Mars Dust & Atmosphere meter (numeric + hatched/patterned bar, never colour-only), Phase 2 Goal cards (`MarsFoothold`, `MarsPropellantLink`, `MarsTerraforming`), and a Campaign Victory banner/dialog.
  - Update `web/src/events.ts` for all new Mars events and `RejectReason` codes.
  - Extend the lazy-loaded Three.js `web/src/orbit-view.ts` to show Mars, `MarsOrbit` (if added in `P2.7`), and active colony-ship / supply transit arcs.
  - Enforce CSP rules strictly: zero inline `style` attributes (all dynamic positioning/widths via `web/src/dom.ts` CSSOM).
- **Tests:** `web/src/view-model.test.ts` and `events.test.ts` covering Mars life support, dust status, and all Phase 2 goals.

#### P2.14 Bilingual locales, audio cues, and accessibility pass
- **Goal:** 100 % `en` and `it` translation parity, non-intrusive Mars audio, and full keyboard/screen-reader accessibility.
- **Work:**
  - Update `locales/en.json` and `locales/it.json` simultaneously: replace the outdated `event.mars_arrived` text, add all Mars terrain/deposit/building/goal/climate/event/reject/tip/scenario keys with proper ICU plural rules (`{count, plural, ...}`).
  - Add subtle synthesized Web Audio cues in `web/src/audio.ts` (storm warning/clear, colony arrival) and an optional Mars harmonic chord variation in `web/src/music.ts` (off by default, started only after gesture, never the sole signal).
  - Run an accessibility pass (axe-core, keyboard-only navigation across Moon↔Mars, 360 px mobile layout, screen-reader live announcements for dust storms and Mars arrivals).
- **Tests:** `npm run check:locales`, `npm run lint`, `npm run typecheck`, `npm test`, and Playwright axe checks in `en` and `it`.

### Track E — Tutorial and exit

#### P2.15 Mars tutorial lesson (`T.8`) and Playwright E2E suite
- **Goal:** teach Phase 2 interactively and verify the full browser loop (single-player and online) against the production build.
- **Work:**
  - Author `data/scenarios/mars.json` using the `MarsLessonKit` from `P2.8` (teaching colony arrival, layer switching, Mars fog of war, building `MoxiePlant` / `GeothermalPlant` / `IceMiner` / `Greenhouse`, handling a dust storm, and reaching the Mars foothold), with `en`/`it` texts following the `docs/translating.md` style guide (using `{ui_*}` and `{b_*}` placeholders).
  - Verify `web/src/lessons.test.ts` plays `mars.json` to completion against the real WASM engine.
  - Add `tests/e2e/mars.spec.ts`: start the standalone Mars Scenario, switch Moon↔Mars, build & demolish on Mars, verify dust-storm HUD and zero CSP violations (`web/public/_headers`), and run a 2-browser online Mars test against local `wrangler dev` verifying Mars fog of war holds between seats.
- **Tests:** `npm test` (including `lessons.test.ts`) and `npx playwright test --trace off`.

#### P2.16 Phase 2 acceptance
- **Goal:** verify every quality gate and update project documentation before merging to `main`.
- **Acceptance criteria:**
  - [ ] All baseline checks in `AGENTS.md` §0 pass (`check-no-float.sh`, `cargo fmt`, `cargo clippy`, `cargo test --workspace`, `build:wasm`, `check:locales`, `lint`, `typecheck`, `vitest`, `build`, `check:bundle`, `check-licenses.mjs`, server tests, Playwright e2e).
  - [ ] Headless simulator (`ad2028-sim`) confirms Phase 2 balance targets in both `full` and `mars` modes; `docs/balance/mars-baseline.json` passes CI check.
  - [ ] A human completes a standalone Mars Scenario and a full Moon→Mars game in the browser (single-player and online via relay), in both `en` and `it`, with zero console/CSP errors.
  - [ ] `AGENTS.md`, `docs/extending.md`, and `CHANGELOG.md` updated to reflect Phase 2 completion.

---

## 4. Risks and mitigations

| Risk | Impact | Mitigation |
| ---- | ------ | ---------- |
| Frequent `RULES_VERSION` / golden-hash churn across `P2.1`–`P2.7` | Breaks saves and creates noisy diffs during parallel PRs | Land `P2.1`–`P2.7` core rules in cleanly scoped PRs and record the new full-campaign golden hash in `P2.11` (and update `AGENTS.md` / commit messages deliberately). |
| Bundle size budget (260 KiB gzip initial, 60 KiB max chunk) | Adding `mars-terrain.webp` + new 3D models could breach CI `check:bundle` | Keep `mars-terrain.webp` compact (≤ 25 KiB) or dynamically import terrain atlases on demand; verify with `npm run check:bundle` on every Track D PR. |
| Dual-layer cognitive overload (managing Moon + Mars together) | Players miss shortages or stalled queues on the inactive layer | Add non-colour-only alert badges on the Moon/Mars switcher button (`P2.13`) and keep Moon bases self-sustaining once Phase 1 is complete. |
| AI struggling to balance Moon vs Mars budgets | One-sided races or stalled Phase 2 games | Give `crates/ai` explicit phase-weighted build quotas (`P2.9`) and validate across 500+ seeds in `crates/sim` (`P2.10`). |
| Online `PlayerView` message growth with two maps | Larger WebSocket frames or relay size-cap hits | Keep Mars radii compact (`MARS_RADII`), enforce fog of war (`P2.3`), and verify frame sizes in `tests/e2e` and `web/src/soak`. |

---

## 5. Open design questions for the owner

Status: **decided (2026-11-29).** All seven proposals below were adopted and recorded in ADRs `0004`–`0006` and `AGENTS.md` §8:

| # | Question | Proposal |
| - | -------- | -------- |
| 1 | **Economy model across Moon and Mars:** unified `Stock` for everything, fully separate Mars stockpiles, or hybrid? | **Hybrid (ADR 0004):** shared `Credits`, `Minerals`, `Propellant`, `Helium3` (with `MARS_COST_PERMILLE` friction), but **isolated Mars life support** (`Oxygen`, `Water`, `Food`, `Energy`) so Mars must sustain its own crew unless supplied via `SendMarsSupply`. |
| 2 | **Helium-3 sink (`AGENTS.md` §0):** how should `Helium3` matter in Phase 2? | **Mars `Reactor` (`P2.5`):** consumes lunar `Helium3` to generate high, dust-storm-proof `Energy` on Mars, giving lunar He-3 mines strategic late-game value. |
| 3 | **Mars orbital layer:** should Mars have its own orbital slots (`OrbitalNode::MarsOrbit`) or stay surface-only? | **Include `MarsOrbit` (`P2.7`):** adds `OrbitalMirror` / `MarsComms` slots contested under ADR 0002, reusing the existing orbital mechanics and Three.js view. |
| 4 | **Campaign victory rule:** does Phase 2 end the game on completing all 3 Mars goals, and should Phase 1-only remain selectable? | **Yes to both (ADR 0005):** completing all 3 Mars goals wins a `FullCampaign` or `MarsScenario` game, while `VictoryMode::Phase1Only` remains an option in New Game / Lobby. |
| 5 | **Standalone Mars Scenario:** playable directly from New Game, or tutorial-only? | **Playable directly (`P2.8`):** offer "Mars Scenario" alongside "Full Campaign" in New Game / Lobby so players can play a shorter 40-turn Mars match anytime. |
| 6 | **Martian Pioneer advantage:** how strong should the first-finisher perk be? | **Head start + discounts, not exclusivity:** allow catch-up teams to launch too (`P2.1`), while Pioneers get faster transit (−2 turns), 25 % cheaper colony ship, and a larger landing life-support buffer. |
| 7 | **Mars terrain visuals (`P2.12`):** generate a `mars-terrain.webp` prototype atlas or ship procedural ochre shading first? | **Both behind the existing toggle:** ship procedural Martian ochre/relief first so gameplay PRs are unblocked, then add a compact MIT `mars-terrain.webp` atlas matching `docs/art/style.md`. |
