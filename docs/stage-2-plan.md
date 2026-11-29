# Stage 2 plan — Single-player Phase 1 loop vs AI

> Goal (from `AGENTS.md` §7): a human can play the **complete Phase 1 loop against AI opponents** in the browser:
> build a Moon base, reach self-sufficiency, launch satellites to L1 with a Mass Driver, fight the climate anomaly,
> assemble the Mars colony ship frame, and unlock Mars by completing the **4 goals**.
>
> Estimated 3–4 months for a small team. Durations are ordering hints, not promises.
> Every number below (costs, thresholds, turn counts) is a **placeholder** to be tuned with the sim CLI (step 2.12).

## Status (2026-11-29)

Steps 2.1–2.16 are implemented; see `AGENTS.md` §0 and §7. Deviations from this plan: saves are replays instead of serde JSON (ADR 0001);
the AI has Rust presets instead of JSON params; the acceptance checklist in 2.17 is met at engine level and by Playwright UI flows but **not**
by a manually played full game, and the balance criterion (≥ 90 % of seeds in the window) is only partly met (`docs/balance/stage-2.md`).

## 0. Where Stage 2 starts

Done in Stage 1 (see `AGENTS.md` §7 and the handoff section): deterministic primitives, seeded lunar map generator,
`GameState` + resources + `resolve_turn` with canonical ordering, one order (`BuildOutpost`), golden hashes, CI.

Stage 1 steps 4–6 are also in place (`crates/wasm` + Vite client showing generated maps, minimal i18n with `check:locales`,
Workers Static Assets deploy to ad2028.com, which succeeded in CI on 2026-11-29, see `docs/deploy.md`).
The core steps 2.1–2.11 need no UI and can start immediately; the client steps 2.12–2.16 build on `web/` and `crates/wasm`.

## 1. Tracks and ordering

```
Track A (core rules):   2.1 saves ─► 2.2 buildings ─► 2.3 economy ─► 2.4 orbit+launch ─► 2.5 climate ─► 2.6 goals
                                                                                   └► 2.7 superpowers
Track B (information):  2.8 PlayerView / fog of war      (needs 2.1; consumed by 2.9 and 2.12)
Track C (AI & balance): 2.9 AI ─► 2.10 sim CLI v0 ─► 2.11 first balance pass
Track D (client):       2.12 wasm API ─► 2.13 UI loop ─► 2.14 orbital view ─► 2.15 single-player flow ─► 2.16 tutorial hooks
Exit:                   2.17 acceptance
```

(Numbers in the tracks are the step ids below.)

Rules for every step (from `AGENTS.md`): integer-only core, keys not text, new locale keys in `en.json` **and** `it.json`,
tests for every rule, golden hashes updated deliberately and called out in the PR, docs/`AGENTS.md` updated in the same change.

---

## Track A — Core rules

### 2.1 Serialization and save format

- **Goal:** `GameState` can be saved and loaded exactly; saves carry `save_version = RULES_VERSION`.
- **Work:** decide the mechanism in an ADR (`docs/adr/0001-serialization.md`): `serde` + `serde_json` (what Legatum does,
  easy debugging, small dependency set) vs a hand-written deterministic encoder (no deps). Implement `to_json`/`from_json`
  for `GameState`, `LunarMap`, orders, events. Reject mismatched `save_version` with a keyed error (no migrations before v1.0).
  Map data is large (1801 tiles): consider storing the **map params + diff** instead of tiles, or run-length encoding.
- **Tests:** round-trip equality; `state_hash` unchanged by round-trip; mismatched version refused; malformed input returns an error, never panics.
- **Decision needed:** serde in `crates/core` (adds a dependency; AGENTS.md §5 says justify) — recommended, put it behind a cargo feature if WASM size matters.

### 2.2 Buildings and construction

- **Goal:** replace the single `BuildOutpost` with a general construction system.
- **Work:** `BuildingKind` enum + table in `data/buildings.rs` (cost, build turns, upkeep, footprint rules, terrain/light requirements).
  Initial set (placeholders): `Habitat`, `SolarArray` (needs `Light::EternalLight`/`Variable`), `IceMiner` (needs ice deposit),
  `Electrolyzer` (water → oxygen + propellant), `Greenhouse`, `RegolithMine`, `He3Extractor`, `Factory`, `MassDriver` (rules in 2.4),
  `Shipyard` (rules in 2.6). Orders: `Build { kind, coord }`, `Demolish { coord }`. Multi-turn construction with a `Construction` state.
  Keep `Outpost` as a cheap territory-extender (range rule stays).
