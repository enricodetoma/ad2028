# Stage 4 plan — Polish & balance

## Status (2026-11-29)

Done: 4.4 balance regression (baseline + nightly workflow), 4.6 accessibility (axe on the game screen and dialogs in en/it, keyboard-only play),
4.7 tutorial content (four scenarios, one is the Stage 2 hook example), 4.11 bundle budgets in CI (numbers in `docs/performance.md`), 4.12 partial
(ICU plurals, `?pseudo=1`, translator guide `docs/translating.md`), 4.13 partial (randomised invariant, arrival-order and save-loader tests in the core;
no `cargo-fuzz`/`proptest`, no `cargo deny`), 4.2 partial (the AI accepts treaties; no new difficulty ladder beyond the Stage 2 presets).
**Since then:** 4.1 sim matrices (`--players 2,4,8 --difficulty easy,hard`), most of 4.5 (undo/redo, keyboard shortcuts with a help dialog, a turn summary, a settings dialog with interface scale),
4.10 as synthesised Web Audio sound effects and generative ambient music (`audio.ts`, `music.ts`), with volume and mute, no assets, off by default. **Measured, not tuned:** 4.3 has an AI-only measurement in `docs/balance/stage-4.md` (the India outlier was fixed in `RULES_VERSION` 8; the 100–150 finish window is met in only 91 %, 89 % and 35 % of 2, 4 and 8 player games). **Not done:** 4.3 balance passes with human playtests, 4.8–4.9 final art
(commissioned or illustrated art is an owner decision; the original vector set in `web/src/art.ts` and the style guide `docs/art/style.md` cover 4.8 and a minimal 4.9), 4.14 external playtests, and the rest of the UX pass (mobile layout work, onboarding polish).
Accessibility checks do not cover the lobby, orbit dialog, or a game in progress beyond turn 1.

> Goal (from `AGENTS.md` §7): the game is **tuned, readable and pleasant**: AI-vs-AI simulations drive balance,
> a bilingual interactive tutorial teaches the loop, and placeholder visuals and sounds are replaced by final art and audio.
>
> Estimated 2 months (roadmap months 7–8). Durations are ordering hints, not promises.

## 0. Where Stage 4 starts

Stages 2 and 3 are done: the full Phase 1 loop vs AI and online, sim CLI v0 and a first balance pass
(`docs/balance/stage-2.md`), tutorial hooks (2.16), lobby, reconnection and saves.
Stage 4 adds no new core systems; it changes **numbers, content, presentation and robustness**.
Any rule change found necessary here goes through an ADR and golden-hash updates as usual.

## 1. Tracks and ordering

```
Track A (balance):        4.1 sim CLI v1 ─► 4.2 AI v2 ─► 4.3 balance passes ─► 4.4 balance regression in CI
Track B (UX):             4.5 UX pass ─► 4.6 accessibility audit ─► 4.7 tutorial content
Track C (art & audio):    4.8 art direction & asset pipeline ─► 4.9 final art ─► 4.10 audio
Track D (quality):        4.11 performance ─► 4.12 i18n completeness ─► 4.13 hardening (fuzz, property, load)
Exit:                     4.14 playtests ─► 4.15 acceptance
```

---

## Track A — Balance

### 4.1 Sim CLI v1

- **Work:** extend `crates/sim` with scenario matrices (players 2–8, map radius, superpower mixes, AI difficulty, teams), per-metric statistics with
  confidence intervals, and a machine-readable report (JSON) plus a short Markdown summary. New metrics: turn of each goal per superpower, climate
  peak and disaster count, share of games where nobody finishes, conflict/bounce rate, AI invalid-order rate, game length.
  Keep "deterministic per seed regardless of `--jobs`".
- **Tests:** report schema test; determinism across job counts; a CI smoke run under a time budget.

### 4.2 AI v2

- **Work:** difficulty levels that differ in decision quality, not in cheating (the AI keeps playing from `PlayerView` only); personalities via `data/` AI params
  (cooperative on climate vs opportunistic); diplomacy decisions (3.12); better handling of contested hexes/slots under the final conflict rule (3.11);
  a time budget per turn in the Web Worker so large games stay responsive.
- **Tests:** each difficulty beats the previous one in > 60 % of sim games (placeholder); AI turn time under budget on the largest map; still deterministic.

### 4.3 Balance passes

- **Work:** iterate on `crates/core/src/data/*.rs` with the sim: superpower win rates within the agreed tolerance, Phase 1 length in the target window,
  climate pressure strong enough that ignoring L1 is punished but not hopeless, Mass Driver clearly better than launchpads once built, Earth cargo a useful but
  costly crutch. Record each pass with its sim summary and the reasoning in `docs/balance/stage-4.md`. Bump `RULES_VERSION` when tables change
  (old saves are refused, as decided).
- **Exit numbers (placeholders to agree on):** every superpower within ±5 % of fair share; ≥ 95 % of default games have a Phase 1 finisher between turn 100 and 150.

### 4.4 Balance regression in CI

- **Work:** a nightly (not per-push) GitHub Actions job runs a fixed sim batch and compares key metrics against a committed baseline
  (`docs/balance/baseline.json`) with tolerances; it fails loudly when a change shifts balance unexpectedly. Updating the baseline is a deliberate commit.

## Track B — UX

### 4.5 UX pass

- **Work:** turn summary screen (what happened, what changed, what needs attention), notifications for shortages/climate/goal milestones, clearer build
  placement previews (valid hexes, expected yield), resource tooltips with breakdowns, undo/redo for drafted orders, keyboard shortcuts with a help overlay,
  settings screen (language, audio, animation, UI scale), consistent empty/error states. Mobile/tablet layout: decide target (proposal: playable on tablet,
  readable on phone).
