# A.D. 2028

An open source, browser-based, turn-based **4X strategy game about the conquest of space**, with
**simultaneous turn resolution**, online multiplayer and single player vs AI. English and Italian from day one.

Each player leads a superpower. Starting in **2028**, you build an autonomous **Moon base** and launch satellites to the
Sun–Earth **Lagrange point L1** to shade the Earth and fight climate change, while rivals compete for the best lunar hexes
and orbital slots. Complete four structural goals (closed-loop self-sufficiency, a Mass Driver, the L1 solar shield,
a cislunar shipyard) to unlock the next phase: **colonizing Mars**.

Inspired, in architecture, by [Legatum](https://playlegatum.com): a deterministic Rust core compiled to WebAssembly,
a TypeScript client with a 2D renderer, and a thin Cloudflare relay.

## Status

**Pre-alpha — Stage 1.** Today the repository contains the deterministic Rust core
(`crates/core`): seeded lunar map generator, resources, and a simultaneous-turn resolver, plus a WebAssembly build
(`crates/wasm`) and a small web client (`web/`, English and Italian) that generates and displays lunar maps.
The site is meant to be served at <https://ad2028.com>. The game itself is not playable yet.

## Build and test

Requires a recent stable Rust toolchain.

```bash
scripts/check-no-float.sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The web client also needs Node 22, the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
cd web && npm ci && npm run build:wasm
npm run dev          # local dev server
npm run lint && npm run typecheck && npm test && npm run check:locales
```

## Documentation

- [`AGENTS.md`](AGENTS.md) — project guide: design, architecture, hard rules, conventions, roadmap, decisions log, and a
  **session handoff** section (start here, whether you are a human or an AI agent).
- [`docs/deploy.md`](docs/deploy.md) — how the site is deployed to Cloudflare (ad2028.com).
- [`docs/stage-2-plan.md`](docs/stage-2-plan.md) — concrete steps for Stage 2 (single-player Phase 1 loop vs AI).

## License

MIT — see [`LICENSE`](LICENSE).
