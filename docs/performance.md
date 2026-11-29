# Performance budgets and measurements (Stage 4 step 4.11)

| Budget                                             | Limit        | Measured (2026-11-29)                                               | Enforced by                      |
| -------------------------------------------------- | ------------ | ------------------------------------------------------------------- | -------------------------------- |
| Initial download (HTML, CSS, JS, worker, WASM)     | 280 KiB gzip | 261.2 KiB (excl. opt-in terrain atlases)                            | `scripts/check-bundle.mjs` in CI |
| WASM engine                                        | 220 KiB gzip | 185.6 KiB                                                           | same                             |
| Three.js orbit view (lazy chunk)                   | 160 KiB gzip | 139.3 KiB                                                           | same                             |
| Mars terrain atlas (opt-in lazy WebP)              | 25 KiB gzip  | 12.0 KiB                                                            | same                             |
| Largest initial JS chunk                           | 60 KiB gzip  | 40.2 KiB (split locales + scenarios chunks in `vite.config.ts`)     | same                             |
| Turn resolution (core, 4 players + 4 AI decisions) | < 200 ms     | ≈ 0.2 ms (100 games, ~16 000 turns in 3.3 s on one thread, release) | `docs/balance` sim runs          |
| Guest view per turn                                | < 256 KiB    | ≈ 33 KB JSON                                                        | `docs/ops/soak.md`               |
| Relay turn latency (50 rooms × 100 turns, local)   | –            | p50 124 ms, p99 172 ms                                              | `docs/ops/soak.md`               |

Note (2026-11-29): the initial-download rows above are older measurements; after the oblique map view `check:bundle` reports 229.3 KiB initial and 55.5 KiB for the largest initial chunk (budgets 260 and 60).

Not measured: frame time of the Canvas 2D map (top-down and the new oblique view) on a mid-range laptop (no real GPU/display in the cloud session; the renderer redraws every
frame with off-screen culling and has no chunk cache), Cloudflare CPU time and cost, and the WASM cold-start on slow phones.
The renderer decision (Canvas 2D vs everything on Three.js, `AGENTS.md` §8 open row) therefore stays open until those are measured.
