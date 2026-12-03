# ADR 0012 — Tenth Resource `BioData` and Integer `AstrobiologyProgress`

Status: accepted (2026-12-03, Solar Odyssey plan step E0).

## Context

The Solar Odyssey expansion introduces a multi-world Search for Extraterrestrial Life spanning Ceres, Europa, Enceladus, Titan, and Pluto. Players must conduct real scientific operations across all five worlds, never obtain definitive confirmation or refutation of alien life, and unlock five enabling interstellar technologies from the research itself.

## Decision

- **10th resource (`ResourceKind::BioData = 9`, `ResourceKind::COUNT = 10`):** `Stock` holds `[i64; 10]`. Outer astrobiology facilities (`BrineExtractor`, `OrganicClayLab`, `CryobotDock`, `AstroBioLab`, `PlumeSpectrometer`, `OceanDrill`, `AeroHub`, `CryoCalderaTap`) generate `BioData`, which is spent on astrobiology pillar synthesis, `SglPrecursor` calibration, and `InterstellarDrydock` construction.
- **Integer `AstrobiologyProgress` (`crates/core/src/astrobiology.rs`):** store 5 per-pillar integer progress counters (`[i64; 5]`), completion turns (`[Option<u32>; 5]`), and a 5-bit `unlocked_techs: u8` bitmask (`BioRegenEcology`, `RadiotrophicShielding`, `CryoCatalyticPropulsion`, `CryoMetabolicStasis`, `SglExoplanetLock`) on `PlayerState`, hashed into `state_hash()`.
- **Zero prose in core & inconclusive framing:** `crates/core` emits only `Event::AstrobiologyDiscovery { player, pillar, tech }`; all NASA CoLD-inspired inconclusive scientific findings live in `locales/en.json` and `locales/it.json`.
- **Compatibility:** `rl/crates/ad2028-rl-env/src/obs.rs` continues iterating explicitly over `PHASE1_RESOURCES` (`[ResourceKind; 8]`). `web/src/game-ui.ts` hides `bio_data` when balances and net are zero. `GOLDEN_SCRIPTED_GAME` is updated deliberately because `Stock::hash_into()` hashes 10 slots and `PlayerState` hashes `astrobiology`.

## Consequences

- Phase 1–3 UIs stay visually unchanged when `BioData` is unused, RL Phase 1 tensor indices remain invariant, and the astrobiology arc stays 100% deterministic and bilingual.
