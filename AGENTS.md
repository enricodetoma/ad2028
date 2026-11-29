# AGENTS.md

Guidance for AI coding agents (and human contributors) working on **A.D. 2028**.
Read this file before making changes. Keep it up to date when decisions change.

> Status: **pre-alpha, Stage 1 done (first deploy to ad2028.com succeeded in CI).** Exists today: Cargo workspace with `crates/core`
> (fixed-point `Permille`, in-repo PCG32, FNV-1a state hash, axial `HexCoord`, ids), the seeded lunar map generator
> (`map.rs`, `mapgen.rs`, tunables in `data/mapgen.rs`), the game state, resource model and turn skeleton
> (`state.rs`, `resources.rs`, `orders.rs`, `turn.rs`, rules in `data/rules.rs`), `crates/wasm` (thin wasm-bindgen API),
> the Vite/TypeScript client in `web/` (Canvas 2D map viewer behind `MapRenderer`, minimal i18n `en`/`it`),
> `locales/`, the Cloudflare Workers Static Assets config for **ad2028.com**, CI, `scripts/`.
> Everything marked ⏳ in "Repository layout" (§3) and under "Commands" (§6) is still the target, not the current state.
> When you create a piece of the structure, update the relevant section here.

## 0. Session handoff (read this first in a new session)