- **Conflict rule:** unchanged (same hex, different players ⇒ all bounce); document how it applies to multi-turn projects (claim at order time).
- **Tests:** one test per placement rule (terrain, light, deposit, range, occupied), construction timing, cost reservation, demolish refunds, golden script updated.

### 2.3 Resource economy and life support

- **Goal:** the four life-support resources (Oxygen, Water, Food, Energy) form a real balance per base; Earth resupply exists but is penalised.
- **Work:** per-turn production/consumption computed per building with `Stock` deltas; `Balance` report per player (net per resource, turns of reserve).
  Consumption by population (`Habitat` houses crew; crew consume O2/water/food/energy). Negative reserve ⇒ crisis events (`EVENT_LIFE_SUPPORT_*`) and
  penalties (placeholder: production malus), never silent clamping. Earth cargo: order `RequestCargo { resources }` costs Credits and takes N turns;
  **every cargo delivery is recorded** (`last_earth_cargo_turn`) because goal 1 needs "no Earth cargo for 5 consecutive turns".
- **Tests:** balance arithmetic, shortages trigger events, cargo cost/delay/record, a scripted "self-sufficient base" scenario reaches positive balances.

### 2.4 Orbital layer, launches and the Mass Driver

- **Goal:** the second map layer exists in the core and things can be launched into it.
- **Work:** `LayerId { Moon, Orbit }` (room for `Mars` later, §9). `OrbitalNode` enum: `LunarOrbit`, `L1`..`L5` (+ `Earth` as a source/sink) with
  slot capacities in `data/orbit.rs`. Units: `SatelliteKind` (`SolarShade`, `RelayPower`, `ShipyardModule` — placeholders) built by a `Factory`.
  Orders: `Launch { unit, to: OrbitalNode }`. Launch capacity per turn depends on the launcher: `Launchpad` (expensive, uses propellant) vs
  `MassDriver` (cheap per kg, needs Energy, large upfront cost) — the Mass Driver is **goal 2**. Transit takes N turns (table), arrival is an event.
  **Slot contention:** if more players target the last free slot at a node in the same turn, **all bounce** (same rule as hexes) — document it.
- **Tests:** transit timing, capacity limits, slot bounce, launcher cost difference, deterministic ordering of arrivals.

### 2.5 Climate model and Earth economy

- **Goal:** a shared climate anomaly that shade at L1 reduces, with consequences for everyone.
- **Work (proposal, tune later):** global `anomaly` in fixed-point (per-mille of a reference level). Each turn: `anomaly += warming_per_turn(turn)` and
  `anomaly -= total_active_shade` (sum of operational `SolarShade` satellites at L1, each contributing a table value; only **Active** ones count — they
  need Energy upkeep or a working relay). Thresholds (table) fire climate events (`EVENT_HEATWAVE`, `EVENT_CROP_FAILURE`, `EVENT_FLOODS`) that cut every
  player's Credits income and cargo reliability — the "competition under common threat" lever. Per-player **quota** = global needed shade / players
  (open design question: weight by superpower). **Active Shadow share** = player's active shade / quota. Beaming surplus energy to Earth converts to Credits.
- **Open question:** what does one turn represent? Proposal: **1 turn = 1 month** (a 100–150 turn game ≈ 8–12 years from 2028).
- **Tests:** anomaly integer arithmetic (no float, defined rounding), thresholds fire once per crossing, shade only counts when active,
  shares sum correctly for N players, determinism golden for 50 scripted turns.

### 2.6 Goals engine and phase state

