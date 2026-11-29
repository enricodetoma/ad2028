# ADR 0006 — Scenario starting kits

Status: accepted (2026-11-29, Mars plan step P2.1; satisfies `docs/tutorial-plan.md` T.7).

## Context

Reaching Mars from Turn 1 takes ~100+ lunar turns, making standalone Mars play, Mars balance sweeps in `crates/sim`, and mid/late-game tutorial lessons impractical without a deterministic starting state.

## Decision

- Add `ScenarioKit` (`crates/core/src/data/kits.rs`) and `pub kit: Option<ScenarioKit>` on `GameSetup`.
- `kit: None` leaves standard games untouched and preserves standard map generation.
- When `kit: Some(k)` is provided, `GameState::new` applies the deterministic setup routine `apply_kit(&mut state, k)` at Turn 1 (placing pre-built lunar structures, orbital satellites, Mars colonies, stocks, explored masks, and `PlayerPhase`), and `GameSetup::kit` is serialized in the replay save header (`crates/core/src/save.rs`) and hashed in `GameState::state_hash()`.
- Initial kits: `ScenarioKit::MarsStart` (standalone playable Mars Scenario for 1–8 players) and `ScenarioKit::MarsLesson` (tutorial lesson starting state).

## Consequences

- Replay-based saves (ADR 0001) remain the single save format with zero migration or snapshot duplication.
- `ad2028-sim` can run dedicated Mars-only balance sweeps (`--mode mars`) deterministically across thousands of seeds.
