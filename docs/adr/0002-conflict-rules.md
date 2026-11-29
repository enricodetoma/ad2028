# ADR 0002 — Simultaneous conflict rules

Status: accepted (2026-11-29, Stage 3 step 3.11). Replaces the Stage 1 placeholder ("everyone bounces").

## Context

Orders resolve simultaneously. With human players the old rule (all contenders bounce, nobody pays) wastes everyone's turn
and rewards stalling. A contested hex or orbital slot needs a winner that does not depend on the order in which
messages arrived, is explainable to players, and keeps the game deterministic.

## Decision

- **Hex:** among the players who ordered a structure on the same hex, the one whose _nearest own structure_ is closest wins
  (territorial claim). Equal distance is decided by the game PRNG after sorting contenders by player id, so arrival order
  never matters. Losers get `LostContest` and pay nothing; everyone sees `HexContested`.
- **Orbital slots:** if requests for a node exceed its free slots, players with _fewer_ satellites at that node are served
  first (ties by PRNG) and slots are granted round-robin, one per player per round. The rest get `SlotsFull` and pay
  nothing; `SlotContested` is reported when several players asked.
- The PRNG is advanced only when a real tie occurs, so games without conflicts keep their golden hashes.
- Rejected orders never reveal hidden information: build range never exceeds vision, and slot occupancy is public.

## Alternatives considered

Sealed Credits bids (adds a UI and a second currency decision per order), pure random winner (feels arbitrary),
first submitter wins (breaks simultaneity and favours low latency).

## Consequences

Contested orders now usually succeed for one side, which slightly speeds up the AI games (see `docs/balance/`).
`RULES_VERSION` is bumped whenever these rules change.
