# ADR 0013 — Campaign Modes (`SolarOdyssey`), Starting Kits, and Baseline Isolation

Status: accepted (2026-12-03, Solar Odyssey plan step E0).

## Context

The codebase currently supports `VictoryMode::{FullCampaign, Phase1Only, MarsScenario, GrandCampaign, TitanScenario}` with verified AI balance baselines (`docs/balance/baseline.json`, `mars-baseline.json`, `titan-baseline.json`). Adding Ceres, Europa, Enceladus, Pluto, and the Interstellar finale must not invalidate any existing campaign mode or balance baseline.

## Decision

- **Preserve existing modes:** keep `VictoryMode` codes `0..=4` and `ScenarioKit` codes `0..=3` unchanged in rules, perks, and win conditions.
- **Add Solar Odyssey & outer standalone modes (E1–E5):** extend `VictoryMode` with `SolarOdyssey = 5` (Moon → Mars → Ceres → Europa → Enceladus Refuel → Titan → Pluto → Interstellar Departure), `CeresScenario = 6`, `EuropaScenario = 7`, and `PlutoScenario = 8`, paired with deterministic starting kits (`CeresStart`, `EuropaStart`, `PlutoStart`, plus tutorial kits `CeresLesson`, `EuropaLesson`, `PlutoLesson`).
- **Independent map streams:** each new planetary surface uses its own seed salt (`CERES_SEED_SALT`, `EUROPA_SEED_SALT`, `PLUTO_SEED_SALT`) so Moon `GOLDEN_MAP_2028_4P`, Mars, and Titan maps stay bit-identical.

## Consequences

- Existing Phase 1, Mars, and Grand Campaign players and CI balance gates are completely unaffected, while each new outer world is testable in ~35–65 turns via its standalone scenario.