- **Tests:** Playwright flows for each new screen; screenshot checks in `en` and `it`.

### 4.6 Accessibility audit

- **Work:** WCAG 2.2 AA target for DOM UI: keyboard navigation everywhere (including hex selection on the canvas via keys), focus order, screen-reader
  labels for HUD/climate meter/goal progress (`aria-live` for turn results), contrast, **no colour-only signals** (patterns + numbers for climate and shade share),
  colour-blind-safe palettes, `prefers-reduced-motion`, scalable text. Use `@axe-core/playwright` (justify the dev dependency).
- **Tests:** axe checks with zero serious violations on every screen; keyboard-only Playwright playthrough of the tutorial.

### 4.7 Tutorial content (bilingual, interactive)

> Superseded in detail by the tutorial track in [`docs/tutorial-plan.md`](tutorial-plan.md) (goals T.1–T.14), which has its own status and acceptance criteria.

- **Work:** scenarios in `data/scenarios/` on the 2.16 hooks: (1) build a base and balance life support, (2) Earth cargo and why to avoid it, (3) Mass Driver and
  launches, (4) climate and L1 shade, (5) shipyard and Phase 1 completion. Each step highlights UI elements and waits for a specific order; all text in
  `locales/` (en + it). Skippable, resumable, replayable from the menu.
- **Tests:** each scenario completes in Playwright in both languages; locale parity.

## Track C — Art and audio

### 4.8 Art direction and asset pipeline

- **Work:** a short style guide (`docs/art/style.md`: palette, lighting of the lunar South Pole, icon grid, typography); asset licensing policy — only assets
  under licenses compatible with an MIT project (own work under CC BY 4.0 or CC0; record author and license per file in `assets/LICENSES.md` or a manifest);
  build pipeline for sprites/atlases and SVG icons; size budget per asset type. Discuss large binaries before committing them (`AGENTS.md` §10); consider
  Git LFS or an asset release download if the total grows.

### 4.9 Final art

- **Work:** terrain tiles for every lunar terrain/light/deposit combination, building and construction-state sprites, superpower emblems, UI icons for
  resources/events/goals, orbital-view models/textures (Earth, Moon, L-points, satellites, shade cone), title screen. Terrain chunk caching per zoom level
  (deferred in Stage 1) lands here if not done earlier.
- **Tests:** screenshot tests at fixed seeds; frame time budget (4.11).

### 4.10 Audio

- **Work:** ambient music per view, UI and event SFX, master/music/SFX volume and mute in settings, audio lazily loaded and started only after a user gesture,
  licenses recorded as in 4.8. No audio carries information that is not also shown visually.

## Track D — Quality

### 4.11 Performance

- **Work:** profile the largest supported map with 8 players: Canvas frame time, view diffing, WASM resolve time, AI time, message size per turn (3.16).
  Budgets (placeholders): 60 fps pan/zoom on a mid-range laptop, turn resolution < 200 ms, guest view < 256 KiB per turn, WASM < 1 MiB gzip, initial
  page < 500 KiB gzip without Three.js. Revisit the renderer decision (`AGENTS.md` §8 open row) with the numbers.
- **Tests:** bundle-size budget in CI; a benchmark job for the core (`cargo bench` or a sim timing report).

### 4.12 i18n completeness

- **Work:** ICU plural/select formatting (decision: in-repo extension vs a library such as `intl-messageformat`; ADR), locale-aware number/unit/date helpers,
  a pseudo-locale (`en-XA`: accented and 40 % longer strings) to catch overflow and hardcoded text, translator guide (`docs/translating.md`), glossary of game
  terms in `en`/`it` so the two stay consistent.
- **Tests:** `check:locales` validates ICU syntax and plural categories per language; pseudo-locale screenshot run.

### 4.13 Hardening

- **Work:** `cargo-fuzz` targets for save parsing and order validation (no panics, keyed errors only); property tests (`proptest`, dev-dependency) for economy
  invariants (no negative stock, conservation where expected) and turn resolution order independence of submission arrival; relay load test (from 3.16) at
  the target concurrency; dependency audits (`cargo deny`, `npm audit`) in CI.
- **Tests:** fuzzers run for a fixed time in a nightly job; property tests in the normal suite.

## Exit

### 4.14 Playtests

- **Work:** at least two rounds of external playtests (single player and online, `en` and `it` speakers) with a short structured questionnaire; findings and
  fixes recorded in `docs/playtests/`. Fixes are ordinary commits with tests.

### 4.15 Stage 4 acceptance (definition of done)

- [ ] Balance exit numbers met and documented in `docs/balance/stage-4.md`; nightly balance regression green.
- [ ] Tutorial complete in `en` and `it`; a new player finishes it without help in playtests.
- [ ] Final art and audio in place, every asset with a recorded compatible license.
- [ ] Accessibility: axe clean, keyboard-only playthrough, no colour-only signals.
- [ ] Performance budgets met and enforced in CI.
- [ ] Fuzzing and property tests in place; no open crash bugs.
- [ ] `AGENTS.md` and docs reflect reality.

## Open design questions

| #   | Question                            | Proposal                                                                                                       |
| --- | ----------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| 1   | ICU messages: in-repo or library    | small library (`intl-messageformat`) if bundle cost is acceptable                                              |
| 2   | Mobile target                       | playable on tablet, readable on phone                                                                          |
| 3   | Where large art/audio binaries live | Git LFS or release assets once the total exceeds ~50 MiB                                                       |
| 4   | Telemetry                           | none by default; optional, opt-in, anonymous balance stats only if the owner wants them (needs a privacy note) |
| 5   | Who produces final art and audio    | owner to decide: commissioned, community, or CC0 sources                                                       |
