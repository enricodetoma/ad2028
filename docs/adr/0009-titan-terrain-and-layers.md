# ADR 0009 — Titan surface terrain model, `Light::DenseHaze`, and multi-layer generalization

Status: accepted (2026-12-02, Titan plan step P3.1).

## Context

Adding Titan introduces a third planetary hex surface (`LayerId::Titan`) alongside `Moon` and `Mars`, plus liquid hydrocarbon seas, dense photochemical haze, and three new deposit types. Duplicating validation, contest resolution, and fog-of-war code for a third surface would invite subtle divergence bugs.

## Decision

- **Layer & surface types:** add `LayerId::Titan = 3` (`is_surface() == true`), `Terrain::HydrocarbonSea = 5` (`is_buildable() == false`, utilizing the 6th cell of the 3×2 terrain atlas; never generated on Moon or Mars), `Light::DenseHaze = 3` (`solar_permille == 0`), and `DepositKind::{HydrocarbonLake = 4, TholinDunes = 5, CryoVent = 6}`.
- **Placement rules:** `MethaneHarvester` is placed on `DepositKind::HydrocarbonLake` tiles (including `Terrain::HydrocarbonSea` shoreline/lake hexes), `TholinRefinery` on `DepositKind::TholinDunes`, `OceanDrill` on `DepositKind::CryoVent`, and `IceMiner` on `DepositKind::WaterIce` (excluding `Peak` and `HydrocarbonSea`).
- **Independent map generation:** `generate_titan(seed, players)` uses `seed ^ TITAN_SEED_SALT` so lunar `GOLDEN_MAP_2028_4P` and Martian maps never change.
- **Shared surface-layer pipeline:** factor parameterized surface validation, demolition, hex-contest resolution (ADR 0002), and construction progression helpers in `crates/core/src/turn.rs` (and shared layer view/vision helpers) across `Moon`, `Mars`, and `Titan`.

## Consequences

- All three surface layers obey the exact same ADR 0002 contest rules and fog-of-war guarantees (`BUILD_MAX_RANGE <= VISION_RADIUS - TITAN_SQUALL_VISION_PENALTY` enforced at compile time).
