# Performance budgets and measurements (Stage 4 step 4.11)

| Budget                                             | Limit        | Measured (2026-11-29)                                               | Enforced by                      |
| -------------------------------------------------- | ------------ | ------------------------------------------------------------------- | -------------------------------- |
| Initial download (HTML, CSS, JS, worker, WASM)     | 260 KiB gzip | 198 KiB                                                             | `scripts/check-bundle.mjs` in CI |
| WASM engine                                        | 220 KiB gzip | 156 KiB                                                             | same                             |
| Three.js orbit view (lazy chunk)                   | 160 KiB gzip | 131 KiB                                                             | same                             |
| Largest initial JS chunk                           | 60 KiB gzip  | 36 KiB                                                              | same                             |
| Turn resolution (core, 4 players + 4 AI decisions) | < 200 ms     | ≈ 0.2 ms (100 games, ~16 000 turns in 3.3 s on one thread, release) | `docs/balance` sim runs          |
| Guest view per turn                                | < 256 KiB    | ≈ 33 KB JSON                                                        | `docs/ops/soak.md`               |
| Relay turn latency (50 rooms × 100 turns, local)   | –            | p50 124 ms, p99 172 ms                                              | `docs/ops/soak.md`               |

Note (2026-11-29): the initial-download rows above are older measurements; after the oblique map view `check:bundle` reports 229.3 KiB initial and 55.5 KiB for the largest initial chunk (budgets 260 and 60).

Not measured: frame time of the Canvas 2D map (top-down and the new oblique view) on a mid-range laptop (no real GPU/display in the cloud session; the renderer redraws every
frame with off-screen culling and has no chunk cache), Cloudflare CPU time and cost, and the WASM cold-start on slow phones.
The renderer decision (Canvas 2D vs everything on Three.js, `AGENTS.md` §8 open row) therefore stays open until those are measured.
