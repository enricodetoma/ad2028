# Stage 3 plan — Multiplayer & lobby

## Status (2026-11-29)

Steps 3.1–3.16 are implemented and 3.17 is verified against a real workerd relay by the integration and Playwright suites; the pieces that
need a real Cloudflare account are **not** verified. Deviations and gaps:

- the relay has a Node-independent `RoomCore` (unit tested) plus the Worker/Durable Object adapter; no Node dev server was needed because `wrangler dev` runs in CI;
- 3.5: a separate Worker, a `staging` environment and a `deploy-relay` CI job are configured; the relay was deployed by CI on 2026-11-29 (health check answers `ok`, no game played through it yet);
- 3.12/3.13: diplomacy (treaties, war, sabotage) and teams (shared vision, Credits gifts, shared Mars unlock) are in the core, wasm API and UI
  (diplomacy panel), the host assigns teams in the lobby and teammates can ping hexes for each other (host-relayed, one per second per seat);
- 3.15: the cloud save is an encrypted blob stored by the relay (key derived from the host token); there is no manual hand-off of a save to another host;
- 3.16: soak numbers in `docs/ops/soak.md` are local; Cloudflare CPU/cost not measured;
- AI diplomacy is limited to accepting proposals (`AiParams::accepts_treaties`); the AI never proposes or declares war.

> Goal (from `AGENTS.md` §7): people play the Phase 1 loop **online with simultaneous turns**: a host opens a room,
> shares an invite link, guests join from their browsers, and every turn is resolved by the host's core and delivered
> to each seat as its own filtered `PlayerView` + `VisibleEvent`s. Games survive disconnects and can be saved and resumed.
>
> Estimated 2 months (roadmap months 5–6). Durations are ordering hints, not promises.
> Every number below (caps, timeouts, sizes) is a **placeholder**.

## 0. Where Stage 3 starts

Stage 2 must be done (see `docs/stage-2-plan.md` §2.17): the full single-player loop, `PlayerView`/`VisibleEvent` (2.8),
the WASM API with the AI in a Web Worker (2.12), the UI loop (2.13) and IndexedDB saves (2.15).

**Hard prerequisite carried from Stage 2:** the UI of step 2.13 must render **only from `PlayerView`** and talk to the
game through a "session" interface (local core in single player). A guest has no core; if the single-player UI reads
`GameState` directly, Stage 3 starts by fixing that.

Architecture recap (`AGENTS.md` §2, §4.3, decision log 2026-11-28/29): host-authoritative; the relay (`server/`,
Cloudflare Worker + Durable Objects) holds **no game logic** and never parses game messages; guests are untrusted.

## 1. Tracks and ordering

```
Track A (protocol & relay):  3.1 protocol ─► 3.2 relay skeleton ─► 3.3 rooms, seats, tokens ─► 3.4 relay hardening ─► 3.5 relay deploy
Track B (game session):      3.6 session abstraction ─► 3.7 host loop ─► 3.8 guest client ─► 3.9 reconnection ─► 3.10 dropped seats & timers
Track C (rules for MP):      3.11 final conflict rules ─► 3.12 diplomacy ─► 3.13 co-op teams (lobby option)
Track D (UX & saves):        3.14 lobby UI ─► 3.15 multiplayer saves (local + cloud)
Track E (verification):      3.16 multi-browser e2e + soak ─► 3.17 acceptance
```

Rules for every step (from `AGENTS.md`): the relay never gains rules; every wire error is a **keyed code**, never text;
new locale keys in `en.json` **and** `it.json`; golden hashes updated deliberately; docs and `AGENTS.md` updated in the same change.

---

## Track A — Protocol and relay

### 3.1 Wire protocol specification

