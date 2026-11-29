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

- **A first playable Mars slice exists.** `LayerId { Moon, Orbit, Mars }` (`crates/core/src/layer.rs`). The Mars surface is generated deterministically from the game seed
  (independent stream, the Moon's golden map hash is unchanged) with the lunar generator plus `martianize` (`layer.rs`): no eternal light or permanent shadow, no Helium-3 (it becomes minerals), subsurface ice on about one plain or highland hex in six, so ice miners work on open ground; each player gets a colony site with ice in building range. `GameState` keeps
  `mars_structures` beside the lunar `structures`; `PlayerView.mars` carries tiles, colonies and structures once the player's ship has arrived.
- **Phase 2 rules (`RULES_VERSION` 6).** `Order::LaunchColonyShip` (Phase 1 complete, Martian Pioneer flag, operational Shipyard, `MARS_SHIP_COST`) starts a six-turn transit ending in
  `MarsArrived`, which founds the colony. `Order::BuildMars { kind, coord }` builds one of `MARS_BUILDABLE` (Outpost, Habitat, Solar Array, Ice Miner, Greenhouse, Regolith Mine) within 3 hexes of
  the colony or an own Mars structure, at `MARS_COST_PERMILLE` (×1.5) and one extra construction turn; contests are resolved per layer. The Phase 2 goal is a foothold: a solar array, an ice miner
  and a greenhouse operational, with no life-support shortage, for `MARS_FOOTHOLD_TURNS` turns (`MarsFootholdEstablished`). Saves use tokens `M` and `X<kind>,<q>,<r>`.
- **Still missing:** dust storms and CO₂ (a per-turn Mars climate), Mars-only resources and goals beyond the foothold, Mars scenarios and balance. The AI does play Phase 2 (launches the ship once a pioneer, then builds the foothold set), but it is not tuned.
- Resources and buildings are global enums; per-layer availability is not modelled.

## Suggested first steps for Phase 2

1. Add a Mars climate (dust storms, CO₂) on top of `martianize`.
2. Add Mars goals beyond the foothold and tune the AI's Phase 2 play (`docs/phase-2-design.md`).
3. Write `docs/phase-2-design.md` decisions into tables and a second scenario, then reuse the simulator to balance the transit.
