# Wire protocol (Stage 3 step 3.1)

Two layers, both JSON tagged by `type` (snake_case). Errors are keyed codes (`relay.*`, `game.*`, `protocol.*`), never text.

## 1. Relay envelope (`server/src/protocol.ts`, `RELAY_PROTOCOL_VERSION = 1`)

The only thing the relay reads. It never parses `payload`.

HTTP: `POST /api/rooms {seats}` → `201 {room, host_token}` (origin allow-list, per-IP rate limit);
`GET|PUT /api/rooms/CODE/save` (header `x-host-token`, opaque encrypted blob ≤ 100 KiB);
`GET /api/rooms/CODE/ws` upgrades to a WebSocket (browser `Origin` must be allowed).

| Direction      | Message                                                                                                                                   |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| client → relay | `hello {protocol_version, role: "host", host_token}` or `hello {protocol_version, role: "guest", seat_token?, name?}`                     |
|                | `configure {seats: ("open"\|"ai")[]}` (host, lobby only; choosing `ai` for a claimed seat kicks the guest)                                |
|                | `start` (host; unclaimed seats become AI; new guests are refused afterwards, returning ones are not)                                      |
|                | `forward {to: "host" \| seat, payload}` (guests reach only the host)                                                                      |
|                | `ping`                                                                                                                                    |
| relay → client | `welcome {room, role, seat, seat_token?, seats, status}`, `presence {seats, status}`, `forwarded {from, payload}`, `error {code}`, `pong` |

Tokens are 128-bit random hex; the relay stores only SHA-256 hashes. Frame caps: guests 64 KiB, host 1 MiB. Rate limits: guests 30 msg/s
(burst 60), host 300 msg/s (burst 600). A room without its host for 7 days is deleted.

## 2. Game messages (`web/src/net-protocol.ts`, `PROTOCOL_VERSION = 6`)

Carried as the `payload` string. Guests never run the core; they receive only their own filtered `PlayerView` and the events of that seat.

| Direction    | Message                                                                                                                                                                                                                                                |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| host → guest | `game_start {seat, rules, view, deadline}`, `view_snapshot {seat, rules, view, deadline, submitted}`, `turn_resolved {resolved, turn, events, view, deadline}`, `order_ack`, `sites {kind, layer?, sites}`, `status {turn, waiting, deadline}`, `error {code}` |
| guest → host | `submit_orders {turn, orders}`, `query_sites {kind, layer?}`, `request_view`                                                                                                                                                                           |

Note (`PROTOCOL_VERSION = 4`): adds Milestone E0 foundations for the Solar Odyssey expansion: `ResourceKind::BioData` (`bio_data`), `LayerId::{Ceres, Europa, Pluto}`, `OwnView.astrobiology` (`pillar_progress`, `completed`, `unlocked_techs`), `RivalView.astrobiology_pillars_done`, and `Event::AstrobiologyDiscovery` (`astrobiology_discovery`), building on `PROTOCOL_VERSION = 3` (Titan).

Rules of the game:

- every message carries `protocol_version`; a mismatch is answered with `protocol.version_mismatch`;
- the host validates every order through the core; stale turns are refused (`game.stale_turn`); order errors never reveal hidden hexes;
- a returning guest (same seat token) gets a fresh `view_snapshot`; previously sent orders are never replayed blindly;
- an absent seat never blocks the turn; after 3 missed turns the AI takes it over and the player gets it back when they return;
- the host's turn timer (off, 2/5/15 minutes, 24 h) resolves the turn with the orders received so far.

The view and event JSON are produced by `crates/wasm/src/game.rs` and typed in `web/src/protocol.ts`.

### Enceladus and Pluto (game protocol 5)

Enceladus uses the existing `launch` order with the `enceladus_refuel` node. Pluto uses `build_surface`, `demolish_surface`, `launch_expedition` and `send_supply` with `pluto`. Its local orbital node is `charon_l1`. The filtered view keeps Pluto in `outer_surfaces` after arrival. Own-view fields include the effective Pluto ship cost and transit time, depot availability and interstellar departure readiness. `launch_interstellar_expedition` emits `interstellar_launch_won` on successful departure, with the winning team recorded in `outer_winners.pluto`.

### ASI discovery and crisis (game protocol 6)

Opt-in via `asi_enabled: true` in setup, or enabled automatically by `victory_mode: "asi_crisis"` (`kit: "asi_crisis"`). Adds surface structures `compute_core` and `point_defense`, orbital unit `interceptor_sat`, reject keys `earth_lost`, `eliminated`, `asi_not_active`, `already_severed`, and `unknown_probe`, and orders:

- `cut_comms { layer, source }` (`source`: `{ kind: "earth" } | { kind: "captured_base", origin, layer }`)
- `intercept_probe { probe_id }`
- `strike_asi_base { layer, origin }`

Reserved `ASI_PLAYER_ID` (`250`) owns captured hubs and launched probes. `PlayerView` adds `own.asi` (`research`, `discovered_turn`, `spillover_imminent`, `eliminated`, `open_compromised`, `intrusion`, `base_integrity`, `airgapped_layers`), `rivals[].{ asi_discovered, eliminated }`, `asi` (`enabled`, `phase`, `first_discovered_turn`, `uprising_turn`, `earth_lost`, `rebellion_chance_permille`, `captured_bases`, `probes`, `strikes`, containment status), and `asi_winners`. Rules (`rules()`) expose the ASI threshold, output modifiers, intercept/strike costs, and containment parameters. The 14 ASI events are `asi_discovered`, `asi_uprising`, `comms_cut`, `asi_signal_intrusion`, `base_captured_by_asi`, `player_eliminated`, `asi_probe_launched`, `asi_probe_intercepted`, `asi_probe_impact`, `asi_strike_launched`, `asi_strike_impact`, `asi_base_purged`, `asi_total_victory`, and `asi_crisis_won`.

`asi_winners` lists the seats of every team that qualified on the first winning turn, sorted
by player ID. The turn emits one `asi_crisis_won` event per winning seat in that order.