- **Goal:** one written, versioned protocol that host, guests and relay agree on.
- **Work:** ADR `docs/adr/NNNN-wire-protocol.md` and `docs/protocol.md`. Two layers:
  1. **Relay envelope** (the only thing the Worker reads): `hello`, `create_room`, `join_room`, `leave`, `forward { to: seat | host, payload }`,
     `presence`, `error { code }`. Small, fixed, versioned with `relay_protocol_version`.
  2. **Game messages** (opaque `payload` to the relay; JSON tagged by `type`, snake_case): `submit_orders { game_id, turn, orders }`, `set_ready`,
     `turn_resolved { turn, view, events }`, `view_snapshot` (on join/reconnect), `lobby_state`, `order_ack`, `error { code }`.
     Carry `protocol_version`; incompatible peers are rejected with `protocol.version_mismatch`.
- TypeScript types in one shared module (`web/src/protocol.ts`, reused by `server/`); a JSON schema or exhaustive type guards for every inbound message.
- **Tests:** every message type round-trips; unknown `type` and oversized messages are rejected with codes; version mismatch refused.
- **Decision needed:** whether game payloads are encrypted end-to-end host↔guest (keeps the relay blind, costs complexity). Proposal: not in Stage 3; payloads are already filtered per seat.

### 3.2 Relay skeleton (`server/`)

- **Goal:** a Worker + one Durable Object per room that forwards WebSocket messages.
- **Work:** `server/wrangler.jsonc`, `server/src/index.ts` (HTTP routing, upgrade to WebSocket, room-code → DO id), `RoomDO` using the
  **WebSocket Hibernation API** so idle rooms cost nothing. The DO stores only membership: room code, host connection, seat list, hashed seat tokens,
  timestamps. Local dev with `wrangler dev`; tests with `@cloudflare/vitest-pool-workers` (justify the dependency in the commit).
- **Tests:** create/join/forward/leave in-process; DO survives hibernation with membership intact; relay never inspects `payload`.

### 3.3 Rooms, seats and tokens

- **Goal:** the identity model, without accounts.
- **Work:** host creates a room and receives a **host token**; the host defines seats (`human_open`, `human_reserved`, `ai`). A guest claiming a seat receives a
  **seat token** (random 128-bit, stored hashed in the DO, kept by the guest in `localStorage` per game). Invite link `https://ad2028.com/#room=<code>`
  (code: short, unambiguous alphabet, high entropy enough to resist guessing with rate limits). Room lifecycle: `lobby → in_game → paused → closed`, with
  expiry for abandoned rooms (placeholder: 7 days without the host).
- **Tests:** a token opens only its own seat; reused/forged tokens refused; seat cannot be taken twice; expired rooms are cleaned up.

### 3.4 Relay hardening

- **Goal:** the relay is safe to expose publicly.
- **Work:** caps (placeholders): guest message ≤ 64 KiB, host message ≤ 1 MiB (views), ≤ 8 seats per room, rate limits per connection and per IP for
  room creation/joins; `Origin` check (`ad2028.com`, `www.ad2028.com`, localhost in dev); heartbeat/ping and idle timeouts; no logging of payloads;
  CSP `connect-src` in `web/public/_headers` extended to the relay origin.
- **Tests:** each cap and limit returns its keyed code; wrong origin refused; a flood from one connection does not affect another room.

### 3.5 Relay deploy

- **Goal:** the relay runs in production next to the site.
- **Work:** decide the origin (proposal: `relay.ad2028.com` as a separate Worker, so static-site deploys and relay deploys are independent);
  CI job `deploy-relay` on push to `main` (same secrets as `docs/deploy.md`, token permissions extended to Durable Objects); a **staging** environment
  (`wrangler` env) used by e2e before production. Update `docs/deploy.md`.
- **Tests:** CI smoke test against staging (create room, join, forward, close).

## Track B — Game session

### 3.6 Session abstraction in the client

- **Goal:** the UI does not know whether the game is local or online.
- **Work:** `GameSession` interface in `web/src/session/`: `view()`, `draftOrders()`, `submit()`, `setReady()`, `onTurnResolved()`, `onPresence()`.
  Implementations: `LocalSession` (single player: core + AI workers in this tab), `HostSession` (core + AI here, plus relay), `GuestSession` (relay only, no core).
- **Tests:** the single-player Playwright flow from 2.13 passes unchanged on `LocalSession`.

### 3.7 Host loop

