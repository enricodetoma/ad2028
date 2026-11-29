# Stage 5 plan — Open source launch & Mars bridge

## Status (2026-11-29)

**Done (as files and CI, not as a launch):** 5.1 contributor docs (`CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, issue and PR templates,
`docs/architecture.md`, `docs/translating.md`), 5.3 license tooling (`deny.toml` + `cargo-deny` job, `scripts/check-licenses.mjs`; no asset licenses to audit
because there are no third-party assets), 5.4 versioning ADR 0003, 5.5 partial (changelog, tag-triggered `release.yml`; no staging site, production still deploys
from `main`), 5.6 partial (`docs/ops/runbook.md`; no analytics, alerting or cost limits), 5.7 partial (static privacy and credits pages in en/it and footer links;
no landing page beyond the game itself), 5.9/5.11 as documents (`docs/extending.md`, `docs/phase-2-design.md`).
**Update:** 5.9/5.10 are done as a preview layer (`LayerId`, a deterministic Mars surface and colony in state, view and UI, `PlayerPhase::Phase2`, `Order::LaunchColonyShip`, `MarsArrived`); building on Mars (`Order::BuildMars`, six building kinds at ×1.5 cost, `MarsFootholdEstablished` goal, `RULES_VERSION` 6) is done too; a Mars-specific surface pass (`martianize`) and AI support exist; dust storms, a Mars climate and Mars-only resources are not.
**Not done:** 5.2 (the contribution workflow after going public is an owner decision; `CONTRIBUTING.md` documents the proposal and `AGENTS.md` §10 is unchanged),
5.8 launch (repository visibility, announcements, press kit are the owner's), 5.9 the actual layer/phase abstraction, 5.10 the Mars stub, 5.12 acceptance
(no `v1.0.0` tag, no verified production deploy, no relay load test on Cloudflare).

> Goal (from `AGENTS.md` §7): **public v1.0**. The repository is ready for outside contributors, the game is announced
> and stable on https://ad2028.com, and the engine has proven extension points for the Mars phase (Phase 2) without any
> Mars content being required for v1.0.
>
> Starts at roadmap month 9. Durations are ordering hints, not promises.

## 0. Where Stage 5 starts

Stages 1–4 are done: a tuned, polished Phase 1 game in `en` and `it`, single player and online, with tutorial, final
art/audio and hardening. The repository is MIT-licensed from day one (`LICENSE`); Stage 5 is about making it a healthy
public project and a stable service.

## 1. Tracks and ordering

```
Track A (project):     5.1 contributor docs ─► 5.2 workflow for outside contributions ─► 5.3 license & dependency audit
Track B (release):     5.4 versioning & compatibility policy ─► 5.5 release engineering ─► 5.6 operations
Track C (launch):      5.7 website & legal pages ─► 5.8 launch
Track D (Mars bridge): 5.9 layer & phase extension points ─► 5.10 Mars stub proving the seams ─► 5.11 Phase 2 design doc
Exit:                  5.12 v1.0 acceptance
```

---

## Track A — Project

### 5.1 Contributor documentation

- **Work:** `CONTRIBUTING.md` (setup, the §0 baseline, conventions from `AGENTS.md` §5, how to add a language, how to propose balance changes with sim evidence),
  `CODE_OF_CONDUCT.md`, `SECURITY.md` (private vulnerability reporting, scope: relay, save parsing, CSP), issue and PR templates, `docs/architecture.md`
  (a human-oriented version of `AGENTS.md` §2 with diagrams), `docs/translating.md` (from 4.12). README with screenshots and a "play now" link.

### 5.2 Workflow for outside contributions

- **Work:** the current rule "agents push directly to `main`, no PRs" (`AGENTS.md` §10, decision 2026-11-29) cannot apply to external contributors.
  Proposal for the owner: protect `main`, require CI to pass, accept contributions via pull requests from forks; maintainers may keep pushing directly.
  Labels (`good first issue`, `translation`, `balance`), a public roadmap (GitHub project or `docs/roadmap.md`), and Discussions for design ideas.
  Update `AGENTS.md` §5, §8 and §10 with whatever the owner decides.

### 5.3 License and dependency audit

- **Work:** `cargo deny` (licenses, advisories, duplicate crates) and an npm license check in CI; confirm every art/audio asset license from 4.8;
  `NOTICE`/third-party attributions in the built site (an "About / credits" page); trademark check of the name "A.D. 2028" (collision risk with _0 A.D._
  noted in `AGENTS.md` §1).

## Track B — Release

### 5.4 Versioning and compatibility policy

- **Work:** ADR defining the four versions and how they move together: game version (semver, shown in the UI), `RULES_VERSION` / `save_version`
  (bumped on any rules-table change; mismatched saves refused — decide whether v1.0 starts supporting **save migrations**, which `AGENTS.md` §4.4 postponed
  "until after v1.0"), `protocol_version` (host and guests must match; a deploy must not strand games in progress — e.g. keep the previous client available
  at a versioned path for N days), and `relay_protocol_version`.
- **Tests:** compatibility matrix tests for save and protocol versions.

### 5.5 Release engineering

- **Work:** `CHANGELOG.md` generated from Conventional Commits, tagged releases (`v1.0.0`), GitHub Releases with build artefacts, a **staging** site
  (e.g. `staging.ad2028.com`) deployed from `main` and production deployed from tags (this changes the current "every push to `main` deploys" behaviour —
  owner decision), documented rollback (`wrangler rollback` for site and relay) in `docs/deploy.md`.

### 5.6 Operations

- **Work:** cookie-free analytics (Cloudflare Web Analytics) if the owner wants traffic numbers; relay dashboards (connections, rooms, DO CPU, errors) and
  alerting thresholds; Cloudflare usage and cost limits with a plan for traffic spikes at launch; abuse response (room takedown by code, rate-limit tuning);
  a runbook in `docs/ops/runbook.md`.

## Track C — Launch

### 5.7 Website and legal pages

- **Work:** landing page (pitch, screenshots, trailer GIF, play button, GitHub link) in `en` and `it` through the same locale system; privacy notice
  (what the relay stores: room membership, hashed tokens, encrypted cloud saves, retention; no accounts, no tracking cookies); credits page; SEO basics
  (title/meta per language, `hreflang`, Open Graph image) using the full "A.D. 2028" name.

### 5.8 Launch

- **Work:** make the repository public (if it is not yet), announce (itch.io page linking to the site, relevant communities, Italian and English channels),
  a short press kit (`docs/press/`), and a triage rota for the first weeks of issues. Freeze rules changes for two weeks after launch except fixes.

## Track D — Mars bridge (`AGENTS.md` §9)

### 5.9 Layer and phase extension points

- **Goal:** Mars can be added as content, not as an engine rewrite.
- **Work:** review and, where needed, generalise: maps as layers with ids (`LayerId::{Moon, Orbit, Mars}`) behind a common layer/map trait so a new map
  generator plugs in; `PlayerPhase::Phase2` transition driven by the `MartianPioneer` unlock flag and generic `Goal` objects; resources, buildings and units
  keyed by enums with per-layer availability in `data/`; `PlayerView` and the wire protocol able to carry several surface layers; the client's `MapRenderer`
  able to host a second hex surface. Write the extension guide `docs/extending.md` ("how to add a layer, a goal, a building").
- **Tests:** existing golden hashes unchanged by the refactor (or updated deliberately and explained).

### 5.10 Mars stub proving the seams

- **Work:** behind a cargo feature / dev flag (not shipped in v1.0 UI): a minimal Mars layer with a trivial generator, one building and one dummy goal,
  reached through the real phase transition. Its only purpose is to show that adding a layer touches `data/`, the new generator and locale files,
  and **not** the turn pipeline.
- **Tests:** a scripted game reaches `Phase2` and builds on the stub layer; a diff-size check in review (engine files untouched).

### 5.11 Phase 2 design document

- **Work:** `docs/phase-2-design.md`: Mars fiction and goals, transit from the cislunar shipyard, how laggards in Phase 1 interact with Mars pioneers,
  climate meter in Phase 2, new superpower perks, and a draft roadmap for post-v1.0 stages. This is the input for the next planning cycle.

## Exit

### 5.12 v1.0 acceptance (definition of done)

- [ ] Repository public with contributor docs, templates, security policy and passing license/dependency audits.
- [ ] Version/compatibility ADR in force; tagged `v1.0.0` release with changelog; staging and production deploys and rollback documented and tried once.
- [ ] Landing, privacy and credits pages live in `en` and `it`.
- [ ] Monitoring and runbook in place; relay limits tested at launch load.
- [ ] Mars stub reaches `Phase2` through the generic engine; `docs/extending.md` and `docs/phase-2-design.md` written.
- [ ] `AGENTS.md` updated: status "v1.0", workflow rules for contributors, decisions log.

## Open design questions

| #   | Question                                                   | Proposal                                                         |
| --- | ---------------------------------------------------------- | ---------------------------------------------------------------- |
| 1   | Contribution workflow after going public                   | protected `main` + PRs from forks; maintainers may push directly |
| 2   | Deploy on every `main` push vs on tags                     | staging on `main`, production on tags                            |
| 3   | Save migrations from v1.0                                  | yes for saves within the same major version                      |
| 4   | Keep previous client version for games in progress         | yes, versioned path for 14 days                                  |
| 5   | Community modding (data files instead of Rust consts)      | still no; revisit after v1.0 (`AGENTS.md` §8)                    |
| 6   | Distribution beyond the website (itch.io, desktop wrapper) | itch.io page linking to the site; no desktop wrapper for v1.0    |