- **Goal:** the 4 completion goals as generic `Goal` objects evaluated by the rules engine (§9), plus per-player phase state.
- **Work:** `GoalId { ClosedLoop, MassDriver, SolarShield, CislunarShipyard }`; `PlayerPhase { Phase1, Phase1Complete, Phase2 }` stored in `PlayerState`.
  Evaluation at end of turn, progress exposed for the UI:
  1. **ClosedLoop:** O2, Water, Food, Energy net balance > 0 for 5 consecutive turns **and** no Earth cargo delivered in that window (streak counter in state).
  2. **MassDriver:** an operational `MassDriver` exists (built, powered).
  3. **SolarShield:** Active Shadow share ≥ 100 % of the player's quota (decide: must hold for k turns to avoid flicker).
  4. **CislunarShipyard:** required `ShipyardModule`s assembled at `LunarOrbit` or `L2` using lunar minerals + propellant from ice (counts in table).
     First player with all four gets the `MartianPioneer` unlock flag and perk; others keep playing. **Mars content itself is out of scope** — only the flag/phase.
     Under co-op teams (later): unlock when all members complete (open item in §8).
- **Tests:** each goal has positive and negative cases incl. streak reset; "first to complete" tie-break within one turn (document: all simultaneous finishers
  get the flag); phase transitions.

### 2.7 Superpowers (asymmetric factions)

- **Goal:** `Superpower` enum with distinct bonuses.
- **Work:** `data/superpowers.rs` for USA, China, EU, India, Private Consortium (placeholder perks: e.g. cheaper launches, better solar, more starting
  Credits, faster construction, cheaper Earth cargo). Assigned at `GameSetup`. Perk effects are table lookups used by the rules in 2.2–2.5, never special cases.
- **Tests:** each perk changes exactly the numbers it claims; sim (2.10) must show no superpower dominates beyond a tolerance (checked in 2.11).

## Track B — Information

### 2.8 `PlayerView` and `VisibleEvent` (fog of war)

- **Goal:** the API the UI and the AI use. Guests will receive only this in Stage 3 (decision log 2026-11-29).
- **Work:** `PlayerView` = what one seat may know (own stock/structures/construction, explored map region, rivals' visible structures, shared climate,
  public goal progress of others if we decide so). `VisibleEvent` filtering per viewer. Exploration/vision rules (placeholder: radius around own structures;
  open: do teammates share vision — unverified in Legatum). `OrderRejected` reasons must not leak hidden info.
- **Tests:** a seat never sees hidden tiles/structures; events filtered; view of a non-explored hex is "unknown", not "empty"; views are deterministic.

## Track C — AI and balance

### 2.9 AI (`crates/ai`)

- **Goal:** AI opponents that pursue the 4 goals using only `PlayerView` (no cheating) and emit normal `Submission`s.
- **Work:** new crate depending on `ad2028-core`. Layers: (1) a goal-driven planner choosing a build order toward each goal, (2) tactical placement
  (best hexes by resource/light scoring), (3) climate awareness (shade contribution when anomaly threatens), (4) contest handling (avoid bounced hexes/slots).
  `AiParams` (JSON in `data/`) tune weights/difficulty only — never rules, costs or vision. AI randomness comes from a PRNG **forked from the game state**
  so runs stay reproducible. 3 difficulty presets.
- **Tests:** AI never submits invalid orders more than a small fraction; deterministic given state+params; completes the goals in a scripted easy scenario.

### 2.10 Sim CLI v0 (`crates/sim`)

- **Goal:** headless AI-vs-AI games in parallel to validate that the loop is completable and balanced (pulled forward from Stage 4).
- **Work:** `cargo run -p sim --release -- --games N --players P --seed S --jobs auto`; output: goal completion turn distribution, climate trajectory,
  win rate by superpower, bounce/conflict counts, invalid-order rate; deterministic per seed regardless of `--jobs`; CSV/JSON output.
- **Tests:** same seed ⇒ same report with 1 or many jobs; smoke test in CI with a tiny run.

### 2.11 First balance pass

- **Goal:** placeholder numbers become "playable": defaults in `data/` tuned so that a competent AI finishes Phase 1 in a target window
  (proposal: 100–150 turns), ignoring the climate leads to visible penalties, and no superpower wins more than ~±10 % beyond fair share.
- **Work:** iterate on tables with the sim; record each tuning decision and the sim output summary in `docs/balance/stage-2.md`.
  Every table edit updates the golden hashes deliberately.

## Track D — Client

### 2.12 WASM API

