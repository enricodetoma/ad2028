# Extending the game (Phase 2 Mars & Phase 3 Titan)

`AGENTS.md` §9 asks that outer-system phases can be added as content, not as an engine rewrite. Phases 2 (Mars) and 3 (Titan) are now both implemented on top of these extension seams.

## Ready

- **Content by tables.** Buildings, satellites, orbital nodes, superpowers, goals, climate/weather and costs are enums plus `const`/`match` tables in
  `crates/core/src/data/`; adding one touches the table, the stable key, the locale files and (for the UI) a shape/3D model. See `docs/architecture.md`.
- **Multi-layer engine.** `LayerId { Moon, Orbit, Mars, Titan }` (`crates/core/src/layer.rs`), shared validation/contest/economy/fog pipelines in `crates/core/src/{turn,economy,view}.rs`, generic `GoalId` / `MarsGoalId` / `TitanGoalId`, `PlayerPhase`, and `ScenarioKit` starting states (`MarsStart`, `MarsLesson`, `TitanStart`, `TitanLesson`).
- **Phase 2 (Mars) and Phase 3 (Titan) complete (`RULES_VERSION` 11):**
  - Mars (`docs/mars-plan.md`, ADRs 0004–0006): dedicated Mars mapgen with `Geothermal` vents, dust storms, terraforming atmosphere gauge, isolated Mars life support (`SendMarsSupply`), He-3 `Reactor`, `MarsOrbit` satellites, 3 Mars goals, `FullCampaign` / `MarsScenario`.
  - Titan (`docs/titan-plan.md`, ADRs 0007–0009): `ResourceKind::Hydrocarbons`, `Terrain::HydrocarbonSea`, `Light::DenseHaze` (`SolarArray` disabled on Titan), Cassini–Huygens deposits (`HydrocarbonLake`, `TholinDunes`, `CryoVent`), 7 Titan structures, deterministic `TitanWeather` (`Haze`/`MethaneRain`/`CryoSquall`), subsurface ocean science meter, `TitanOrbit` (`RadarOrbiter`/`SaturnDepot`), isolated Titan life support (`SendTitanSupply` preferring `MarsLaunchpad` with lunar fallback), `GrandCampaign` / `TitanScenario`, Titan AI, sim baseline (`docs/balance/titan-baseline.json`), lazy terrain/globe WebP atlases, `titan.json` lesson, and Playwright E2E coverage.
- **Stable keys and codes** (`key()` on every enum) map mechanically to locale keys, so new content needs no code-side text.
- **The protocol is versioned** (`PROTOCOL_VERSION = 3`, `RULES_VERSION = 11`, save format), so new layers cleanly reject incompatible saves/peers.

## What remains open

- Per-layer resource availability still relies on explicit layer-buildable flags (`StructureKind::lunar()` / `mars()` / `titan()`), building deposit constraints, and the UI hiding `hydrocarbons` while unengaged on Titan.
- Human playtest feedback and balance tuning beyond self-play AI remain pending for all three phases.
