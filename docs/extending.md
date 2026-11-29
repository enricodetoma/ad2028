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
* **A Phase 2 entry stub exists, nothing more.** `PlayerPhase::Phase2` and `Order::LaunchColonyShip` (needs Phase 1 complete, the Martian Pioneer flag, an operational
  Shipyard and `MARS_SHIP_COST`) put the player on a six-turn transit that ends in a `MarsArrived` event. It proves that a phase transition is just an order plus a table; there is no Mars map,
  no Mars goals and the AI never uses it. The UI offers a preview button only to pioneers.
* Resources and buildings are global enums; per-layer availability is not modelled.

## Suggested first steps for Phase 2
1. Introduce `LayerId` and make `structures` and the map layer-aware behind the existing API, keeping every golden hash unchanged for the Moon.
2. Replace the transit stub with the real Mars arrival (a surface generated for the layer) once step 1 exists.
3. Write `docs/phase-2-design.md` decisions into tables and a second scenario, then reuse the simulator to balance the transit.
