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

**Pre-alpha.** The single-player game is playable in the browser against AI opponents (build a base, balance life support, launch
satellites with a mass driver, fight the climate anomaly, assemble the shipyard modules and unlock Mars), and online multiplayer
(host a room, share an invite link, play simultaneous turns) works against the relay in `server/`. Balance is tuned against our own AI only,
there is no final art or audio yet, and Mars itself is not implemented. See [`AGENTS.md`](AGENTS.md) §0 for exactly what is and is not verified.
The site is meant to be served at <https://ad2028.com>.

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

The relay (`server/`) and the end-to-end tests (`tests/e2e/`) have their own `package.json`; see [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Documentation

- [`AGENTS.md`](AGENTS.md) — project guide: design, architecture, hard rules, conventions, roadmap, decisions log, and a
  **session handoff** section (start here, whether you are a human or an AI agent).
- [`docs/strategy-guide.md`](docs/strategy-guide.md) — how to play: step-by-step plans for every milestone and superpower.
- [`docs/deploy.md`](docs/deploy.md) — how the site is deployed to Cloudflare (ad2028.com).
- [`CONTRIBUTING.md`](CONTRIBUTING.md), [`docs/architecture.md`](docs/architecture.md), [`docs/translating.md`](docs/translating.md),
  [`docs/extending.md`](docs/extending.md) — for contributors.
- [`docs/protocol.md`](docs/protocol.md) — the wire protocol; [`docs/adr/`](docs/adr/) — architecture decisions; [`docs/balance/`](docs/balance/) — balance notes.
- [`docs/stage-2-plan.md`](docs/stage-2-plan.md) … [`docs/stage-5-plan.md`](docs/stage-5-plan.md) — the roadmap in detail, with the status of each stage.

## License

MIT — see [`LICENSE`](LICENSE).