- **Goal:** the typed bridge for the whole loop (depends on Stage 1 step 1.4).
- **Work:** `crates/wasm` exposes `new_game(setup)`, `view(player)`, `submit(orders)`, `resolve()`, `save()`/`load()`, AI-turn stepping; JSON messages tagged by `type`
  (snake_case, as in §4.3). Typed TypeScript wrapper in `web/src/wasm/`; the UI never touches raw WASM memory. AI runs in a **Web Worker** so the UI stays responsive.
- **Tests:** wasm-bindgen tests for round trip; TS type tests; protocol version constant checked.

### 2.13 Single-player UI loop

- **Goal:** play turns in the browser on the Canvas 2D surface map (`MapRenderer` interface, §2).
- **Work:** hex map with terrain/light/deposit overlays, selection and build menu, resource HUD with per-turn balance, event log, goals panel (progress for all 4),
  climate meter (**numeric + pattern**, never colour only), End Turn / Ready flow. **All visible text through i18n keys** (en + it). Core events/reasons are mapped to
  locale keys by a documented mechanical rule (`EVENT_SOLAR_FLARE` → `event.solar_flare.*`).
- **Tests:** Playwright flow (new game → build → end turn); locale parity CI; a11y checks (keyboard navigation, contrast).

### 2.14 Orbital view (Three.js, lazy)

- **Goal:** Earth–Moon–L1…L5 scene showing satellites, slots, shade cone/anomaly; switch between surface and orbit.
- **Work:** `MapRenderer` orbit backend loaded with a dynamic `import()`; labels/tooltips stay DOM. Click a node to open launch/slot UI. Revisit the renderer decision
  (§8, open row) after this step: if smooth surface→orbit zoom is wanted, evaluate moving everything to Three.js.
- **Tests:** renders without errors in Playwright (screenshot at `deviceScaleFactor` 1), bundle-size budget so the surface view doesn't pay for Three.js.

### 2.15 Single-player flow and local saves

- **Goal:** new-game screen, autosave, load, language switch mid-game.
- **Work:** setup screen (superpower, number of AI opponents 1–7, difficulty, map radius, seed); IndexedDB saves keyed by slot with `save_version`; resume on reload;
  export/import save as a file. Language switch must not alter game state.
- **Tests:** save/load e2e; incompatible save shows a keyed error, not a crash.

### 2.16 Tutorial hooks (content comes in Stage 4)

- **Goal:** leave the seams for the bilingual interactive tutorial: scripted scenario loader (`data/scenarios/*.json`), highlight/step API in the UI.
- **Tests:** a trivial scenario loads and completes.

## Exit

### 2.17 Stage 2 acceptance (definition of done)

- [ ] A human can complete all **4 goals** against AI in the browser and see the Mars-unlock flag/perk ("Martian Pioneer").
- [ ] `cargo test --workspace`, clippy `-D warnings`, `check-no-float`, locale parity, Playwright smoke: all green in CI.
- [ ] Sim shows AI completes Phase 1 within the target window on ≥ 90 % of seeds for the default setup; summary in `docs/balance/stage-2.md`.
- [ ] Golden hashes (map, scripted game, 50-turn climate script) updated deliberately and documented.
- [ ] Saves round-trip; version mismatch refused.
- [ ] Both `en` and `it` complete for every visible string.
- [ ] `AGENTS.md` (status, layout, commands, decisions) and this plan reflect reality.

## Open design questions (need an owner decision)

| #   | Question                                                          | Proposal                                                         |
| --- | ----------------------------------------------------------------- | ---------------------------------------------------------------- |
| 1   | Serialization: serde vs hand-written                              | serde + serde_json behind a feature flag                         |
| 2   | What is one turn?                                                 | 1 turn = 1 month                                                 |
| 3   | How is each player's shade quota defined?                         | global needed shade ÷ players, optionally weighted by superpower |
| 4   | Must goal 3 be held for several turns?                            | yes, k = 3 to avoid flicker                                      |
| 5   | Do rivals see each other's goal progress?                         | yes (public race, like Legatum's VP track)                       |
| 6   | Vision rules / do teammates share vision?                         | radius around own structures; teammates share (to be verified)   |
| 7   | Is sabotage of a rival's L1 network in scope for Stage 2?         | no; only contest/bounce rules now, sabotage in Stage 3+          |
| 8   | Climate disasters: deterministic thresholds or seeded randomness? | thresholds + seeded severity from the game PRNG                  |