**Where we are (2026-11-29):** Stage 1 steps 1–6 are done in the repo (see §7). The Rust core is a deterministic library with a seeded lunar
map generator and a simultaneous-turn skeleton; `web/` is a map-viewer page (generate a map from seed/players/radius, pan/zoom/hover,
`en`/`it`) that calls the core through WASM. The domain **ad2028.com** is bought on Cloudflare and the site is deployed by the CI `deploy` job on every push to `main`
([`docs/deploy.md`](docs/deploy.md)); the first run (2026-11-29, after PR #3) succeeded and created the custom domains `ad2028.com` and
`www.ad2028.com`. The GitHub secrets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` are set (without them the job is skipped). There is **no AI, no relay server,
and the game itself (buildings, economy, orbit) does not exist in the UI yet**.
Stages 2–5 are planned step by step in [`docs/stage-2-plan.md`](docs/stage-2-plan.md), [`docs/stage-3-plan.md`](docs/stage-3-plan.md),
[`docs/stage-4-plan.md`](docs/stage-4-plan.md) and [`docs/stage-5-plan.md`](docs/stage-5-plan.md).

**Language of work:** the project owner writes in Italian, so chat replies are in Italian. Everything in the repo
(code, comments, docs, commits) is in **English**.

**Verify the baseline before changing anything** (all must pass; 44 core + 3 wasm Rust tests and 11 web tests at the time of writing):

```bash
scripts/check-no-float.sh && cargo fmt --all --check \
  && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
# client (needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.100 --locked)
cd web && npm ci && npm run build:wasm && npm run check:locales && npm run lint && npm run typecheck && npm test && npm run build
```

**Code map (`crates/core/src/`):**

| File | What it holds |
|------|---------------|
| `fixed.rs` | `Permille` fixed-point ratio, `mul_div` (128-bit intermediate, truncates toward zero) |
| `rng.rs` | `Pcg32` (in-repo, matches the official reference vector), `below`, `range_i32`, `chance`, `shuffle`, `fork`, `pick_index` |
| `hash.rs` | `Fnv1a64` for golden state hashes (little-endian) |
| `hex.rs` | `HexCoord` (axial, row-major `Ord`), `HexDir`, `ring`, `spiral`, `hex_count` |
| `ids.rs` | `PlayerId`, `TeamId` (`solo_team`) |
| `map.rs` / `mapgen.rs` | `LunarMap` (tiles row-major, `index_of`, `state_hash`) and the generator (`generate`, `MapParams`, `MapGenError`) |
| `resources.rs` | `ResourceKind` (8 kinds), `Stock` (integer, checked/saturating ops) |
| `orders.rs` / `turn.rs` | `Order::BuildOutpost`, `Submission`, `RejectReason`; `resolve_turn` (pipeline documented in the module docs), `Event`, `TurnReport`, `TurnError` |
| `state.rs` | `GameSetup`, `GameState` (map, players, structures in a `BTreeMap`, PRNG, `state_hash`) |
| `data/mapgen.rs`, `data/rules.rs` | All tunables as consts (placeholder balance) and `RULES_VERSION` |

**Other code (outside `crates/core`):**

| Path | What it holds |
|------|---------------|
| `crates/wasm/src/lib.rs` | `MapView` (generate a map, read it back as flat typed arrays), `code_table()`; errors are stable `map_gen.*` codes. Opts out of workspace lints (wasm-bindgen macros need `unsafe`); the pinned `wasm-bindgen = "=0.2.100"` must match the CLI version |
| `scripts/build-wasm.sh` | `cargo build` for `wasm32-unknown-unknown` + `wasm-bindgen --target web` into `web/src/wasm` (gitignored) |
| `scripts/check-locales.mjs` | Key and `{placeholder}` parity of every `locales/*.json` against `en.json` |
| `web/src/core.ts` | The only module that touches the WASM glue: typed `generateMap`, code enums asserted against the core at load |
| `web/src/renderer.ts`, `canvas-renderer.ts`, `map-view.ts` | `MapRenderer` interface, its Canvas 2D implementation, and the pan/zoom/hover controller |
| `web/src/i18n.ts`, `locales/{en,it}.json` | Flat `domain.thing.aspect` keys, `{name}` placeholders, `Intl` numbers; `MessageKey` type derives from `en.json` |
| `web/src/main.ts`, `index.html`, `style.css` | The page (controls, hex details, legend, language switch, URL hash `#seed=&players=&radius=`) |
| `web/wrangler.jsonc`, `web/public/_headers` | Workers Static Assets config (custom domains `ad2028.com`, `www.ad2028.com`), CSP and cache headers |

**Things a new session must know (caveats, not bugs we hid):**
- **Golden hashes were recorded from our own output** (`GOLDEN_SPIRAL_5` in `hex.rs`, `GOLDEN_MAP_2028_4P` in `mapgen.rs`,
  `GOLDEN_SCRIPTED_GAME` in `turn.rs`). They catch accidental change; they do not prove the rules are right. Update them deliberately and say so in the commit message.
- **All balance numbers are placeholders** (`data/*.rs`); real tuning needs the sim CLI (Stage 2 step 2.10–2.11).
- **Conflict rule is a placeholder:** several players on one hex in one turn ⇒ everyone bounces, nobody pays.
- **`generate` can return `MapGenError::NoValidStarts`** on tiny maps with many players (e.g. radius 10 with 8 players fails on some seeds). Callers must handle it.
- `rust-version = "1.80"` in `Cargo.toml` was **not verified**; development used Rust 1.97. The CI workflow (`.github/workflows/ci.yml`) uses stable.
- **The client is a preview, not the game:** it only shows generated maps. The WASM API exposes map generation only; `GameState`/`resolve_turn` are not exposed yet (Stage 2 step 2.12).
- **i18n is minimal:** no ICU plural/select yet (add it with the first string that needs a plural), no per-locale number/unit helpers beyond `Intl.NumberFormat`.
  Canvas text is limited to player numbers (bare digits). New UI text must go through `MessageKey`.
- **Deploy status:** the CI `deploy` job ran successfully once (6 assets uploaded, both custom domains reported by wrangler). What is *not* verified
  from a cloud session: loading https://ad2028.com in a browser (the session proxy returns 502 for that host) and the CSP/security headers as served by
  Cloudflare in production (checked only with `wrangler dev` and in Chromium under the same CSP). Check those by hand after changing `_headers` or the build.
  The exact API-token permissions the owner used are not recorded; `docs/deploy.md` lists the recommended ones.
- Web dependencies are pinned to majors that pass `npm audit` (vitest 5, vite 7, TypeScript 5.9, ESLint 9); newer majors exist (Vite 8, TypeScript 7, ESLint 10) and were deliberately not adopted.
- Not implemented yet: serialization/saves, `PlayerView`/`VisibleEvent`, climate, goals, AI, relay.
- **GitHub from a cloud session:** only `gh api` REST works (no `gh pr`, no GraphQL; repo-settings writes are refused). The repo was renamed
  `ad2027` → `ad2028` on 2026-11-29 (old URL redirects); pushing requires the repo to be attached to the session (`add_repo`).
  **Workflow (owner's rule, 2026-11-29): commit and push directly to `main`; no feature branches, no pull requests** (see §10).
  If a cloud session's own instructions name a different branch, follow the session and tell the owner, who can lift that restriction.

**Recommended next actions (pick with the owner):**
1. **Owner:** confirm in a browser that https://ad2028.com shows the map, that language switching works, and that the CSP headers are present (see the deploy caveat above).
2. Stage 2 core steps 2.1–2.7 (`docs/stage-2-plan.md`) — they need no UI. Step 2.12 then exposes the real game loop through `crates/wasm`.
3. Resolve the open questions in `docs/stage-2-plan.md` §"Open design questions" and the `_open_` rows in §8.
   Stages 3–5 have their own open-question tables (`docs/stage-{3,4,5}-plan.md`); they can wait until their stage starts.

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
| 1 | Moon base + Lagrange shield | **In scope now** |
| 2 | Mars colonization | Out of scope; keep architecture open for it (see §9) |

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
/Cargo.toml, /Cargo.lock           ✅ Rust workspace (members: crates/core, crates/wasm)
/.github/workflows/ci.yml          ✅ rust job (fmt, clippy, tests, no-float), web job (wasm build, locales, lint, typecheck, tests, build), deploy job (main only)
/scripts/check-no-float.sh         ✅ fails on f32/f64/decimal literals in crates/core
/scripts/build-wasm.sh             ✅ core → WASM → web/src/wasm
/scripts/check-locales.mjs         ✅ locale key/placeholder parity
/crates/
  core/                            ✅ game rules (no text, no float, no I/O); src/data/ holds the rules tables
  wasm/                            ✅ [1.4] wasm-bindgen glue, thin API for the client (map generation only so far)
  ai/                              ⏳ [2.9] AI that plays from PlayerView only
  sim/                             ⏳ [2.10] headless balance/simulation CLI
/data/                             ⏳ scenarios and AI tunables (JSON); rules tables are Rust consts in crates/core/src/data/
/locales/en.json, it.json          ✅ [1.5] en is the source of truth
/web/                              ✅ [1.4] TypeScript client (Vite); wrangler.jsonc + public/_headers = production hosting config [1.6]
/server/                           ⏳ [Stage 3] Cloudflare Worker + Durable Objects relay (wrangler)
/tests/e2e/                        ⏳ [2.13] Playwright
/docs/
  stage-2-plan.md                  ✅ concrete Stage 2 steps, acceptance criteria, open questions
  stage-3-plan.md … stage-5-plan.md ✅ same for multiplayer, polish & balance, open source launch & Mars bridge
  deploy.md                        ✅ how ad2028.com is deployed (Cloudflare Workers Static Assets), secrets, manual deploy
  adr/                             ⏳ architecture decision records (first: serialization, step 2.1)
  balance/                         ⏳ [2.11] tuning notes and sim summaries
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
- **Git workflow:** commit and push **directly to `main`**; no feature branches and no pull requests (§10). Keep commits small, each with its tests; don't mix refactors with behavior changes.
- **Tests required for:** every rule in the core, every completion goal, command conflict resolution, serialization round-trips, determinism golden hash, locale key parity.
- **Docs:** significant decisions go in `docs/adr/NNNN-title.md`.
- Core lints (workspace `Cargo.toml`): `unsafe_code` forbidden; `float_arithmetic`, `unwrap_used`, `expect_used`, `panic` denied (relaxed only under `cfg(test)`). Release builds keep `overflow-checks = true`.
- Don't add dependencies casually, especially to `crates/core` (it must stay small, `no_std`-friendly if feasible, and WASM-compatible). Justify new deps in the commit message.
- Accessibility: keyboard-navigable UI, sufficient contrast, no color-only signalling (the climate meter and shadow share must also be readable as numbers/patterns).

## 6. Commands (target; create them as the workspace appears)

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

# --- Below: not created yet ---

# Relay (local)
cd server && npx wrangler dev

# E2E
npx playwright test --trace off

# Headless balance sim
cargo run -p sim --release -- --games 1000 --players 5 --seed 42 --jobs auto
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
| 2026-11-29 | Git workflow: the owner wants agents to **push directly to `main`, without branches or pull requests**. Consequence to keep in mind: there is no review gate, and every push to `main` runs CI and, if it passes, deploys to https://ad2028.com. So run the full baseline (§0) before every push. |
| _open_ | Revisit renderer if (a) smooth surface→orbit zoom becomes a design goal (move everything to Three.js), or (b) profiling shows Canvas 2D is a bottleneck on large maps. |
| 2026-11-29 | Content data: Rust `const` tables in `crates/core` (as Legatum does), not RON/JSON/TOML files. JSON only for scenarios and AI params. Revisit only if community modding becomes a goal. |
| 2026-11-29 | Sync model: host-authoritative with **per-seat filtered `PlayerView` + `VisibleEvent`s** per turn (as Legatum). Guests never run the core; no snapshot or command-log replication. Reconnect via seat token + fresh view. Host saves `GameState` JSON in IndexedDB with `save_version`. |
| 2026-11-29 | Teams: `TeamId` exists in the core from the start. Launch = one player per superpower. Permanent lobby-chosen co-op teams (no mid-game changes, shared victory, gold gifts, map pings, no tech/resource trade) added later as a lobby option. Diplomacy limited to peace/war/alliance between teams; alliances share nothing. |
| 2026-11-29 | Stage 2 planned in `docs/stage-2-plan.md`. AI lives in its own `crates/ai` (plays from `PlayerView` only); a first sim CLI is pulled forward from Stage 4 into Stage 2 (step 2.10) so goal reachability and balance can be checked early. |
| 2026-11-29 | Stages 3–5 planned in `docs/stage-3-plan.md`, `docs/stage-4-plan.md`, `docs/stage-5-plan.md` (steps, acceptance criteria, open questions). Proposals there are not decisions until the owner confirms them. |
| _open_ | Stage 2 design questions (serialization, turn length, shade quota, goal-3 hold time, vision, climate randomness): see `docs/stage-2-plan.md` table. |
| _open_ | Mars unlock under co-op: proposed rule is that a team unlocks Mars when **all** its members complete the 4 goals; the "first to complete" perk goes to that team. |
| _open_ | Whether teammates share vision and unit control (Legatum's rules reference was not verified on this). |

## 9. Keeping Phase 2 (Mars) possible

- Model the world as a set of **maps/layers with ids** (`Moon`, `Orbit`, later `Mars`), not as one hardcoded map.
- A player's **phase state** (`Phase1`, `Phase1Complete`, `Phase2`) is part of the core state; goals are generic `Goal` objects evaluated by the rules engine.
- Phase 1 completion grants **unlock flags/perks**, consumed later by the Mars content; don't special-case Mars inside Phase 1 code.
- Keep resources, units and buildings extensible via data so Mars adds content without touching the engine.

## 10. Agent working agreements

- **Push directly to `main`** (`git push origin main`): no feature branches, no pull requests. Rebase on `origin/main` before pushing; never force-push.
  Because pushes to `main` deploy the site, run the baseline checks from §0 first and push only when they pass.
- Plan briefly, then implement; run the relevant checks from §6 before finishing and report honestly what passed or failed.
- Prefer minimal diffs that match existing patterns. Don't refactor unrelated code.
- If a requirement conflicts with §4 (determinism, i18n, security), stop and flag it instead of working around it.
- Never commit secrets, generated `.wasm`/`node_modules`/`target` artifacts, or large binaries without discussing it.
- Update this file when you add structure, commands or decisions.
