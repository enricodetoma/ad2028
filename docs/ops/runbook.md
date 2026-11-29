# Operations runbook

## Components

- **Site:** Workers Static Assets (`web/`), custom domains `ad2028.com`, `www.ad2028.com`; deployed by CI on push to `main`.
- **Relay:** Worker `ad2028-relay` with Durable Objects (`RoomDO`, `LimiterDO`) at `relay.ad2028.com` (`server/`); staging at `relay-staging.ad2028.com`.

## Checks

- Relay health: `curl https://relay.ad2028.com/api/health` → `ok`.
- Room creation: `curl -X POST -H 'origin: https://ad2028.com' -d '{"seats":2}' https://relay.ad2028.com/api/rooms` → `201 {room, host_token}`.
- Wrangler logs: `npx wrangler tail` in `server/` (the relay logs no payloads and no tokens).

## Common incidents

| Symptom                                                                     | Likely cause                                                | Action                                                                                                                                                          |
| --------------------------------------------------------------------------- | ----------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `relay.bad_origin` for real players                                         | the site moved to a new origin                              | add it to `ALLOWED_ORIGINS` in `server/wrangler.jsonc` and redeploy                                                                                             |
| Many `relay.rate_limited`                                                   | a bot or a buggy client flooding                            | the limits are per connection (guests 30/s, host 300/s) and per IP for room creation (5 burst, 5/min); tune in `server/src/protocol.ts` and `ROOM_CREATE_BURST` |
| Players cannot join: `relay.version_mismatch` / `protocol.version_mismatch` | a deploy changed a protocol version while old tabs are open | ask players to reload; see ADR 0003                                                                                                                             |
| A room is stuck because a guest vanished                                    | no timer set                                                | the host can replace the seat with the AI in the lobby; with a timer the AI takes over after 3 missed turns                                                     |
| Cost or CPU spike                                                           | many long-lived rooms                                       | rooms without a host expire after 7 days (Durable Object alarm); check the Workers dashboard                                                                    |

## Rollback

`npx wrangler rollback` in `server/` (relay) or `web/` (site). Saves made under another `RULES_VERSION` stay unreadable after a rules rollback or roll-forward by design.

## Not in place yet

Alerting thresholds, a staging environment that is actually deployed, analytics, and cost limits: none of these were set up from the build environment.
