# ADR 0001 — Saves are replays of setup + submissions

Status: accepted (2026-11-29, Stage 2 step 2.1). Supersedes the "GameState JSON" wording in `AGENTS.md` §8 (2026-11-29, sync model).

## Context

`GameState` must be saved, loaded and (later) handed from one host to another. The core has no dependencies and must stay
small and WASM-friendly (`AGENTS.md` §5). The map alone has ~1800 tiles and is a pure function of the setup.

## Decision

A save is the `GameSetup` plus every turn's submissions in a line-based text format (`crates/core/src/save.rs`), with the final
`state_hash`. Loading replays the turns through the real rules and checks the hash.

- Bit-identical state by construction (determinism is a hard rule anyway).
- No serde, no new dependency in `crates/core`; the parser never panics and returns keyed codes (`save.bad_format`, `save.version_mismatch`, ...).
- Saves are tiny (a few KB for a long game) because the map is regenerated.
- `save_version` is `RULES_VERSION`: any rules or table change refuses old saves (no migrations before v1.0, `AGENTS.md` §4.4), and the
  hash check also catches silent drift.

## Consequences

- Loading costs one full replay (milliseconds per turn in release builds); fine for 150 turns.
- Mid-game edits to rules invalidate saves, which is the intended policy.
- Debuggability: a save is readable and diffable.
- If replay cost ever matters, add periodic state snapshots _behind_ this format; the replay stays the source of truth.
- Wire messages to guests (Stage 3) are JSON per `AGENTS.md` §4.3 and are a separate concern from saves.
