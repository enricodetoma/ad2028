# Performance budgets and measurements (Stage 4 step 4.11)

| Budget                                             | Limit        | Measured (2026-12-02, Phase 3)                                      | Enforced by                      |
| -------------------------------------------------- | ------------ | ------------------------------------------------------------------- | -------------------------------- |
| Initial download (HTML, CSS, JS, worker, WASM)     | 310 KiB gzip | 290.4 KiB (excl. opt-in terrain atlases and lazy orbit chunk)       | `scripts/check-bundle.mjs` in CI |
| WASM engine                                        | 220 KiB gzip | 207.3 KiB                                                           | same                             |
| Three.js orbit view (lazy chunk + globe atlases)   | 160 KiB gzip | 145.6 KiB                                                           | same                             |
| Mars terrain atlas (opt-in lazy WebP)              | 25 KiB gzip  | 12.0 KiB                                                            | same                             |
| Titan terrain atlas (opt-in lazy WebP)             | 25 KiB gzip  | 19.9 KiB                                                            | same                             |
| Largest initial JS chunk                           | 60 KiB gzip  | 43.7 KiB (split locales + scenarios chunks in `vite.config.ts`)     | same                             |
| Turn resolution (core, 4 players + 4 AI decisions) | < 200 ms     | ≈ 0.2 ms (100 games, ~16 000 turns in 3.3 s on one thread, release) | `docs/balance` sim runs          |
| Guest view per turn                                | < 256 KiB    | ≈ 33 KB JSON                                                        | `docs/ops/soak.md`               |
| Relay turn latency (50 rooms × 100 turns, local)   | –            | p50 124 ms, p99 172 ms                                              | `docs/ops/soak.md`               |

Note (2026-12-02): `initialGzipKiB` was raised from 280 KiB (Phase 2) to 310 KiB to accommodate the Phase 3 WASM engine (Moon + Mars + Titan) and bilingual locales while keeping the orbit chunk and terrain atlases lazy-loaded.

Not measured: frame time of the Canvas 2D map (top-down and the new oblique view) on a mid-range laptop (no real GPU/display in the cloud session; the renderer redraws every
frame with off-screen culling and has no chunk cache), Cloudflare CPU time and cost, and the WASM cold-start on slow phones.
The renderer decision (Canvas 2D vs everything on Three.js, `AGENTS.md` §8 open row) therefore stays open until those are measured.
