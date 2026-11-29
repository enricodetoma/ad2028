# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/). Versions follow `docs/adr/0003-versioning.md`. Nothing has been tagged yet.

## [Unreleased]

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
- Tutorial: seven ordered lessons (screen tour, first steps, life support, the four goals, Earth cargo, first launch, climate), each step with an instruction, a reason and an optional hint; explanation steps with "Got it"; finished-lesson marks; a next-lesson button. Every lesson is checked against the real engine in CI. Refusals of orders carry a one-line tip, a first visit offers the screen tour once, and the help dialog links to the lessons. Plan and open goals in `docs/tutorial-plan.md`.
- Map view: the lunar map now defaults to an oblique view with raised terrain, side walls, low-Sun lighting and upright structures; the view rotates in 60° steps (Q/E or two buttons) and arrow keys follow the screen. Settings switch back to the flat top-down board and hide the hex grid. Client only (`docs/map-view-plan.md`).

### Changed

- The settings dialog's music switch now takes effect (it was never read).
- Conflict rules: contested hexes and slots now have a winner instead of everyone bouncing (ADR 0002). `RULES_VERSION` 3.

### Known gaps

- Balance tuned only against our AI; no final art or audio; Mars has no dust storms or Mars climate, and its balance is untested; relay and site not verified in production from the build environment.
