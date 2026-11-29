# Extending the game (and the Mars bridge)

`AGENTS.md` §9 asks that Mars can be added as content, not as an engine rewrite. This page records what is ready and what is not.

## Ready
* **Content by tables.** Buildings, satellites, orbital nodes, superpowers, goals, climate and costs are enums plus `const`/`match` tables in
  `crates/core/src/data/`; adding one touches the table, the stable key, the locale files and (for the UI) a shape. See `docs/architecture.md`.
* **Goals are generic.** `GoalId` objects are evaluated in `goals.rs`; a new goal is a variant, a progress field and an evaluation arm.
* **Phase state exists.** `PlayerPhase` (`Phase1`, `Phase1Complete`) and the `MartianPioneer` flag (`GameState::pioneers`, granted per *team*) are core state;
  Mars content should consume them and must not special-case Phase 1 code.
* **Stable keys and codes** (`key()` on every enum) map mechanically to locale keys, so new content needs no code-side text.
* **The protocol is versioned** (`protocol_version`, `RULES_VERSION`, save format), so new layers can be introduced with a version bump.

## Not ready (honest list)
* **No layer abstraction.** There is one `LunarMap` and one orbital layer; `LayerId { Moon, Orbit, Mars }` and a common map trait do **not** exist yet.
  A Mars surface would need the generator to be parameterised, structures keyed by `(layer, coord)`, `PlayerView` carrying several surfaces,
  and a second renderer instance in the client.
* **No `Phase2` state and no stub.** The planned "Mars stub behind a flag that proves the seams" was **not** built.
* Resources and buildings are global enums; per-layer availability is not modelled.

## Suggested first steps for Phase 2
1. Introduce `LayerId` and make `structures` and the map layer-aware behind the existing API, keeping every golden hash unchanged for the Moon.
2. Add `PlayerPhase::Phase2` entered through an explicit order that requires the team's `MartianPioneer` flag and a completed shipyard.
3. Write `docs/phase-2-design.md` decisions into tables and a second scenario, then reuse the simulator to balance the transit.