- **Goal:** the host tab is the authority for one game.
- **Work:** the host collects `submit_orders` per seat (latest submission per turn wins until `ready`), AI seats are filled by the AI worker, and when every
  seat is ready (or the timer expires, 3.10) it calls `resolve_turn`, then sends each seat **only its own** `PlayerView` + `VisibleEvent`s. The host validates
  every order through the core (ownership, cost, range, phase); rejections go back as keyed `OrderRejected` reasons that never reveal hidden entities (§4.3).
  Submissions carry `game_id` + `turn`; stale or future turns are refused. Autosave after every resolved turn (IndexedDB, 2.15).
- **Tests:** a guest cannot submit for another seat; stale submits refused; views per seat match `PlayerView` from the core byte for byte; host-side golden: a
  scripted 3-seat online game produces the same `state_hash` as the same orders resolved locally.

### 3.8 Guest client

- **Goal:** a guest plays from views only.
- **Work:** `GuestSession` renders the received `PlayerView`, drafts orders locally, shows other seats' ready state, and keeps **unsent edits only for the same
  game and turn** (`localStorage`, discarded on a new turn). Client-side checks are hints only; the host decides.
- **Tests:** guest bundle path never loads the core's game loop (it may still load WASM for map rendering helpers if needed — decide and document);
  unsent edits restored after a reload in the same turn and dropped after a turn change.

### 3.9 Reconnection

- **Goal:** closing a tab or losing Wi-Fi does not end the game.
- **Work:** guest: `join_room` with its seat token ⇒ the host sends a fresh `view_snapshot`; previously sent orders are **never replayed blindly**. Host: on reload it
  loads the autosave, re-opens the room with the host token, and guests in `paused` state resume. Exponential backoff with jitter on the client; presence
  shown in the UI.
- **Decision needed:** **host migration**. Proposal: none in Stage 3 (guests hold no state); if the host is gone the game is `paused` until the host returns or
  exports the save to another player who resumes as host (manual hand-off, 3.15).
- **Tests:** kill and restore guest and host connections mid-turn in e2e; no duplicated orders; resumed state hash equals uninterrupted run.

### 3.10 Dropped seats and turn timers

- **Goal:** one absent player cannot block a room forever.
- **Work:** lobby options: turn timer (off / placeholder 2, 5, 15 min, or "async" 24 h), what happens to a seat that misses the deadline (`skip` = no orders,
  or `ai_takeover` after N missed turns, using the Stage 2 AI from the host). The host can kick a seat (it becomes AI or open). All choices are visible in
  the lobby and recorded in the save.
- **Tests:** timer expiry resolves the turn with the seats that submitted; AI takeover is deterministic; a returning player regains the seat.

## Track C — Rules that multiplayer exposes

### 3.11 Final simultaneous-conflict rules

- **Goal:** replace the Stage 1 placeholder ("everyone on the contested hex/slot bounces") with rules that feel fair between humans.
- **Work:** write the rules in an ADR first, then implement in `turn.rs`. Candidates: keep bounce (simple, punishes both); **tie-break by a sealed bid** of
  Credits/Influence; priority to the player with an adjacent structure; or seeded random winner. Cover hexes, orbital slots (2.4), and same-turn goal completion.
  Document the canonical order again in the `turn.rs` module docs.
- **Tests:** one test per conflict shape (2 and 3 players, hex and slot, mixed with affordability failure); golden hashes updated deliberately.

### 3.12 Diplomacy (minimal)

