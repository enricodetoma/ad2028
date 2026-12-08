# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/). Versions follow `docs/adr/0003-versioning.md`. Nothing has been tagged yet.

## [Unreleased]

### Changed

- Balance, `RULES_VERSION` 21: China's Titan edge is a construction-cost discount instead of a turn off every Titan build and off the Ocean Drill, and the Titan multipliers are retuned. Titan is within about 3 points of a fair share at normal and hard (was 6). The strategy guide has a section on ASI and the ASI Crisis. Details in `docs/balance/superpowers.md`. Old saves are refused; golden script hash updated.
- Balance, `RULES_VERSION` 20: every Titan start has two water-ice deposits in build range (a single one stalled about 3 % of hard seats for good), the Europa AI no longer misses its first Clipper launch when the lunar Energy stock is empty (about 5 % of seats never finished), and the Titan and Europa construction-cost multipliers are retuned. Europa is within about 3 points of a fair share at normal and hard (was up to 11). A joint search over the EU and USA Mars perks found no improvement; Mars stays within 9. Details in `docs/balance/superpowers.md`. Old saves are refused; golden script hash updated.
- Superpower balance, `RULES_VERSION` 19: the Private Consortium no longer starts with extra Minerals, China's buildings cost 2 % more (was 2.5 %), India loses its construction discount (it keeps cheaper Earth cargo), China's Mars edge is a construction-cost discount instead of a turn off every Mars build, and the four world multipliers are retuned for these perks. Phase 1 and both campaigns are within about 4 points of a fair share at normal and hard (was up to 8). The Titan AI no longer stalls when a producer has no site but its stock covers the deficit. The nightly job checks 16 rotated 5-player baselines with per-superpower win shares. Details in `docs/balance/superpowers.md`. Old saves are refused; golden script hash updated.
- Superpower balance, `RULES_VERSION` 18: the Mars, Titan, Ceres and Europa construction-cost multipliers are retuned against the normal and hard AI with seats rotated, so every superpower is within 9 points of a fair share on every world at both difficulties (was up to 38 at normal). The simulator reports ASI Crisis results per superpower and can rotate superpowers across seats (`--rotate`). Details in `docs/balance/superpowers.md`. Old saves are refused; golden script hash updated.
- Superpower balance, `RULES_VERSION` 15: China's buildings cost 2.5 % more, India's discount is 1.5 % (was 2.5 %), and every superpower has its own construction-cost multiplier on Mars, Titan, Ceres and Europa. Measured with the scripted AI and the RL probe in `docs/balance/superpowers.md`. Old saves are refused; golden script hash updated.

### Added

- Deterministic Rust core: seeded lunar map, buildings with multi-turn construction, economy with life support and Earth cargo, orbital launches and slots,
  shared climate anomaly, the four Phase 1 goals and the Martian Pioneer flag, superpowers, fog of war (`PlayerView`), replay-based saves.
- AI opponents (three presets) and a headless simulator with a nightly balance regression check.
- Playable single-player client (worker-hosted engine, Canvas 2D map, lazy Three.js orbit view, English and Italian, tutorial scenarios, local saves).
- Online multiplayer: Cloudflare relay (Worker + Durable Objects), host-authoritative simultaneous turns, invite links, reconnection, turn timers with AI takeover,
  diplomacy, teams, encrypted cloud saves.
- Accessibility audit (axe), bundle-size budgets, pseudo-locale, randomised hardening tests, a CSP test that plays under the production policy.
- Original vector art (superpower emblems, resource icons, `docs/art/style.md`) and generative ambient music.
- Undo/redo, keyboard shortcuts, turn summary, settings, synthesised sound effects, map pings for teammates, simulator matrices.
- Mars first slice: the colony ship leaves for Mars, a colony appears six turns later on a deterministic Mars surface, and the player can build six kinds of structure there (`Order::BuildMars`, ×1.5 cost, +1 turn) toward a foothold goal (the AI plays it too); the UI has a layer switch, a Mars build menu and a goal row. Mars gets its own surface pass (variable light, subsurface ice, no Helium-3). `RULES_VERSION` 8 (India's construction discount is 2.5 % instead of 5 % after the Stage 4 measurement; old saves are refused; golden script hash updated).
- Tutorial: nine ordered lessons (screen tour, first steps, life support, the four goals, Earth cargo, first launch, climate, colonising Mars, colonising Titan), each step with an instruction, a reason and an optional hint; explanation steps with "Got it"; finished-lesson marks; a next-lesson button. Every lesson is checked against the real engine in CI. Refusals of orders carry a one-line tip, a first visit offers the screen tour once, and the help dialog links to the lessons. Plan and open goals in `docs/tutorial-plan.md`.
- Map view: the lunar map now defaults to an oblique view with raised terrain, side walls, low-Sun lighting and upright structures; the view rotates in 60° steps (Q/E or two buttons) and arrow keys follow the screen. Settings switch back to the flat top-down board and hide the hex grid. Client only (`docs/map-view-plan.md`).
- Full Phase 2 (Mars): standalone Mars scenario + Moon → Mars campaigns (`RULES_VERSION` 10), dedicated Mars mapgen with `Geothermal` vents, deterministic dust storms, terraforming atmosphere gauge, isolated Mars life support (`SendMarsSupply`), He-3 `Reactor`, `MarsOrbit` satellites, Mars AI, simulator baseline (`docs/balance/mars-baseline.json`), Mars WebP textures, and Mars tutorial lesson.
- Full Phase 3 (Titan): standalone `TitanScenario` and 3-phase `GrandCampaign` (`RULES_VERSION` 11, `PROTOCOL_VERSION` 3), 9th resource `Hydrocarbons`, `Terrain::HydrocarbonSea`, `Light::DenseHaze` (zero solar power), Cassini–Huygens deposits (`HydrocarbonLake`, `TholinDunes`, `CryoVent`), 7 Titan structures, deterministic `TitanWeather` (`Haze`/`MethaneRain`/`CryoSquall`), subsurface ocean science meter, `TitanOrbit` (`RadarOrbiter`/`SaturnDepot`), isolated Titan life support (`SendTitanSupply` preferring `MarsLaunchpad` with lunar fallback), Titan AI, simulator baseline (`docs/balance/titan-baseline.json`), lazy Titan terrain/globe WebP assets, `en`/`it` copy, Titan tutorial (`data/scenarios/titan.json`), and Playwright E2E tests (`tests/e2e/titan.spec.ts`).

### Changed

- Superpower balance (`RULES_VERSION` 12, `docs/balance/superpowers.md`): the hard AI now plays the economy rush the RL balance probe found (mines and outposts first, life support deferred, industry later), finishing 2-player Phase 1 in a median of 78 turns instead of 95; Private Consortium's starting bonus is +250 Credits / +20 Minerals instead of +400 / +40; a 5-player hard baseline covers all five superpowers in the nightly balance check. Old saves are refused; golden script hash updated.
- The settings dialog's music switch now takes effect (it was never read).
- Conflict rules: contested hexes and slots now have a winner instead of everyone bouncing (ADR 0002). `RULES_VERSION` 3.
- Initial bundle budget raised to 310 KiB gzip in `scripts/check-bundle.mjs` for Phase 3 WASM + bilingual locales while keeping Three.js and terrain atlases lazy-loaded.

### Known gaps

- Balance tuned only against our AI; no final illustrated art or recorded audio; human playtesting on Moon/Mars/Titan loops and live Cloudflare production verification still pending.
