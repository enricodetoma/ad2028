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
- Mars preview: the colony ship can leave for Mars and, six turns later, a colony appears on a deterministic Mars surface that the UI can show (`LayerId`); nothing can be built there yet. `RULES_VERSION` 5.
### Changed
- Conflict rules: contested hexes and slots now have a winner instead of everyone bouncing (ADR 0002). `RULES_VERSION` 3.
### Known gaps
- Balance tuned only against our AI; no final art or audio; Mars content not implemented; relay and site not verified in production from the build environment.
