# Extending the game (and the Mars bridge)

`AGENTS.md` §9 asks that Mars can be added as content, not as an engine rewrite. This page records what is ready and what is not.

## Ready

- **Content by tables.** Buildings, satellites, orbital nodes, superpowers, goals, climate and costs are enums plus `const`/`match` tables in
  `crates/core/src/data/`; adding one touches the table, the stable key, the locale files and (for the UI) a shape. See `docs/architecture.md`.
- **Goals are generic.** `GoalId` objects are evaluated in `goals.rs`; a new goal is a variant, a progress field and an evaluation arm.
- **Phase state exists.** `PlayerPhase` (`Phase1`, `Phase1Complete`) and the `MartianPioneer` flag (`GameState::pioneers`, granted per _team_) are core state;
  Mars content should consume them and must not special-case Phase 1 code.
- **Stable keys and codes** (`key()` on every enum) map mechanically to locale keys, so new content needs no code-side text.
- **The protocol is versioned** (`protocol_version`, `RULES_VERSION`, save format), so new layers can be introduced with a version bump.

## Not ready (honest list)

- **Only the seams exist, not the content.** `LayerId { Moon, Orbit, Mars }` exists (`crates/core/src/layer.rs`). The Mars surface is generated deterministically from the game seed
  (independent stream, the Moon's golden map hash is unchanged) with the _lunar_ generator, so it looks lunar; each player gets a colony site; `PlayerView.mars` carries it after the
  player's ship arrives and the UI can switch the map to it. Structures are still keyed by lunar coordinates only: building on Mars needs structures keyed by `(layer, coord)`, a Mars-specific
  generator (dust storms, subsurface ice, CO₂) and rules.
- **A Phase 2 entry stub exists, nothing more.** `PlayerPhase::Phase2` and `Order::LaunchColonyShip` (needs Phase 1 complete, the Martian Pioneer flag, an operational
  Shipyard and `MARS_SHIP_COST`) put the player on a six-turn transit that ends in a `MarsArrived` event. It proves that a phase transition is just an order plus a table; there is no Mars map,
  no Mars goals and the AI never uses it. The UI offers a preview button only to pioneers, and once the ship arrives a layer switch shows the Mars surface with colonies (nothing can be built there).
- Resources and buildings are global enums; per-layer availability is not modelled.

## Suggested first steps for Phase 2

1. Key `structures` by `(layer, coord)` behind the existing API, keeping every golden hash unchanged for the Moon.
2. Write a Mars generator and the first Mars rules and goals (`docs/phase-2-design.md`).
3. Write `docs/phase-2-design.md` decisions into tables and a second scenario, then reuse the simulator to balance the transit.
