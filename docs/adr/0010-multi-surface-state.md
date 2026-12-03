# ADR 0010 — Unified Multi-Surface State (`SurfaceMapState` & `PlayerSurfaceState`)

Status: accepted (2026-12-03, Solar Odyssey plan step E0).

## Context

`GameState` and `PlayerState` currently store dedicated Mars and Titan fields (`mars`, `mars_colonies`, `mars_structures`, `mars_life_stock`, `titan`, `titan_colonies`, `titan_structures`, `titan_life_stock`). Adding Ceres (`LayerId::Ceres = 4`), Europa (`LayerId::Europa = 5`), and Pluto (`LayerId::Pluto = 6`) by duplicating those fields three more times would multiply boilerplate and risk fog-of-war or hashing divergence.

## Decision

- **Stable legacy Moon/Mars/Titan storage:** keep existing Moon, Mars, and Titan dedicated fields intact so Phase 1–3 tests, balance baselines, and `PlayerView` layouts remain stable and regression-free.
- **Unified outer-surface containers:** add `SurfaceMapState` (`map`, `colonies`, `structures`, `hazard_level`, `hazard_turns_left`, `hazard_cooldown`, `active_turns`, `global_metric`) in `GameState::outer_surfaces: BTreeMap<LayerId, SurfaceMapState>` and `PlayerSurfaceState` (`arrival`, `life_stock`, `last_net`, `in_shortage`, `supply_due`, `last_supply_turn`, `explored`, `goal_done`, `foothold_streak`, `export_total`, `science_total`, `survived_hazard`) in `PlayerState::outer_surfaces: BTreeMap<LayerId, PlayerSurfaceState>`.
- **Unified outer-surface orders:** add `Order::BuildSurface { layer, kind, coord }`, `Order::DemolishSurface { layer, coord }`, `Order::LaunchExpedition { target }`, `Order::SendSupply { target }`, and `Order::LaunchInterstellarExpedition`, routed through the shared surface validation, contest (ADR 0002), and vision pipelines in `turn.rs`, `state.rs`, and `view.rs`.

## Consequences

- Ceres, Europa, and Pluto share one deterministic, `BTreeMap`-ordered state, vision, and hashing pipeline.
- All outer surfaces inherit identical fog-of-war invariants (`BUILD_MAX_RANGE <= VISION_RADIUS - max_vision_penalty`).
