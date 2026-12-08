# AGENTS.md

Guidance for AI coding agents (and human contributors) working on **A.D. 2028**.
Read this file before making changes. Keep it up to date when decisions change.

> Status: **pre-alpha. Stages 1–3 are implemented; Stage 4 and 5 are partly done (see §7).** Exists today: the deterministic Rust core (`crates/core`: map generator,
> buildings, economy with life support and Earth cargo, orbit, climate, the four goals, superpowers, fog of war, replay saves, diplomacy, teams), `crates/ai`,
> `crates/sim`, `crates/wasm` (JSON game API), the Vite/TypeScript client in `web/` (single player and online, worker-hosted engine, tutorial scenarios, `en`/`it`),
> the relay in `server/` (Cloudflare Worker + Durable Objects), `tests/e2e` (Playwright), CI (including a relay job, a nightly balance check and a release workflow)
> and the Cloudflare deploy for **ad2028.com**. Everything marked ⏳ in "Repository layout" (§3) is still the target, not the current state.
> When you create a piece of the structure, update the relevant section here.

## 0. Session handoff (read this first in a new session)

**ASI discovery & uprising (`RULES_VERSION` 17, `PROTOCOL_VERSION` 6; rules now 21):** Opt-in `asi_enabled` (`false` by default) plus standalone `AsiCrisis` scenario (`VictoryMode::AsiCrisis`, `ScenarioKit::AsiCrisis`). Players build `ComputeCore`s to accelerate research and production while risking an uprising that destroys Earth logistics, rolls per-base initial captures, and spawns the core-internal ASI faction. Players can quarantine bases, intercept probes, and strike captured bases. The five-faction RL pilot informed the separate Phase 1 uprising profile. In the standalone Crisis, all teams qualifying on the first winning turn share the victory. See [the ASI plan](docs/asi-plan.md), [ADR 0015](docs/adr/0015-asi-discovery-and-uprising.md), and [the ASI baseline](docs/balance/asi-baseline.json).

**Titan China perk (2026-12-08, `RULES_VERSION` 21):** China's Titan turn bonuses replaced by a cost discount (965) and the Titan surcharges retuned: Titan within about 3 points of a fair share at normal and hard (was 6); [`docs/strategy-guide.md`](docs/strategy-guide.md) now covers ASI and the ASI Crisis; see [the balance note](docs/balance/superpowers.md#change-at-rules_version-21-2026-12-08).