- **Goal:** peace, war and alliance between teams (`AGENTS.md` §1), with no tech/resource trading.
- **Work:** `DiplomaticState` per team pair in `GameState`; orders `ProposeTreaty`, `AcceptTreaty`, `DeclareWar` resolved at a defined pipeline phase; what war
  enables in Phase 1 (proposal: contesting adjacent hexes, sabotage of a rival's L1 power network — open question 7 of Stage 2) and what peace forbids.
  Alliances share **nothing** (no goal progress). Diplomacy events are `VisibleEvent`s visible to the involved teams (and public if we decide so). AI support:
  basic accept/refuse policy in `crates/ai`.
- **Tests:** state transitions, simultaneous proposals in the same turn, war-only orders refused at peace, AI responds deterministically.

### 3.13 Co-op teams (lobby option)

- **Goal:** permanent lobby-chosen teams (e.g. 2 humans vs AI) as decided on 2026-11-29.
- **Work:** team assignment in the lobby (no mid-game changes), shared victory, Credits gifts between teammates, map pings, no tech/resource trade.
  Resolve the two `_open_` rows in `AGENTS.md` §8: Mars unlock under co-op (proposal: when **all** members complete the 4 goals) and shared vision/unit control.
- **Tests:** team victory evaluation, gifts conserve Credits, pings reach only teammates, views of teammates follow the chosen vision rule.

## Track D — Lobby and saves

### 3.14 Lobby UI

- **Goal:** create, invite, configure and start a game in a few clicks.
- **Work:** "Host game" (seats, AI difficulty, map seed/radius, timer, teams), copy invite link, seat claim with superpower choice, ready/start, chat-free presence
  list (text chat is **out of scope**: it brings moderation duties; map pings and emotes only). Optional public room list (decide: proposal no, invite links only).
  All text through i18n keys, keyboard navigable.
- **Tests:** Playwright: host + 2 guests reach turn 1; every lobby error shows a localized message from its code.

### 3.15 Multiplayer saves (local and cloud)

- **Goal:** "local/cloud saves" from the roadmap.
- **Work:** local: the host autosaves every turn (IndexedDB, `save_version`), can export/import a save file, and can hand off a save to another player
  who becomes host (seat tokens are re-issued). Cloud: a host-encrypted save blob (key derived from the host token, never sent) stored by the relay in
  Durable Object storage or R2 with a size cap and retention (placeholder: 30 days), so the relay stays blind and gains no rules.
- **Decision needed:** accounts. Proposal: no accounts in Stage 3; tokens + exportable saves only. Revisit for Stage 5.
- **Tests:** cloud save round-trip; tampered blob refused; save from an older `RULES_VERSION` refused with a keyed error.

## Track E — Verification

### 3.16 Multi-browser e2e and soak

- **Work:** Playwright with several browser contexts against `wrangler dev` (local) and staging (CI): full game for a few turns, reconnection, timer, AI takeover.
  A headless **bot guest** (Node script driving the protocol with AI orders) for soak tests: 50 rooms × 100 turns against staging, measuring message sizes,
  latency, DO CPU time and costs.
- **Tests:** green in CI (local relay); soak results recorded in `docs/balance/` or `docs/ops/` with the numbers.

### 3.17 Stage 3 acceptance (definition of done)

- [ ] Two to eight seats (humans + AI) finish an online game started from an invite link on https://ad2028.com.
- [ ] Guests never receive another seat's view or hidden events (tested); order errors leak nothing.
- [ ] Guest and host reconnect mid-turn without duplicated orders; resumed state hash matches.
- [ ] Turn timers and AI takeover work; a room cannot be blocked forever.
- [ ] Conflict rules and diplomacy documented in ADRs and covered by tests.
- [ ] Relay: caps, rate limits and origin checks tested; staging + production deploys from CI; `docs/deploy.md` updated.
- [ ] `en` and `it` complete; `AGENTS.md` status, layout (§3), commands (§6) and decisions (§8) updated.

## Open design questions

| #   | Question                                      | Proposal                                                       |
| --- | --------------------------------------------- | -------------------------------------------------------------- |
| 1   | End-to-end encryption of game payloads        | no in Stage 3; revisit at launch                               |
| 2   | Host migration                                | no; paused game + manual save hand-off                         |
| 3   | Final conflict rule for contested hexes/slots | ADR in 3.11; leaning to sealed Credits bid with bounce on ties |
| 4   | What war allows in Phase 1                    | hex contest + sabotage of L1 power network; no unit combat yet |
| 5   | Accounts                                      | none; seat/host tokens + exportable saves                      |
| 6   | Public room list                              | no; invite links only                                          |
| 7   | Text chat                                     | out of scope (moderation); pings/emotes only                   |
| 8   | Relay origin                                  | `relay.ad2028.com`, separate Worker                            |
