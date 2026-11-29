# ADR 0003 — Versioning and compatibility

Status: accepted (2026-11-29, Stage 5 step 5.4).

Four numbers move independently; each is checked where it matters.

| Version                            | Where                                                 | Bumped when                                                                | Mismatch behaviour                                                                                     |
| ---------------------------------- | ----------------------------------------------------- | -------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| Game version (semver)              | `web/package.json`, release tags                      | any release                                                                | informational                                                                                          |
| `RULES_VERSION` / save version     | `crates/core/src/data/rules.rs`, first line of a save | any change to rules, tables, state layout, golden hashes or conflict rules | the save is refused (`save.version_mismatch`; a replay that no longer matches is `save.hash_mismatch`) |
| `PROTOCOL_VERSION` (game messages) | `web/src/protocol.ts`, crate `wasm`                   | any change to the JSON messages between host and guest                     | `protocol.version_mismatch`; the host refuses the guest                                                |
| `RELAY_PROTOCOL_VERSION`           | `server/src/protocol.ts`                              | any change to the relay envelope                                           | `relay.version_mismatch` and the socket closes                                                         |

Decisions:

- **No save migrations before v1.0** (as decided in `AGENTS.md` §4.4). From v1.0, saves within the same major version should keep loading; until the
  replay-based format has a migration story (re-simulating old rules), a rules change simply invalidates old saves. This is a real limitation, stated to players in the error message.
- **Games in progress and deploys:** a host and its guests must run the same `PROTOCOL_VERSION`. A deploy that bumps it breaks running rooms; the
  mitigation planned for v1.0 is keeping the previous client reachable at a versioned path for 14 days (not implemented yet).
- Releases are tagged `vX.Y.Z`; the changelog is `CHANGELOG.md`. Production deploys currently happen on every push to `main` (see `docs/deploy.md`);
  moving production to tags with a staging site is an owner decision recorded in `docs/stage-5-plan.md`.