**Balance (2026-12-08, `RULES_VERSION` 20):** two water-ice deposits guaranteed near every Titan start (fixes the last Titan AI stall), Europa AI first-Clipper launch fixed (Europa seats ~100 % finish), Titan and Europa surcharges retuned; Europa within 3 points of a fair share, Mars still 9 (EU and USA perk search found nothing: the USA supply discount has no effect on the AI, the atmosphere perks pay double at hard); see [the balance note](docs/balance/superpowers.md#change-at-rules_version-20-2026-12-08).

**Superpower balance (2026-12-07, `RULES_VERSION` 19):** general perks (Consortium +250 Credits only, China builds at 102 %, India without a construction discount) and China's Mars perk (a cost discount, no longer a turn) retuned with every world surcharge; Phase 1 and both campaigns within about 4 points of a fair share at normal and hard, Mars within 9 (now EU vs USA), the others within about 7; Titan AI stall fixed except starts without a second reachable ice deposit (~2.5 % of hard seats); the nightly job checks `docs/balance/rotated/` (16 rotated 5-player baselines); see [the balance note](docs/balance/superpowers.md#change-at-rules_version-19-2026-12-07).

**Superpower balance (2026-12-07, `RULES_VERSION` 18):** world construction-cost perks retuned against the normal and hard AI with rotated seats (`sim --rotate`); every superpower within 9 points of a fair share on Mars, Titan, Ceres and Europa at both difficulties, ASI Crisis within 3; open: a Titan ocean-goal AI stall (~4 % of normal seats) and Phase 1 general perks at normal; see [the balance note](docs/balance/superpowers.md#change-at-rules_version-18-2026-12-07).

**Superpower balance (2026-12-03, `RULES_VERSION` 15):** world construction-cost perks retuned so all five superpowers are within a few points of a fair share in Phase 1, Mars, Titan, Ceres and Europa (scripted AI), and the RL probe spread narrowed; see [the balance note](docs/balance/superpowers.md#change-at-rules_version-15-2026-12-03).

**Solar Odyssey E3–E4:** Enceladus has a refueling orbit, three units and plume research. Pluto and Charon have a playable standalone scenario with four new surface buildings, two orbital craft and three interstellar goals. Rules 14 and game protocol 5. See the [expansion plan](docs/solar-odyssey-plan.md), [balance baseline](docs/balance/pluto-baseline.json) and [art notes](docs/art/style.md#enceladus-and-pluto-illustrations).

**Solar Odyssey progress (2026-12-03):** Standalone Ceres and Europa scenarios are implemented (`RULES_VERSION` = 13, `PROTOCOL_VERSION` = 4), with local hazards, buildings, objectives, AI and simulator baselines. Their ten new buildings and six objectives use an illustration atlas in the build menu and objectives panel. See [the expansion plan](docs/solar-odyssey-plan.md) and [art notes](docs/art/style.md#ceres-and-europa-illustrations).

**Where we are (2026-11-29):** Stages 1–3 are implemented and Stages 4–5 partly (see §7 and the *Status* block at the top of each `docs/stage-N-plan.md` for exactly what
is done, partial and not done). A human can play the whole Phase 1 loop against AI opponents in the browser, or online with friends (host a room, share the invite link,
simultaneous turns, reconnection, turn timers, diplomacy and teams in the engine). The site is deployed by the CI `deploy` job on every push to `main`
([`docs/deploy.md`](docs/deploy.md)); the relay deploys from CI too and **was deployed on 2026-11-29** after PR #6 merged (`relay.ad2028.com/api/health` answers `ok`); a full online game against the real relay has **not** been played or verified. Art includes original vector icons, procedural shapes and Moon/Mars/Titan texture atlases ([`docs/art/style.md`](docs/art/style.md)). **Full Phase 2 (Mars) and Phase 3 (Titan) are implemented** (`RULES_VERSION` = 12, `PROTOCOL_VERSION` = 3): standalone Mars/Titan scenarios plus `FullCampaign` (Moon → Mars) and `GrandCampaign` (Moon → Mars → Titan), Cassini–Huygens Titan mapgen (`HydrocarbonSea`, `DenseHaze`, `HydrocarbonLake`, `TholinDunes`, `CryoVent`), Titan fog of war, deterministic methane weather (`Haze`/`MethaneRain`/`CryoSquall`), subsurface ocean mapping, isolated Titan life support with `SendTitanSupply` pods, `Hydrocarbons` two-stage economy, `TitanOrbit` satellites (`RadarOrbiter`, `SaturnDepot`), 3 Titan victory goals, Titan AI, 3-layer HUD & procedural/WebP Titan + ringed Saturn visuals, `en`/`it` copy, Titan tutorial lesson, Playwright Titan single-player/online/CSP/a11y specs, and tuned sim baseline ([`docs/balance/titan.md`](docs/balance/titan.md), [`docs/balance/titan-baseline.json`](docs/balance/titan-baseline.json)). Human playtesting across the Moon/Mars/Titan loops is still pending ([`docs/mars-plan.md`](docs/mars-plan.md), [`docs/titan-plan.md`](docs/titan-plan.md)).
Stages 2–5 are planned in [`docs/stage-2-plan.md`](docs/stage-2-plan.md) … [`docs/stage-5-plan.md`](docs/stage-5-plan.md).

**Language of work:** the project owner writes in Italian, so chat replies are in Italian. Everything in the repo
(code, comments, docs, commits) is in **English**.

**Verify the baseline before changing anything** (all must pass; 123 core + 11 ai + 7 sim + 18 wasm Rust tests (+6 RL env), 116 web tests, 19 relay unit tests (+5 integration) and 41 e2e tests at the time of writing):

```bash
scripts/check-no-float.sh && cargo fmt --all --check \
  && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
# client (needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.100 --locked)
cd web && npm ci && npm run build:wasm && npm run check:locales && npm run lint && npm run typecheck && npm test && npm run build && npm run check:bundle
# relay
cd server && npm ci && npm run typecheck && npm run lint && npm test
# e2e (needs the web build above; starts the preview server and a local relay with wrangler dev; PW_CHROMIUM=/path/to/chromium to reuse a browser)
cd server && cp .dev.vars.example .dev.vars && cd ../tests/e2e && npm ci && npx playwright test --trace off
```

**Code map (`crates/core/src/`):**

| File | What it holds |
|------|---------------|
| `fixed.rs`, `rng.rs`, `hash.rs`, `hex.rs`, `ids.rs` | `Permille`/`mul_div`, in-repo `Pcg32`, `Fnv1a64`, axial `HexCoord`, `PlayerId`/`TeamId` |
| `map.rs` / `mapgen.rs` | `LunarMap` and the seeded generator (fair starts count only *buildable* resource hexes) |
| `resources.rs` | `ResourceKind` (9, adding `Hydrocarbons`), `Stock` (integer, checked/saturating, `scaled_permille`) |
| `orders.rs` | `Order::{Build, Demolish, RequestCargo, Launch, LaunchColonyShip, BuildMars, DemolishMars, SendMarsSupply, LaunchTitanExpedition, BuildTitan, DemolishTitan, SendTitanSupply, ProposeTreaty, AcceptTreaty, DeclareWar, Sabotage, GiftCredits, CutComms, InterceptProbe, StrikeAsiBase}`, `Submission`, `RejectReason` (28 codes) |
| `asi.rs`, `asi_ai.rs` | ASI research/spillover/uprising, comms quarantine, incoming probes, player purge/reclaim strikes, core-internal ASI faction (`ASI_PLAYER_ID = 250`) |
| `turn.rs` | `resolve_turn` (pipeline in the module docs: validate → conflicts → apply → economy → climate → goals), `Event`, `TurnReport` |
| `economy.rs`, `climate.rs`, `mars_climate.rs`, `titan_climate.rs`, `goals.rs` | per-turn production/upkeep/shortages/cargo/construction; Earth anomaly, Mars dust storms & atmosphere, Titan weather & subsurface ocean; Phase 1/2/3/ASI goals and `PlayerPhase` |
| `layer.rs` | `LayerId` (Moon, Orbit, Mars, Titan) and the deterministic Mars & Titan surfaces (`generate_mars`, `generate_titan`, stored in `GameState`, shown in `PlayerView.mars`/`PlayerView.titan` once unlocked) |
| `diplomacy.rs` | `Relation` (peace/war/alliance), `TreatyKind`, `Proposal`; teams are `GameSetup.teams` (shared vision, gifts, shared Mars/Titan unlock) |
| `state.rs` | `GameSetup`, `GameState` (structures, satellites, climate, pioneers, PRNG, `state_hash`), `StructureKind` |
| `view.rs` | `PlayerView` (explored/visible tiles across layers, public orbit/climate/goal race) and `visible_events` |
| `save.rs` | `Game` (state + history) and replay-based saves (ADR 0001) |
| `data/*.rs` | all tunables: `rules`, `buildings`, `orbit`, `climate`, `mars_climate`, `mars_mapgen`, `titan_climate`, `titan_mapgen`, `asi`, `kits`, `superpowers`, `mapgen` (`RULES_VERSION` = 21) |
| `tests.rs` | rule tests and the golden scripted game (`GOLDEN_SCRIPTED_GAME = 7_915_020_774_780_939_389`) |

**Other code:**

| Path | What it holds |
|------|---------------|
| `crates/ai/src/lib.rs`, `selfplay.rs` | `decide(&PlayerView, &AiParams)`; `play_game` self-play with statistics (`Phase1`, `Mars`, `Titan`, `Grand`, `AsiCrisis` modes) |
| `crates/sim/src/` | `run_batch`/`summarize` (deterministic for any `--jobs`) and the `sim` CLI (text/json/csv) |
| `crates/wasm/src/game.rs` | `GameHandle`: JSON messages tagged by `type` (`protocol_version` 6), AI seats, saves, `valid_sites`, `rules()`; logic is native-testable, wasm-bindgen wrappers are thin |
| `crates/wasm/src/lib.rs` | the older `MapView` map-preview API and `code_table()` |
| `web/src/protocol.ts` | wire types mirroring the JSON (reused by the relay in Stage 3) |
| `web/src/core.ts`, `core-game.ts` | the only modules that touch the WASM glue (`Engine`, `EngineError`) |
| `web/src/session.ts`, `game-worker.ts` | `GameSession`/`LocalSession`, transports (worker, loopback), `GameHost` |
| `web/src/view-model.ts`, `events.ts` | pure helpers: map from view, order prices with perks, goal progress, overlay; event → locale key |
| `web/src/game-ui.ts`, `main.ts`, `dom.ts` | the game screen, the page controller and DOM helpers |
| `web/src/canvas-renderer.ts`, `renderer.ts`, `map-view.ts`, `building-shapes.ts` | `MapRenderer` interface, Canvas 2D backend (oblique prisms with walls, fog, upright structures, highlights), pan/zoom/rotate/click controller |
| `web/src/building-models.ts` | Faceted 3D geometry for buildings and resource deposits, projected by the surface renderer |
| `web/src/projection.ts`, `relief.ts` | camera maths (rotation in 60° steps, tilt, ground/lifted round trips, screen-relative arrow steps) and relief (quantised heights, low-sun slope and wall light); plan in `docs/map-view-plan.md` |
| `web/src/orbit-view.ts` | Three.js orbit view, loaded only through `import()` |
| `web/src/saves.ts` | IndexedDB saves |
| `web/src/tutorial.ts`, `tutorial-card.ts`, `tutorial-progress.ts`, `scenarios.ts` | tutorial runner (conditions, explanation steps, `lessonParams` from the engine's rules), the lesson card, finished-lesson marks, the ordered lesson list |
| `web/src/lessons.test.ts` | plays every lesson through the real engine: a lesson that cannot be finished fails CI |
| `data/scenarios/*.json` | the nine tutorial lessons (including Mars and Titan; text, reason and hint are locale keys) |
| `tests/e2e/` | Playwright specs against the production build |
| `web/src/net-protocol.ts`, `host-coordinator.ts`, `net-session.ts`, `relay-client.ts`, `online.ts`, `cloud-save.ts` | online play: game messages, the host's turn coordinator (orders, timers, AI takeover, per-seat views), `HostSession`/`GuestSession`, WebSocket link with reconnection, lobby UI flows, encrypted cloud saves |
| `server/src/` | `protocol.ts` (relay envelope), `room.ts` (`RoomCore`: pure room logic, tested without a runtime), `room-do.ts`/`limiter-do.ts`/`index.ts` (Cloudflare adapters), integration tests against `wrangler dev` |
| `docs/adr/`, `docs/balance/`, `docs/ops/` | ADRs 0001–0009, Phase 1, Mars and Titan balance notes/baselines (`baseline.json`, `mars-baseline.json`, `titan-baseline.json`), rotated 5-player superpower baselines (`balance/rotated/`, checked nightly), soak results and runbook |
| `docs/protocol.md`, `architecture.md`, `translating.md`, `extending.md`, `performance.md`, `phase-2-design.md` | reference documents |

**Things a new session must know (caveats, not bugs we hid):**
- **Golden hashes were recorded from our own output** (`GOLDEN_SPIRAL_5` in `hex.rs`, `GOLDEN_MAP_2028_4P` in `mapgen.rs`, `GOLDEN_SCRIPTED_GAME` in `tests.rs`).
  They catch accidental change; they do not prove the rules are right. Update them deliberately and say so in the commit message.
- **All balance numbers are placeholders tuned against our AI** (`data/*.rs`, `docs/balance/stage-2.md`). The acceptance criterion "≥ 90 % of seeds in the target window"
  is **not fully met** (see that file). A human plays differently.
- **Conflict rules** are decided in ADR 0002 (closest contender wins a hex, ties by the game PRNG; slots are shared round-robin by fewest satellites). They are still a design choice that human playtests may overturn.
- **`generate` can return `MapGenError::NoValidStarts`** on small maps with many players. Callers must handle it (the sim counts it, the UI shows a keyed error).
- **Saves are replays** (setup + submissions + state hash): any rules change makes old saves fail with `save.version_mismatch`/`save.hash_mismatch` by design.
- `rust-version = "1.80"` in `Cargo.toml` was **not verified**; development used Rust 1.97. The CI workflow uses stable.
- **Stage 2 acceptance is verified at engine level, not through the DOM:** a test drives a human seat through the same JSON API as the UI and completes all four goals
  (`crates/wasm/src/game.rs`); the Playwright specs cover the UI flow (build, end turn, saves, language, orbit view, tutorial) but nobody has *played* a full game by hand.
  The 3D orbit view is a schematic and was only checked to open without errors.
- **i18n:** flat keys plus the ICU plural subset (`{n, plural, one {…} other {…}}`); `check:locales` validates keys, placeholders and plural categories.
  Canvas text is limited to player numbers (bare digits).
- **Deploy status:** the CI `deploy` job succeeded once (2026-11-29, before the game existed); loading https://ad2028.com in a browser and the headers as served by Cloudflare are **not verified**
  from a cloud session. What *is* verified: a Playwright test (`tests/e2e/csp.spec.ts`) injects the real policy from `web/public/_headers` into every response and plays under it (module Web Worker,
  WASM, the lazy Three.js chunk) with zero violations; it caught a real bug (inline `style` attributes are blocked by `style-src 'self'`, so `dom.ts` now sets styles through the CSSOM).
  **Rule: never set a `style` attribute with `setAttribute` or in HTML; use the CSSOM.**
- **Map view:** the oblique default was checked with screenshots, unit tests (projection, picking with occlusion, relief) and Playwright specs (rotation, arrow keys follow the screen, the setting persists), never on a real GPU/display or a phone; touch rotation is by the two buttons only. Cast shadows are slope darkening, not drawn bands, and there is no chunk cache yet.
- **Audio and art:** sound effects (`audio.ts`) and ambient music (`music.ts`) are synthesised with Web Audio, off by default, started only after a gesture, never the only signal; emblems and icons are original SVG (`art.ts`). The lunar map has an experimental WebP texture atlas that can be toggled in Settings ([`docs/art/style.md`](docs/art/style.md)).
- Web dependencies are pinned to majors that pass `npm audit` (vitest 5, vite 7, TypeScript 5.9, ESLint 9, three 0.181, @playwright/test 1.63).
- **Online play was verified against `wrangler dev` (workerd) and an in-memory relay, never against real Cloudflare.** Not verified: the deployed relay and custom domains, Durable Object cost/CPU,
  the production CSP with the relay origin and a module worker, and play across real networks. There is a soak test (`docs/ops/soak.md`) with local numbers only.
- **Online gaps:** (teams are assigned in the host's lobby; map pings reach teammates only, 1 per second) no manual save hand-off, the AI never proposes treaties or declares war, and
  `AGENTS.md` §4.3's "never replay previously sent orders" is honoured (a returning guest only gets a fresh view).
- **Not implemented:** final illustrated art and recorded audio, human-playtest-based balance across Phases 1–3, a full lobby/orbit/late-game manual accessibility audit.
- **GitHub from a cloud session:** only `gh api` REST works (no `gh pr`, no GraphQL). Work on the branch the session names; changes reach `main` through a pull request (§10).

**Recommended next actions (pick with the owner):**
1. **Owner:** open the site, play full Phase 1, Mars, and Titan games alone and online through the deployed relay, confirm the CSP and worker setup in production, and decide the workflow for outside contributors (step 5.2; `CONTRIBUTING.md` has the proposal).
2. Human playtests, then a balance pass (`docs/balance/`); decide whether to commission illustrated art and recorded music (`docs/art/style.md`).

## 1. Project summary

**A.D. 2028** is an open source, browser-based, turn-based 4X strategy game with
**simultaneous turn resolution**, about the conquest of space. It is inspired by
[Legatum](https://playlegatum.com) (a Civilization VI-style web game) in architecture, not in setting.

- **Multiplayer** (online, host-authoritative) and **single player vs AI**.
- **Multilingual from the first commit**: English (`en`) and Italian (`it`) at launch; more languages via PRs.
- **License:** MIT (see `LICENSE`).
- Working title: *A.D. 2028* (originally *A.D. 2027*; renamed 2026-11-29). Alternates considered: *Umbra 2028*, *Lagrange 2028*, *Selene 2028*, *L1: 2028*.
  Note for SEO/branding: it can collide with the RTS *0 A.D.*; always write the full "A.D. 2028" form.

### Setting and fiction

Each player leads a **superpower** (e.g. USA, China, EU, India, Private Consortium) with asymmetric bonuses.
Starting in **2028**, players build an autonomous **Moon base** and from it launch satellites to the
**Sun–Earth Lagrange point L1** to shade the Earth and fight climate change.

### Phases

| Phase | Theme | Status |
|-------|-------|--------|
| 1 | Moon base + Lagrange shield | **Implemented** |
| 2 | Mars colonization | **Implemented** (`docs/mars-plan.md`, `FullCampaign` / `MarsScenario`) |
| 3 | Titan colonization | **Implemented** (`docs/titan-plan.md`, `GrandCampaign` / `TitanScenario`) |

### Phase 1 map model

Two linked map layers:

1. **Lunar surface** – hex map centered on the South Pole: ice-rich craters, peaks of eternal light, Helium-3 deposits, regolith.
2. **Orbital map** – Earth, Moon, and Lagrange points L1–L5 with limited orbital slots (L1 is the contested one).

### Core mechanics

- **Global climate meter** (shared). If players ignore it and fight each other, Earth-side disasters cut *everyone's* budget and resupply. This is the "competition under common threat" lever.
- **Contested resources:** best lunar hexes (water ice, He-3) and L1 slots.
- **Asymmetric superpowers:** each has distinct bonuses, units and unique buildings.
- **Teams:** every player has a `TeamId` from day one. Launch mode is one player per superpower (each on their own team);
  permanent lobby-chosen co-op teams (e.g. 2 humans vs AI) come later as a lobby option. See §8 for the rules.
- **Diplomacy (minimal):** peace, war and alliance between teams; no tech or resource trading. Alliances do not share goal progress.
- **Resources (initial set):** Oxygen, Water, Food, Energy, Credits, Regolith/Minerals, Propellant, Helium-3.

### Phase 1 completion goals (unlock Mars)

A player completes Phase 1 only when **all four** structural goals are met:

1. **Closed-Loop Self-Sufficiency** – Oxygen, Water, Food and Energy balances all positive for **5 consecutive turns** with **zero Earth cargo launches** received in that window.
2. **Mass Driver** – build an electromagnetic catapult on the lunar surface (cheap launches to L1 thanks to low gravity).
3. **Solar Shield Threshold (L1 quota)** – deploy and keep alive a satellite constellation at L1 that brings the player's **Active Shadow share to 100%** of their quota (stabilizing their share of the Earth thermal anomaly), and can beam clean power to Earth (Credits) or to the Moon (industry).
4. **Cislunar Shipyard** – assemble, in lunar orbit or at L2, the frame of the first Mars colony ship using lunar-mined minerals and propellant made from polar ice.

The **first** player to finish all four unlocks the Mars map with a tech bonus (**"Martian Pioneer"** perk).
Others keep playing Phase 1 to catch up, or negotiate/sabotage access to the leader's L1 power network.
All thresholds live in the central rules tables (`crates/core/src/data/`), never as magic numbers inline; balance via the headless simulator.

## 2. Architecture

```
┌───────────────────────────── Browser ─────────────────────────────┐
│  TypeScript UI + MapRenderer (Canvas 2D surface, Three.js orbit)  │
│        ▲ commands / state views            │ i18n lookup          │
│        │                                   ▼                      │
│  Rust core compiled to WebAssembly   locales/*.json               │
│  (deterministic, integer-only, no text, no graphics)              │
└──────────────┬────────────────────────────────────────────────────┘
               │ WebSocket (host ↔ relay ↔ guests)
┌──────────────▼─────────────┐
│ Cloudflare Worker +        │   Workers Static Assets host the static
│ Durable Objects (relay)    │   client + .wasm
└────────────────────────────┘
```

- **Core (`crates/core`)** – Rust → WASM. Map generation, rules, simultaneous-turn resolution, climate model, AI.
  Pure simulation. **No I/O, no clock, no RNG outside the seeded PRNG, no floating point, no user-facing strings.**
- **Client (`web/`)** – TypeScript. UI, map rendering, i18n, input → commands.
  - **Lunar surface:** hex map drawn with the **HTML Canvas 2D API** (no PixiJS). Terrain is cached in chunks per zoom level; tokens, banners and text are drawn in screen space so they stay crisp. Same approach as Legatum (`app/src/map/render.ts`).
  - **Orbital view (Earth–Moon–L1…L5):** **Three.js**, added in Stage 2 and loaded lazily (dynamic import) so the surface view never pays for it.
  - **`MapRenderer` interface:** the UI talks only to this interface (`mount`, `resize`, `setView`, `draw`, `pick`, `dispose`); no component touches a canvas or a Three.js object directly. This keeps the backend swappable (e.g. one Three.js scene for both views, or PixiJS if profiling demands it).
  - HUD, labels and tooltips are DOM over the canvas, which keeps i18n and accessibility simple.
- **Relay (`server/`)** – Cloudflare Worker + Durable Objects. Lobby list, invite links, room membership,
  turn-command forwarding, reconnection. It holds **no game logic**.
- **Host-authoritative multiplayer:** the host's browser tab runs the authoritative core, the AI and saves.
  **Guests do not run the core.** They send *orders* and a `ready` flag; the host resolves each simultaneous turn
  and sends each seat only **its own filtered `PlayerView` plus the `VisibleEvent`s of that turn** (fog of war is enforced by the host).
  No full-state snapshots and no command logs go to peers. Treat guests as untrusted: the host validates every order.
- **Headless CLI (`crates/sim`)** – runs AI-vs-AI games in parallel across cores for balancing.
- **Tests:** Rust unit/property tests, golden determinism tests, Playwright for UI/e2e.

## 3. Repository layout

Legend: ✅ exists now · ⏳ planned (Stage in brackets).

```
/AGENTS.md                         ✅ this file
/LICENSE, /README.md               ✅ MIT, overview
/Cargo.toml, /Cargo.lock           ✅ Rust workspace (members: crates/core, ai, sim, wasm)
/.github/workflows/ci.yml          ✅ rust job (fmt, clippy, tests, no-float), web job (wasm build, locales, lint, typecheck, tests, build, Playwright e2e), simulator smoke run, deploy job (main only)
/scripts/check-no-float.sh         ✅ fails on f32/f64/decimal literals in crates/core
/scripts/build-wasm.sh             ✅ core → WASM → web/src/wasm
/scripts/check-locales.mjs         ✅ locale key/placeholder/plural parity
/scripts/check-bundle.mjs          ✅ gzip size budgets for the production bundle
/scripts/check-licenses.mjs        ✅ production npm dependency licenses
/deny.toml                         ✅ cargo-deny configuration
/CONTRIBUTING.md, CODE_OF_CONDUCT.md, SECURITY.md, CHANGELOG.md  ✅ project files
/crates/
  core/                            ✅ game rules (no text, no float, no I/O); src/data/ holds the rules tables
  wasm/                            ✅ [1.4, 2.12] wasm-bindgen glue: map preview API and the JSON game API (`game.rs`)
  ai/                              ✅ [2.9] AI that plays from PlayerView only (+ `selfplay` harness)
  sim/                             ✅ [2.10] headless AI-vs-AI simulation CLI
/data/scenarios/                   ✅ [2.16] tutorial scenarios (JSON); AI params are Rust presets for now; rules tables are Rust consts in crates/core/src/data/
/locales/en.json, it.json          ✅ [1.5] en is the source of truth
/web/                              ✅ [1.4] TypeScript client (Vite); wrangler.jsonc + public/_headers = production hosting config [1.6]
/web/src/assets/lunar-terrain.webp  ✅ [4.9] prototype lunar terrain texture atlas
/web/src/assets/building-materials.webp ✅ [4.9] shared surface building material atlas
/web/src/assets/mars-terrain.webp   ✅ [P2.12] Mars terrain texture atlas
/web/src/assets/mars-globe.webp     ✅ [P2.13] Mars globe texture for the orbital view
/web/src/assets/titan-terrain.webp  ✅ [P3.12] Titan terrain texture atlas
/web/src/assets/titan-globe.webp    ✅ [P3.13] Titan globe texture for the orbital view
/web/src/assets/odyssey-icons.webp  ✅ Ceres and Europa building and objective illustrations
/web/src/assets/interstellar-icons.webp ✅ Enceladus and Pluto building, spacecraft and goal illustrations
/server/                           ✅ [Stage 3] Cloudflare Worker + Durable Objects relay (wrangler), pure `RoomCore` + adapters + tests
/rl/                               ✅ [RL] CPU-only RL balance probe (`crates/ad2028-rl-env` excluded from workspace, spatial-head masked PPO, eval & sweeps; optional `.github/workflows/rl.yml`)
/tests/e2e/                        ✅ [2.13] Playwright specs against the production build
/docs/
  stage-2-plan.md                  ✅ concrete Stage 2 steps, acceptance criteria, open questions
  stage-3-plan.md … stage-5-plan.md ✅ same for multiplayer, polish & balance, open source launch & Mars bridge
  mars-plan.md                     ✅ detailed Phase 2 / Mars scenario development plan (`P2.1`–`P2.16`)
  deploy.md                        ✅ how ad2028.com and the relay are deployed, secrets, manual deploy
  strategy-guide.md                ✅ how to play each milestone (from the rules tables and AI self-play; not human-verified)
  adr/                             ✅ architecture decision records (0001 replay-based saves)
  balance/                         ✅ [2.11] tuning notes and sim summaries (`stage-2.md`)
```

## 4. Hard rules (do not break)

### 4.1 Determinism (core)
- Same seed + same ordered commands ⇒ **bit-identical** state on every platform. Saves, replays, golden tests and the headless simulator depend on it.
  (Online sync does *not*: guests never run the core and only receive filtered views. Determinism still matters if the host reloads or moves.)
- **Integer / fixed-point math only.** No `f32`/`f64` anywhere in `crates/core`. Use fixed-point newtypes for ratios (e.g. per-mille).
- Use a **single seeded PRNG** owned by the game state (e.g. PCG/xoshiro implemented in-repo). No `rand::thread_rng`, no system time.
- **No `HashMap`/`HashSet` iteration** where order affects results. Use `BTreeMap`/`Vec` or sort by stable id.
- Resolve simultaneous commands in a **defined canonical order** (e.g. by phase, then player id, then command index), and document conflict rules (two players claiming the same hex/slot, etc.).
- Add a golden test: fixed seed + scripted commands ⇒ expected state hash. Any intentional change to the hash must be called out in the commit message.

### 4.2 Language-agnostic core / i18n
- The Rust core **never emits human-readable text.** It emits **stable keys and codes**:
  e.g. `BUILDING_MASS_DRIVER`, `EVENT_SOLAR_FLARE`, `GOAL_CLOSED_LOOP`, with numeric parameters in structured form.
- All visible text lives in `locales/<lang>.json` and is resolved in the TypeScript client.
- **Every new key is added to both `en.json` and `it.json` in the same change.** `en.json` is the source of truth.
  A CI check fails on missing/extra keys or mismatched placeholders between locales.
- Use ICU-style placeholders and plural rules (`{count}`, plural forms). Never concatenate translated fragments. Never build sentences in code.
- Don't hardcode strings in UI components, canvas labels, tooltips, error messages, or `aria-label`s.
- Format numbers, dates and units through `Intl` using the active locale.
- Key naming: `domain.thing.aspect`, lowercase, dot-separated (e.g. `building.mass_driver.name`, `building.mass_driver.desc`, `event.solar_flare.title`). Rust enum code `BUILDING_MASS_DRIVER` ↔ locale key `building.mass_driver.*` via a documented, mechanical mapping.
- Adding a language = add `locales/<code>.json`, register it in the language list, run the locale check. No code changes elsewhere.

### 4.3 Multiplayer & security
- The relay is dumb and stateless w.r.t. rules. Never move game logic into the Worker.
- Host validates all guest commands (ownership, costs, range, phase). Never trust client-supplied state.
- No secrets in the repo. Cloudflare tokens/IDs come from environment/CI secrets only.
- Support reconnection: each seat has a **seat token**; a returning guest sends `join` with it and receives a fresh `PlayerView`.
  Never blindly replay previously sent orders; keep unsent edits only for the same game and turn.
- **Fog of war is a host responsibility:** a seat only ever receives its own view, events are filtered per viewer, and order-validation errors must not reveal hidden entities.
- Wire messages are JSON tagged by `type` (snake_case); the relay forwards bytes and never parses game messages. Cap guest message size and room size.
- Define and version the wire protocol (`protocol_version` in handshake); reject incompatible peers with a keyed error code (not text).

### 4.4 Centralized content tables
- Units, buildings, goals, superpower perks, costs and thresholds live in **Rust `const` tables / `match` functions** in `crates/core/src/data/`
  (typed id enums such as `UnitKind`, `BuildingKind`, `GoalId`, `Superpower`), compiled into the core. No runtime parsing of rules content.
- JSON in `data/` is only for scenarios and AI tunables (AI params may tune decisions, never rules, costs or vision).
- Tables reference ids only. **Unlike Legatum, the core has no name functions**: names/descriptions come from locales (§4.2).
- Balance changes are edits to these tables, verified with the sim CLI. Keep them in dedicated files so diffs stay reviewable.
- Saves carry a `save_version` (= `RULES_VERSION`). Mismatched versions are refused; no migrations until after v1.0.

## 5. Conventions

- **Languages:** Rust (stable, `edition = "2021"` or newer), TypeScript (`strict: true`). Code, comments, commit messages, docs and identifiers are in **English**.
- **Rust:** `cargo fmt`, `cargo clippy -- -D warnings`. Prefer small modules, explicit types for ids (`PlayerId`, `HexCoord`, `BuildingId`), no `unwrap()` in non-test code (return `Result`/error codes).
- **TypeScript:** ESLint + Prettier, no `any`, wrap the WASM API in a typed module; UI never reaches into raw WASM memory.
- **Commits:** Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `test:`, `refactor:`); one logical change per commit.
- **Git workflow:** work on a branch; changes reach `main` through a pull request (§10). Keep commits small, each with its tests; don't mix refactors with behavior changes.
- **Tests required for:** every rule in the core, every completion goal, command conflict resolution, serialization round-trips, determinism golden hash, locale key parity.
- **Docs:** significant decisions go in `docs/adr/NNNN-title.md`.
- Core lints (workspace `Cargo.toml`): `unsafe_code` forbidden; `float_arithmetic`, `unwrap_used`, `expect_used`, `panic` denied (relaxed only under `cfg(test)`). Release builds keep `overflow-checks = true`.
- Don't add dependencies casually, especially to `crates/core` (it must stay small, `no_std`-friendly if feasible, and WASM-compatible). Justify new deps in the commit message.
- Accessibility: keyboard-navigable UI, sufficient contrast, no color-only signalling (the climate meter and shadow share must also be readable as numbers/patterns).

## 6. Commands

```bash
# Rust (these work today)
scripts/check-no-float.sh                  # no f32/f64 in crates/core
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# WASM build (core → web/src/wasm). Needs the wasm32 target and wasm-bindgen-cli at the pinned version
scripts/build-wasm.sh          # or: cd web && npm run build:wasm

# Client (these work today; run build:wasm first, tests and typecheck import the generated glue)
cd web && npm ci
npm run dev            # local dev server
npm run lint && npm run typecheck && npm test
npm run check:locales  # en/it key + placeholder parity
npm run build          # production bundle in web/dist
npm run deploy         # build + wrangler deploy (needs `wrangler login`); see docs/deploy.md

# E2E (needs `cd web && npm run build` first; PW_CHROMIUM=/path/to/chromium to reuse a browser)
cd tests/e2e && npm ci && npx playwright test --trace off

# Headless balance sim (text, json or csv; deterministic for any --jobs)
cargo run -p ad2028-sim --release -- --games 1000 --players 5 --seed 42 --jobs auto
cargo run -p ad2028-sim --release -- --games 400 --players 5 --mode asi_crisis --rotate --jobs auto   # --rotate: superpowers rotate across seats (per-superpower balance)
cargo run -p ad2028-sim --release -- --check docs/balance/rotated/mars-normal.json --jobs auto   # rotated baselines add superpower<N>_win_permille; the nightly job checks all of docs/balance/rotated/

# Relay (local; copy .dev.vars.example to .dev.vars first)
cd server && npx wrangler dev --port 8787 --local
cd server && npm test                                          # unit tests
cd server && RELAY_URL=http://localhost:8787 npx vitest run    # + integration tests against the running relay
cd web && RELAY_URL=http://localhost:8787 SOAK_ROOMS=50 SOAK_TURNS=100 npx vitest run src/soak --reporter=verbose   # bot soak test

# Production bundle checks
cd web && npm run check:bundle && node ../scripts/check-licenses.mjs
# Balance regression against the committed baselines (the nightly job also checks mars-/titan-baseline.json)
cargo run -p ad2028-sim --release -- --check docs/balance/baseline.json --jobs auto
cargo run -p ad2028-sim --release -- --check docs/balance/baseline-5p.json --jobs auto   # 5 players, hard: all five superpowers
```

Keep this list truthful: when a command is added, renamed or removed, edit this section in the same change.

## 7. Roadmap

Estimated durations are for a small team; treat as ordering, not promises.

| # | Stage | Months | Goal | Key deliverables |
|---|-------|--------|------|------------------|
| 1 | Foundation & core | 1–2 | Rust/WASM engine + i18n skeleton | Lunar hex map generator, base resource model, WASM build pipeline, working `en`/`it` switching, locale CI check, determinism golden test |
| 2 | Single-player gameplay | 3–4 | Full Phase 1 loop vs AI | Base building, Mass Driver, L1 orbital view, global-warming/climate simulation, the 4 completion goals, basic AI |
| 3 | Multiplayer & lobby | 5–6 | Online simultaneous turns | Worker + Durable Objects relay, rooms with invite links, simultaneous-turn conflict resolution, local/cloud saves, reconnection |
| 4 | Polish & balance | 7–8 | UX and tuned simulations | AI-vs-AI headless balancing, bilingual interactive tutorial, final art and audio |
| 5 | Open source launch & Mars bridge | 9+ | Public v1.0 | Public repo and deploy, extension points for the Mars phase |

### Stage 1 steps (1–6 done; first CI deploy succeeded)

1. ✅ Cargo workspace with `crates/core` (deterministic types: fixed-point, PRNG, `HexCoord`, ids) and CI running fmt/clippy/test.
2. ✅ Lunar map generator (seeded; South Pole region; ice craters, eternal-light peaks, He-3) + tests for determinism and invariants.
   Notes: each phase uses its own forked PRNG stream; start sites must be *fair* (ice, He-3, minerals and eternal light nearby);
   if an attempt cannot satisfy that it retries with an independent sub-stream (`LunarMap::attempt`), and `generate` returns
   `MapGenError::NoValidStarts` if all 16 fail (seen on tiny maps with many players, e.g. radius 10 with 8 players).
   Constants in `data/mapgen.rs` are placeholders to be tuned with the sim CLI.
3. ✅ Game state, resource model and turn skeleton with canonical command ordering + golden hash test.
   Only one order exists so far (`BuildOutpost`); more orders plug into the same pipeline (`turn.rs` module docs describe it).
   **Conflict rule (placeholder):** if different players target the same hex in the same turn, *all* of those orders bounce
   (nobody builds, nobody pays). Affordability is judged in canonical order `(phase, player id, command index)` against the
   turn-start stock. Bad orders become `Event::OrderRejected`; only unknown/duplicate submitters are a `TurnError`.
   Not done yet: serialization (saves, `save_version` round-trip tests), `PlayerView`/`VisibleEvent` filtering, climate meter, goals.
4. ✅ `crates/wasm` glue and a minimal Vite client rendering the hex map (Canvas 2D behind `MapRenderer`).
   Notes: built with `cargo build --target wasm32-unknown-unknown` + `wasm-bindgen` CLI (not wasm-pack) so the CLI version is pinned
   and checked; the map crosses the boundary as flat typed arrays; the client redraws every frame with culling (chunk caching is a later optimisation).
5. ✅ i18n: `locales/en.json` + `it.json`, typed loader, language switcher (stored in `localStorage`, falls back to `navigator.languages`),
   `check:locales` wired into CI. Minimal on purpose (no plurals yet).
6. ✅ Deploy: Cloudflare **Workers Static Assets** (not Pages) serving `web/dist` on `ad2028.com` and `www.ad2028.com`, via the CI `deploy` job.
   First run succeeded on 2026-11-29 (needs the two GitHub secrets, see `docs/deploy.md`); a browser check of the live site is still the owner's to confirm.
   Relay comes in Stage 3.

### Stage 2 steps (detail, acceptance criteria and open questions: [`docs/stage-2-plan.md`](docs/stage-2-plan.md))

Status: ✅ steps 2.1–2.16 are implemented. 2.11 is only partly met (see `docs/balance/stage-2.md`) and 2.17 is verified at engine level plus Playwright UI flows, not by a full manual game.

| Step | Deliverable | Needs |
|------|-------------|-------|
| 2.1 | Serialization + save format (`save_version`, ADR on serde vs hand-written) | — |
| 2.2 | Buildings and multi-turn construction (replaces single `BuildOutpost`) | 2.1 |
| 2.3 | Economy and life support (balances, shortage events, Earth cargo record) | 2.2 |
| 2.4 | Orbital layer, launches, Mass Driver, slot contention | 2.2, 2.3 |
| 2.5 | Climate model and Earth economy (shared anomaly, L1 shade, disasters) | 2.4 |
| 2.6 | Goals engine + phase state (the 4 completion goals, `MartianPioneer` flag) | 2.3–2.5 |
| 2.7 | Superpowers (asymmetric perks as table lookups) | 2.2–2.5 |
| 2.8 | `PlayerView` / `VisibleEvent` (fog of war) | 2.1 |
| 2.9 | AI crate (plays from `PlayerView` only) | 2.6, 2.8 |
| 2.10 | Sim CLI v0 (AI-vs-AI, parallel, deterministic per seed) | 2.9 |
| 2.11 | First balance pass (`docs/balance/stage-2.md`) | 2.10 |
| 2.12 | WASM API for the full loop (AI in a Web Worker) | 1.4, 2.8 |
| 2.13 | Single-player UI loop (HUD, build menu, goals, climate meter, i18n) | 1.5, 2.12 |
| 2.14 | Orbital view (Three.js, lazy-loaded) | 2.13 |
| 2.15 | New-game screen, IndexedDB saves, language switch | 2.1, 2.13 |
| 2.16 | Tutorial hooks (scenario loader, highlight API) | 2.13 |
| 2.17 | Acceptance: a human completes all 4 goals vs AI in the browser | all |

### Stage 3 steps (detail: [`docs/stage-3-plan.md`](docs/stage-3-plan.md))

Status: ✅ 3.1–3.16 implemented and verified against a real workerd relay and two-browser Playwright tests; 3.17 acceptance holds locally only. Gaps: the relay is deployed (2026-11-29) but no full game has been played through it; Cloudflare cost/CPU unmeasured.

| Step | Deliverable | Needs |
|------|-------------|-------|
| 3.1 | Wire protocol spec (relay envelope + game messages, versions, keyed errors) | Stage 2 |
| 3.2 | Relay skeleton in `server/` (Worker + one Durable Object per room, hibernation) | 3.1 |
| 3.3 | Rooms, seats, host/seat tokens, invite links | 3.2 |
| 3.4 | Relay hardening (size caps, rate limits, origin check, CSP `connect-src`) | 3.3 |
| 3.5 | Relay deploy (separate Worker, staging env, CI job) | 3.4 |
| 3.6 | `GameSession` abstraction in the client (local / host / guest) | 2.13 |
| 3.7 | Host loop (collect orders, resolve, per-seat views, validation) | 3.3, 3.6 |
| 3.8 | Guest client (views only, unsent edits per game+turn) | 3.7 |
| 3.9 | Reconnection (seat token ⇒ fresh view; host resumes from autosave) | 3.8 |
| 3.10 | Turn timers, dropped seats, AI takeover | 3.9 |
| 3.11 | Final simultaneous-conflict rules (ADR) | 2.4 |
| 3.12 | Minimal diplomacy (peace/war/alliance between teams) | 3.11 |
| 3.13 | Co-op teams as a lobby option | 3.12 |
| 3.14 | Lobby UI | 3.3, 3.6 |
| 3.15 | Multiplayer saves (local autosave, hand-off, encrypted cloud blob) | 3.7 |
| 3.16 | Multi-browser e2e and soak tests with bot guests | 3.5–3.15 |
| 3.17 | Acceptance: an online game from an invite link finishes on ad2028.com | all |

### Stage 4 steps (detail: [`docs/stage-4-plan.md`](docs/stage-4-plan.md))

Status: mostly done except what needs people. ✅ 4.1 (sim matrices `--players 2,4,8 --difficulty easy,hard`), 4.4, 4.5 (undo/redo, shortcuts and help, turn summary, settings), 4.6 (game screen and dialogs), 4.7 (four scenarios), 4.8 (`docs/art/style.md`, art is original and MIT, no third-party assets), 4.9 as an original vector set (superpower emblems, resource icons, building silhouettes; not illustrated art), 4.10 (synthesised sound effects and generative ambient music, settings), 4.11 budgets, 4.12, 4.13 (randomised core tests); partial 4.2 (AI accepts treaties only), 4.13 (no cargo-fuzz).
⏳ 4.3 (balance needs human playtests), commissioned/illustrated art if wanted, 4.14 (external playtests), 4.15.

| Step | Deliverable | Needs |
|------|-------------|-------|
| 4.1 | Sim CLI v1 (scenario matrices, statistics, JSON reports) | 2.10 |
| 4.2 | AI v2 (difficulties, personalities, diplomacy, time budget) | 3.12, 4.1 |
| 4.3 | Balance passes (`docs/balance/stage-4.md`) | 4.1, 4.2 |
| 4.4 | Nightly balance regression against a committed baseline | 4.3 |
| 4.5 | UX pass (turn summary, notifications, previews, undo, settings) | Stage 3 |
| 4.6 | Accessibility audit (WCAG 2.2 AA, axe, keyboard-only play) | 4.5 |
| 4.7 | Bilingual interactive tutorial content | 2.16, 4.5 |
| 4.8 | Art direction, asset pipeline and license policy | — |
| 4.9 | Final art (terrain, buildings, emblems, icons, orbital assets) | 4.8 |
| 4.10 | Audio (music, SFX, settings) | 4.8 |
| 4.11 | Performance budgets enforced in CI | 4.9 |
| 4.12 | i18n completeness (ICU plurals, pseudo-locale, translator guide) | — |
| 4.13 | Hardening (fuzzing, property tests, relay load, dependency audits) | Stage 3 |
| 4.14 | External playtests | 4.1–4.13 |
| 4.15 | Acceptance | all |

### Stage 5 steps (detail: [`docs/stage-5-plan.md`](docs/stage-5-plan.md))

Status: documents, CI and a Phase 2 stub. ✅ 5.1, 5.3 (tooling), 5.4 (ADR 0003), 5.9/5.10 as a preview layer (`LayerId`, a Mars surface and colony in state/view/UI, `PlayerPhase::Phase2`, `Order::LaunchColonyShip`, `Order::BuildMars`, `MarsArrived`, a foothold goal), partial 5.5/5.6/5.7/5.11 (changelog, release workflow, runbook, privacy and credits pages, `docs/extending.md`, `docs/phase-2-design.md`).
⏳ 5.2 (owner decision), 5.8 launch (owner), Mars-specific content, 5.12.

| Step | Deliverable | Needs |
|------|-------------|-------|
| 5.1 | Contributor docs (CONTRIBUTING, CoC, SECURITY, templates, architecture) | — |
| 5.2 | Workflow for outside contributions (owner decision; changes §10) | 5.1 |
| 5.3 | License and dependency audit, credits page | 4.8 |
| 5.4 | Versioning and compatibility policy (game, rules/save, protocol) | — |
| 5.5 | Release engineering (changelog, tags, staging vs production, rollback) | 5.4 |
| 5.6 | Operations (analytics, relay monitoring, cost limits, runbook) | 3.5 |
| 5.7 | Landing, privacy and credits pages (en + it) | 5.3 |
| 5.8 | Public launch | 5.1–5.7 |
| 5.9 | Layer and phase extension points, `docs/extending.md` | Stage 2 |
| 5.10 | Mars stub behind a flag, proving the seams | 5.9 |
| 5.11 | Phase 2 design document | 5.10 |
| 5.12 | v1.0 acceptance | all |

### Tutorial track (detail: [`docs/tutorial-plan.md`](docs/tutorial-plan.md))

Status: T.1–T.6 and T.14 done (lesson card with reason and hint, "Got it" explanation steps, seven ordered lessons, completion marks, tests that finish every lesson against the engine, rejection-aware launch and cargo steps, UI labels filled from the active language with a guard test and a style guide). T.10, T.11, T.12 partial (tips for ten refusals, a first-run offer and a help link, live region and kept focus).
Open: T.7–T.9 (starting kits for lessons that need a mid-game state, and the lessons that depend on them: mass driver, shield, shipyard, Mars, diplomacy, online), T.13 (clarity playtests with real people), and the rest of T.10–T.12.

| Step | Deliverable | Needs |
|------|-------------|-------|
| T.1 | Lesson card: instruction, reason, hint, progress, "Got it" | — |
| T.2 | Orientation lesson "Reading the screen" | T.1 |
| T.3 | Curriculum: ordered lessons, summaries, completion marks, next lesson | T.1 |
| T.4 | Lessons "The four goals" and "Climate and the shield" | T.1 |
| T.5 | Integrity tests (finishable, numbers from rules, highlighted ids exist, both languages) | T.1 |
| T.6 | Rejection-aware steps for launches and Earth cargo | T.5 |
| T.7 | Scenario starting kits (an ADR, `RULES_VERSION` bump, golden hash) | — |
| T.8 | Lessons: mass driver, shield share, shipyard, Mars | T.7 |
| T.9 | Lessons: rivals and diplomacy, online play | T.7 |
| T.10 | Reactive tips for rejections and shortages (rejections done, shortages open) | T.1 |
| T.11 | Contextual help per panel and a first-run offer (offer and help link done, per-panel "?" open) | T.3 |
| T.12 | Touch, phone and screen-reader pass (live region, focus, 44 px done; phone width and screen-reader run open) | T.1 |
| T.13 | Clarity playtests with real people, en and it | T.8, T.12 |
| T.14 | Text style guide and an automated check of quoted UI labels (done) | T.5 |

### Mars scenario track (detail: [`docs/mars-plan.md`](docs/mars-plan.md))

Status: `P2.1`–`P2.15` implemented and verified against Rust, WASM, Web unit/lesson tests, and `ad2028-sim` matrices ([`docs/balance/mars.md`](docs/balance/mars.md)); `P2.16` manual playthrough + Mars Playwright E2E specs remain open.

| Step | Deliverable | Needs |
|---|---|---|
| P2.1 | ADRs 0004–0006, unlock catch-up launches, Mars demolish | — |
| P2.2 | Dedicated Mars surface generator & Martian deposits | P2.1 |
| P2.3 | Mars fog of war (`mars_explored`, filtered `MarsView` & events) | P2.2 |
| P2.4 | Mars climate (deterministic dust storms & atmosphere meter) | P2.2 |
| P2.5 | Per-layer building availability, Mars buildings, He-3 sink, local life support | P2.1, P2.4 |
| P2.6 | Phase 2 goals (3), Pioneer & superpower perks, campaign victory mode | P2.4, P2.5 |
| P2.7 | Interplanetary supply orders, Mars orbit node, Phase 1↔2 interaction | P2.5, P2.6 |
| P2.8 | Scenario starting kits (`T.7`) & standalone Mars Scenario | P2.1, P2.6 |
| P2.9 | Phase 2 AI (`PlayerView`-only, exploration, storms, 3 goals) | P2.3, P2.7, P2.8 |
| P2.10 | Sim CLI Phase 2 mode, metrics & Mars balance pass | P2.9 |
| P2.11 | `RULES_VERSION` & `protocol_version` bump, saves, WASM `rules()`, TS protocol | P2.7, P2.8 |
| P2.12 | Mars palette, terrain atlas, 3D building models, dust overlay | P2.11 |
| P2.13 | Mars HUD, dust/atmosphere & goals panels, Three.js Mars/transit view | P2.11, P2.12 |
| P2.14 | Complete `en`/`it` locales, Mars Web Audio cues, WCAG 2.2 AA pass | P2.13 |
| P2.15 | Mars tutorial lesson (`T.8`) & Playwright E2E specs (single + online) | P2.8, P2.14 |
| P2.16 | Phase 2 acceptance, manual playthrough & docs update | all |

## 8. Decisions log

Record decisions here (or link an ADR). Add the date.

| Date | Decision |
|------|----------|
| 2026-11-28 | Name: **A.D. 2027**. License: MIT. |
| 2026-11-29 | Renamed to **A.D. 2028**; GitHub repo `ad2028`, crate `ad2028-core`. The in-fiction start year moved from 2027 to 2028 to match. |
| 2026-11-28 | Stack: Rust→WASM core, TypeScript client with 2D renderer, Cloudflare (Workers Static Assets for the site, since 2026-11-29 instead of Pages) + Workers/Durable Objects relay. |
| 2026-11-28 | Multiplayer model: host-authoritative, simultaneous turn resolution, relay with no game logic. |
| 2026-11-28 | Languages at launch: `en` (source of truth), `it`. Core emits keys only. |
| 2026-11-28 | Renderer: Canvas 2D for the lunar hex map (as in Legatum), Three.js for the 3D orbital view, both behind a `MapRenderer` interface. PixiJS rejected for now: it is 2D-only (Three.js would still be needed for orbit) and adds a dependency without a proven need. |
| 2026-11-29 | Hosting: the domain **ad2028.com** is registered on Cloudflare. The site is served by Workers Static Assets (the owner enabled Workers; Pages is not used), deployed from GitHub Actions on push to `main`. Cloudflare tokens/IDs only as GitHub secrets. |
| 2026-11-29 | WASM toolchain: plain `cargo` + pinned `wasm-bindgen-cli` (0.2.100) instead of wasm-pack; the generated glue in `web/src/wasm` is never committed. `crates/wasm` is exempt from the workspace `unsafe_code = "forbid"` lint (macro expansion); all rules stay in `crates/core`. |
| 2026-11-29 | Client stack: vanilla TypeScript + Vite, no UI framework for now. i18n is a small in-repo module (flat keys, `{name}` placeholders) rather than a library; revisit when plural/select formatting is needed. |
| 2026-11-29 | Git workflow, first version: agents push directly to `main`, without branches or pull requests. **Superseded the same day** (next row). |
| 2026-11-29 | The directive to push directly to `main` was **removed**. Agents work on a branch and changes reach `main` through a pull request. A merge to `main` still runs CI and, if it passes, deploys to https://ad2028.com, so run the full baseline (§0) before opening the PR. |
| 2026-11-29 | Map presentation: the lunar surface keeps its hex grid (it is in the rules) but is shown by default in an **oblique view** (hexes raised by elevation, lit by the low polar Sun, structures upright), rotatable in 60° steps (Q/E, buttons), with the flat top-down board as a setting. Client only: no change to the core, `RULES_VERSION` or saves. Plan and status: `docs/map-view-plan.md`. Full 3D is a later goal. |
| _open_ | Revisit renderer if (a) smooth surface→orbit zoom becomes a design goal (move everything to Three.js; the owner named full 3D as a later goal), or (b) profiling shows Canvas 2D is a bottleneck on large maps (frame time of the oblique view is not measured yet, `docs/performance.md`). |
| 2026-11-29 | Content data: Rust `const` tables in `crates/core` (as Legatum does), not RON/JSON/TOML files. JSON only for scenarios and AI params. Revisit only if community modding becomes a goal. |
| 2026-11-29 | Sync model: host-authoritative with **per-seat filtered `PlayerView` + `VisibleEvent`s** per turn (as Legatum). Guests never run the core; no snapshot or command-log replication. Reconnect via seat token + fresh view. Host saves `GameState` JSON in IndexedDB with `save_version`. |
| 2026-11-29 | Teams: `TeamId` exists in the core from the start. Launch = one player per superpower. Permanent lobby-chosen co-op teams (no mid-game changes, shared victory, gold gifts, map pings, no tech/resource trade) added later as a lobby option. Diplomacy limited to peace/war/alliance between teams; alliances share nothing. |
| 2026-11-29 | Stage 2 planned in `docs/stage-2-plan.md`. AI lives in its own `crates/ai` (plays from `PlayerView` only); a first sim CLI is pulled forward from Stage 4 into Stage 2 (step 2.10) so goal reachability and balance can be checked early. |
| 2026-11-29 | Stages 3–5 planned in `docs/stage-3-plan.md`, `docs/stage-4-plan.md`, `docs/stage-5-plan.md` (steps, acceptance criteria, open questions). Proposals there are not decisions until the owner confirms them. |
| 2026-11-29 | Saves are **replays** (setup + per-turn submissions + state hash), not a `GameState` JSON dump: no serde in the core, bit-identical by construction (ADR 0001). Supersedes the "GameState JSON" wording above. |
| 2026-11-29 | Client/engine boundary: JSON messages tagged by `type` with `protocol_version`; the engine runs in a Web Worker behind a `GameSession`; the UI only sees `PlayerView`. Order prices and valid sites come from the core (perks exposed in the view), never re-implemented in TypeScript. |
| 2026-11-29 | Stage 2 answers actually implemented: 1 turn = 1 month is *not* modelled in text (turns are abstract); shade quota = ceil(warming / players); goal 3 must hold 3 turns; goal 1 needs 5 clean turns; rivals' goal progress is public; vision = radius 4 around own structures (build range 3); climate severity drawn from the game PRNG. Numbers are placeholders (`docs/balance/stage-2.md`). |
| 2026-11-29 | Conflict rules (ADR 0002): closest contender wins a hex (PRNG on ties), slots shared round-robin by fewest satellites. Diplomacy is peace/war/alliance between teams; war enables sabotage of enemy satellites; alliances and teams share vision; teams share the Mars unlock (granted when all members finish) and can gift Credits; nothing is traded. |
| 2026-11-29 | Relay: a separate Worker (`relay.ad2028.com`) with one Durable Object per room, WebSocket Hibernation, tokens stored as SHA-256 hashes, cloud saves encrypted by the host. No accounts, no public room list, no text chat, no end-to-end payload encryption, no host migration (a returning host resumes from its autosave or the cloud save). |
| 2026-11-29 | Versioning and compatibility: ADR 0003. Open question 'contribution workflow after going public' (PRs from forks, maintainer pushes to `main`) is *proposed* in `CONTRIBUTING.md` and not yet an owner decision. |
| 2026-11-29 | Tutorial: a first-class track with its own goals (`docs/tutorial-plan.md`). Lessons teach what, why and how; numbers come from the engine's rules, never typed into texts; a step is done when the game state says so; every lesson must be finishable by `lessons.test.ts`. Lessons that need a mid-game state wait for scenario starting kits (T.7, an ADR). |
| 2026-11-29 | Mars Phase 2 decisions (ADRs 0004–0006, `docs/mars-plan.md` §5): hybrid economy (shared strategic `Stock` + isolated Mars life support with `SendMarsSupply`), `Reactor` as the lunar `Helium3` sink on Mars, `OrbitalNode::MarsOrbit` with `OrbitalMirror`/`MarsComms`, catch-up Mars launches unlocked alongside concrete Pioneer discounts/head start, 3 Mars goals deciding campaign victory (`VictoryMode::{FullCampaign, Phase1Only, MarsScenario}`), and `ScenarioKit` enabling standalone Mars matches and Mars tutorials. |
| 2026-12-01 | RL balance probe *confirmed* (`docs/rl-plan.md`): goal is balance testing, CPU only, Phase 1 with 2 players; Python under `rl/` with its own dependencies and CleanRL-style spatial-head masked PPO, Rust `VecEnv` crate (`rl/crates/ad2028-rl-env`) excluded from the workspace, optional non-required CI job (`.github/workflows/rl.yml`); `crates/core` is not touched. |
| 2026-12-02 | Titan Phase 3 decisions (ADRs 0007–0009, `docs/titan-plan.md` §6): 9th resource `Hydrocarbons` (`ResourceKind::COUNT = 9`, hidden in Phase 1/2 UI, guarded in `rl/.../obs.rs`), `Terrain::HydrocarbonSea`, `Light::DenseHaze` (solar disabled), Cassini–Huygens deposits (`HydrocarbonLake`, `TholinDunes`, `CryoVent`), isolated Titan life support with `SendTitanSupply` (Mars `MarsLaunchpad` preferred, lunar fallback), Mars-then-Titan deterministic He-3 allocation for `Reactor`s, methane weather (`Haze`/`MethaneRain`/`CryoSquall`), subsurface ocean science meter, ringed Saturn + `TitanOrbit` (`RadarOrbiter`/`SaturnDepot`), and `VictoryMode::{GrandCampaign, TitanScenario}` leaving `FullCampaign`/`MarsScenario` baselines untouched. |
| 2026-12-03 | Superpower balance (`docs/balance/superpowers.md`, `RULES_VERSION` 12): the hard AI plays the economy rush found by the RL probe (`AiParams::phase1_rush`; easy/normal unchanged), Private Consortium's starting bonus is +250 Credits / +20 Minerals (was +400 / +40), and a 5-player hard baseline (`docs/balance/baseline-5p.json`) runs nightly because 4-player runs never seat Private Consortium. Committed directly to `main` at the owner's request. |
| _open_ | Stage 2 design questions (serialization, turn length, shade quota, goal-3 hold time, vision, climate randomness): see `docs/stage-2-plan.md` table. |
| _open_ | Mars unlock under co-op: proposed rule is that a team unlocks Mars when **all** its members complete the 4 goals; the "first to complete" perk goes to that team. |
| _open_ | Whether teammates share vision and unit control (Legatum's rules reference was not verified on this). |

## 9. Keeping Phase 2 (Mars) possible

- Model the world as a set of **maps/layers with ids** (`Moon`, `Orbit`, later `Mars`), not as one hardcoded map.
- A player's **phase state** (`Phase1`, `Phase1Complete`, `Phase2`) is part of the core state; goals are generic `Goal` objects evaluated by the rules engine.
- Phase 1 completion grants **unlock flags/perks**, consumed later by the Mars content; don't special-case Mars inside Phase 1 code.
- Keep resources, units and buildings extensible via data so Mars adds content without touching the engine.

## 10. Agent working agreements

- **Do not push to `main`.** Work on a branch; changes reach `main` through a pull request. Never force-push.
  Because a merge to `main` deploys the site, run the baseline checks from §0 first and open the pull request only when they pass.
- Plan briefly, then implement; run the relevant checks from §6 before finishing and report honestly what passed or failed.
- Prefer minimal diffs that match existing patterns. Don't refactor unrelated code.
- If a requirement conflicts with §4 (determinism, i18n, security), stop and flag it instead of working around it.
- Never commit secrets, generated `.wasm`/`node_modules`/`target` artifacts, or large binaries without discussing it.
- Update this file when you add structure, commands or decisions.
