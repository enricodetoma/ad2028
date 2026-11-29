# Architecture for contributors

```
Browser (host or single player)                         Browser (guest)
┌──────────────────────────────────────────┐            ┌──────────────────────────┐
│ UI (game-ui.ts) ── GameSession ──┐       │            │ UI ── GuestSession       │
│                                  ▼       │            │        (no engine)       │
│  LocalSession / HostSession   Transport  │            └───────────▲──────────────┘
│                                  │       │                        │ views, events
│            Web Worker: GameHost ─┘       │   WebSocket            │ orders
│            └ WASM engine (Rust core + AI)│◄──────────► Relay (Worker + Durable Object)
└──────────────────────────────────────────┘             membership, tokens, forwarding only
```

- **`crates/core`** is the rules: deterministic, integer-only, no text, no I/O. `resolve_turn` is the only way the state changes. `view.rs` is the only
  way anyone else sees it. Content lives in `data/*.rs` tables.
- **`crates/ai`** plays from a `PlayerView` only. **`crates/sim`** runs many AI games for balance and regression checks.
- **`crates/wasm`** converts between core types and JSON messages (`protocol_version`); it contains no rules.
- **`web/`** has three layers: engine wrapper (`core.ts`, `core-game.ts`, `session.ts`, `game-worker.ts`), pure view logic (`view-model.ts`, `events.ts`,
  `tutorial.ts`), and DOM (`game-ui.ts`, `online.ts`, `main.ts`) over a swappable `MapRenderer` (Canvas 2D; Three.js only for the lazy orbit view).
- **Online:** the host's browser runs the authoritative engine through `HostCoordinator` (orders per seat, timers, AI takeover, per-seat views).
  `server/` forwards opaque payloads between seats; see [`protocol.md`](protocol.md).
- **Tests:** Rust unit/property tests and golden hashes; web unit tests against the real WASM; relay unit tests (`RoomCore`) plus integration tests on a real
  workerd; Playwright e2e (single player, two-browser online play, accessibility, i18n); sim baseline check nightly.

## Where to change what

| I want to…                    | Edit                                                                                                                                                                     |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| change a cost, time or output | `crates/core/src/data/*.rs`, then refresh the golden hash and the balance baseline                                                                                       |
| add a building                | `StructureKind` + tables, placement rule in `data/buildings.rs`, shape in `web/src/building-shapes.ts`, `building.<key>.*` in both locales, AI build order if it matters |
| add an order                  | `orders.rs`, `turn.rs` (validate/apply), `save.rs`, `crates/wasm/src/game.rs`, `web/src/protocol.ts`, UI and locale keys                                                 |
| add a language                | [`translating.md`](translating.md)                                                                                                                                       |
| add a tutorial                | a JSON file in `data/scenarios/`, register it in `web/src/scenarios.ts`, add its texts                                                                                   |
