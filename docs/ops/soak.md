# Relay soak test (Stage 3 step 3.16)

`web/src/soak.test.ts` plays full rooms against a running relay: every room is a real host (WASM engine + `HostCoordinator`) with two
guest bots; each turn all three submit empty orders and the AI plays the rest. Scale it with `SOAK_ROOMS` and `SOAK_TURNS`:

```bash
cd server && npx wrangler dev --port 8787 --local &       # or a staging relay
cd web && RELAY_URL=http://localhost:8787 SOAK_ROOMS=50 SOAK_TURNS=100 npx vitest run src/soak --reporter=verbose
```

## Result (2026-11-29, local `wrangler dev` on workerd, one machine running relay, engines and bots)

| Rooms × turns           | Wall time | Turn latency p50 / p90 / p99 / max | Traffic per room per turn                     | Largest frame |
| ----------------------- | --------- | ---------------------------------- | --------------------------------------------- | ------------- |
| 50 × 100 (3 seats each) | 13.5 s    | 124 / 151 / 172 / 248 ms           | 103 KB (sent + received by all three clients) | 33 KB         |

Notes and limits:

- Latency includes the engine resolving the turn and building every seat's view, all on the single Node process that also runs the bots, so it
  overstates what a real host browser plus a real network would show. It says nothing about Cloudflare CPU time or cost: **that has not been
  measured** (no staging deployment from a cloud session).
- The soak found and fixed two real problems: the host sent a status message to every guest after every submission (O(players²) per turn,
  now coalesced to at most one per 250 ms) and the relay's guest-sized rate limit throttled the host (it now has its own, larger bucket).
- A view is ~33 KB of JSON (the tile array dominates); the budget in the plan is 256 KiB per turn.
