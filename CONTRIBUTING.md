# Contributing to A.D. 2028

Thanks for helping. Read [`AGENTS.md`](AGENTS.md) first: it holds the architecture, the hard rules and the current state.

## Setup
```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
cd web && npm ci && npm run build:wasm && cd ..
cd server && npm ci && cp .dev.vars.example .dev.vars && cd ..
cd tests/e2e && npm ci && npx playwright install chromium && cd ../..
```

## The baseline (everything must pass before you push)
```bash
scripts/check-no-float.sh && cargo fmt --all --check \
  && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cd web && npm run check:locales && npm run lint && npm run typecheck && npm test && npm run build && npm run check:bundle
cd ../server && npm run typecheck && npm run lint && npm test
cd ../tests/e2e && npx playwright test --trace off      # starts the preview server and a local relay
```
Relay integration tests: run `npx wrangler dev --port 8787 --local` in `server/`, then `RELAY_URL=http://localhost:8787 npx vitest run`.

## Rules that are easy to break
* **Core determinism:** integer math only, one seeded PRNG, no `HashMap` iteration that affects results, no text. `scripts/check-no-float.sh` and clippy enforce part of it.
* **Every user-visible string goes through `locales/`** and must exist in `en.json` *and* `it.json` (see [`docs/translating.md`](docs/translating.md)).
* **Rule changes** edit the tables in `crates/core/src/data/`, update the golden hashes **deliberately** (say so in the commit message), bump `RULES_VERSION`
  when saves can no longer be replayed, and refresh `docs/balance/baseline.json` (`cargo run -p ad2028-sim --release -- --games 300 --players 4 --seed 7000 --jobs auto --write-baseline docs/balance/baseline.json`) with a reason.
* **The relay holds no game logic**, and guests never run the core: hosts validate every order and send each seat only its own view.
* New dependencies need a reason in the commit message; the core has none.
* Commits follow Conventional Commits; one logical change per commit, with its tests.

## Workflow
Changes reach `main` through pull requests (every merge that passes CI deploys the site). **External contributors should open a pull request from a fork**;
CI must be green. Good first issues: translations, tutorial text, accessibility fixes, balance experiments with simulator evidence.

## Proposing balance changes
Include the simulator output before and after (`ad2028-sim`, at least 300 games and the player counts you care about), explain the reasoning, and keep the diff to
the tables. Numbers are tuned against our AI, so changes backed by human playtests are especially welcome.

## Reporting security problems
See [`SECURITY.md`](SECURITY.md); please do not open public issues for vulnerabilities.
