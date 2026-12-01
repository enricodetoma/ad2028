# Reinforcement-learning balance probe — plan

## Status (2026-12-01)

**Planned, nothing implemented.** This document is a proposal until the owner confirms it. Owner answers already given:
goal is **balance testing** (not a stronger in-game opponent), **CPU only**, scope **Phase 1, 2 players**, and a separate `rl/`
folder with its own Python dependencies and an **optional** CI job.

## 1. Goal and non-goals

**Goal.** Find out how hard Phase 1 really is for a strong, adaptive player, and where the rules table can be exploited.
An RL agent is mainly an *exploit finder*: if it completes Phase 1 in 45 turns where the scripted AI needs 120, a rule or a
cost is probably wrong, and the fixed-strategy simulator (`crates/sim`) cannot show that.

What we want to learn:

1. Fastest realistic Phase 1 finish turn (the scripted AI's p50 is 138 for 2 players, `docs/balance/stage-2.md`).
2. Dominant or degenerate strategies (one build order, skipping a goal, abusing a perk).
3. Whether any goal is too cheap or too hard (turn at which each goal completes).
4. Superpower parity against an optimising agent, not only against the scripted AI.
5. Sensitivity: how much does changing one table entry (e.g. Mass Driver cost) move the agent's result.

Non-goals: a stronger opponent for players, human-like play, Phase 2, more than 2 players, diplomacy, sabotage, GPU training.
A strong RL result measures the speed ceiling, not perceived difficulty; human playtests (Stage 4.14) stay the authority for feel.

## 2. Hard constraints (`AGENTS.md` §4, §5, §10)

- `crates/core` is **not changed**: no rules change, no `RULES_VERSION` bump, no golden-hash update, no new dependency, no float.
- The environment is a *client* of the core and uses only `PlayerView` and `Order` (what a human seat sees). No hidden state.
- Everything in the repo is in English. Python lives only under `rl/`; Rust glue lives outside the Cargo workspace (see §3).
- Existing baselines (`cargo test --workspace`, clippy, web, relay, e2e) must not depend on `rl/`.

## 3. Repository layout (proposed)

```
/rl/
  pyproject.toml            Python deps (torch CPU, numpy, gymnasium, sb3-contrib or CleanRL-style PPO, maturin)
  README.md                 how to build the env, train, evaluate, reproduce a report
  ad2028_rl/                Python package: Gym wrapper, training and evaluation scripts, report writer
  crates/ad2028-rl-env/     Rust env crate (PyO3 + maturin); path-depends on ../../crates/core and ../../crates/ai
  configs/                  YAML training/eval configs (seed, opponent, superpower, reward weights)
  reports/                  committed summaries only (JSON/Markdown); no checkpoints or logs
/docs/balance/rl.md         findings once there are any
```

The Rust env crate is **excluded** from the root workspace (`exclude = ["rl/crates/ad2028-rl-env"]` in `Cargo.toml`) and has its
own `Cargo.lock`. Reasons: PyO3 needs a Python toolchain at build time, its macros need `unsafe` (the workspace forbids it; `crates/wasm`
already has an exemption), and `cargo test --workspace` plus the §0 baseline must stay fast and Python-free.

## 4. Environment design

### 4.1 Runtime

- The simulation, the opponent (`ad2028_ai::decide`) and observation encoding all run **in Rust**, one process per env, so Python only
  sees tensors. No JSON in the hot loop (the wasm JSON API is for the UI, not for training).
- Vectorised with multiprocessing (`N` envs per core group). CPU target: **≥ 5 000 agent steps/s per core** after warm-up
  (measure first; the core resolves a whole 2-player turn in milliseconds).
- Deterministic: same seed + same action list ⇒ same trajectory and final `state_hash`. Tested like the core.

### 4.2 Turn structure

The game has simultaneous turns with up to 32 orders per player (`MAX_ORDERS_PER_TURN`). The env turns one game turn into a sequence
of agent steps:

- each step the agent emits **one** order or `END_TURN`;
- accepted orders update a local *plan* (stock, occupied hexes, pending launches) the same way `Plan::spend` does in the AI, so later steps in
  the same turn see the cost already paid;
- on `END_TURN` (or after 32 orders) the env submits the batch together with the opponent's batch to `resolve_turn`.

This keeps the action space small. The rejected alternative is one multi-order vector per turn (combinatorial).

### 4.3 Action space (discrete, masked)

Flat discrete index decoded into `(order type, parameter)`:

| Order | Parameter | Count (radius-R map) |
|---|---|---|
| `Build(kind, hex)` | 11 lunar kinds × every hex of the map | ~11 × hexes |
| `Launch(kind, node)` | `SolarShade`/`RelayPower`/`ShipyardModule` × `L1`/`LunarOrbit`/`L2` | a handful |
| `RequestCargo`, `Demolish(hex)`, `END_TURN` | — | few |

Phase 1 only: no Mars orders, no treaties, no sabotage, no gifts. (`BuildMars`, `LaunchColonyShip`, etc. are masked off permanently.)

**Action masking is mandatory.** The mask is built from the same predicates the core uses: affordability (including superpower perks),
`BUILD_MAX_RANGE` from an owned structure, `buildings::allowed_on(kind, tile)`, occupancy, Factory required to launch, launch capacity
(`LAUNCHPAD_CAPACITY`, `MASS_DRIVER_CAPACITY`), orbital slots, cargo pending cap. Masks come from `valid_sites`-style helpers in the env
crate; if the core lacks a needed public predicate, add a read-only helper in the env crate that calls existing core items, not a core change.
Test: every unmasked action must be accepted by `resolve_turn` (no `OrderRejected`) in randomised play.

### 4.4 Observation

Built only from `PlayerView`:

- **Scalars (normalised):** turn, 8 stock values, last net of the 4 life-support resources, anomaly, disaster level, climate penalty, shade, quota, shadow share, `closed_loop_streak`, `shield_streak`, goal-done flags, cargo pending, launch capacity left this turn.
- **Structure counts:** per kind, split operational / under construction.
- **Satellites:** own count per node, free slots per node, shade currently active.
- **Opponent (public only):** their goal flags and satellite count.
- **Map tensor** (fixed radius for the first runs): channels for terrain, light, deposit kind, visible/explored, own structure kind, rival structure kind, own build-range mask.

Network: small MLP for scalars + 3-layer conv over the hex tensor (axial grid padded to a square). CPU-friendly, ~1M parameters.

### 4.5 Reward

Configured in YAML so variants can be compared; the baseline set:

- terminal: `+R_done` on Phase 1 completion, scaled by earliness (`R_done × (1 + (T_max − turn) / T_max)`); `0` if the turn cap hits;
- per goal: `+r_goal` the first time each of the four goals completes;
- per turn: small negative time cost;
- optional shaping (off in the headline runs, used only to get learning started): minerals accumulated, active shade satellites,
  life-support streak progress. Shaping weights are decayed to 0 over training so the final policy optimises the true objective.

Two reward modes are compared: **absolute** (finish as early as possible) and **relative** (finish before the opponent).

### 4.6 Opponent and curriculum

- Seat 0 = agent, seat 1 = scripted AI (`AiParams::{easy, normal, hard}`), same superpower for both in the baseline (USA vs USA is not
  required; choose a fixed pair per config).
- Curriculum: train against `easy`, then `normal`, then a mix including `hard`.
- Later (optional): self-play against a pool of past agent checkpoints.
- Map: seeds sampled from a fixed range; a held-out seed range is used only for evaluation.
- `MapGenError::NoValidStarts` must be handled (resample the seed, count occurrences).

## 5. Algorithm and tooling (CPU)

- PPO with action masking (`sb3-contrib` MaskablePPO first; a small CleanRL-style PPO if throughput or flexibility demands it).
- Torch CPU only; `torch.set_num_threads` per worker; env workers use the remaining cores.
- Rollouts: 128–256 steps × many envs; a few hundred million steps is the realistic ceiling on CPU, so the observation and the network
  stay small and the first target is a decent policy, not a perfect one.
- Reproducibility: seeds in config, library versions pinned (`uv.lock` or `requirements.lock`), every run writes a config + git commit hash.

## 6. Work plan and acceptance criteria

| Step | Deliverable | Acceptance |
|---|---|---|
| RL.0 | This plan confirmed; decision row in `AGENTS.md` §8 | Owner OK |
| RL.1 | `rl/` skeleton, `ad2028-rl-env` crate with `reset/step/obs/mask`, Gymnasium wrapper | Random masked agent finishes 1 000 episodes with 0 rejected orders; same seed ⇒ same `state_hash`; throughput number recorded |
| RL.2 | Scripted-policy parity check: re-implement the AI's policy through the action interface for a few seeds | Agent-interface replay of `decide` reproduces the AI's finish turn (within the order-batching difference); proves the env does not lose information or actions |
| RL.3 | PPO vs `easy`, Phase 1, 2 players | Win rate vs `easy` ≥ 90 % on held-out seeds; learning curve committed |
| RL.4 | PPO vs `normal`, then `hard` | Win rate vs `normal` ≥ 70 %; report finish-turn distribution next to the scripted baseline |
| RL.5 | Analysis report (`docs/balance/rl.md`): min finish turn, build-order and order-type frequencies, goal timings, suspected exploits | Each finding says *evidence* (seeds, counts) and *proposed table change*, if any |
| RL.6 | Superpower sweep (5 superpowers × a few seeds), fixed agent budget | Mean finish turn per superpower with confidence intervals; compared with the scripted-AI parity table |
| RL.7 | Sensitivity runs (e.g. Mass Driver cost ±25 %, Shipyard cost, shade per satellite) | For each change: Δ median finish turn of a re-trained agent; ranked by effect |
| RL.8 | Optional CI job (see §7) and a README with reproduction commands | Job runs manually and on a schedule; never required for merging |

Any rule or table change that the findings motivate is a **separate PR** that follows `AGENTS.md` (sim baseline refresh, golden hash,
`RULES_VERSION` bump, commit message explaining why). This plan itself changes none.

## 7. Optional CI job

- A new workflow `.github/workflows/rl.yml`, triggered by `workflow_dispatch` and a weekly schedule, plus path filter on `rl/**`
  (it does **not** run on every push and is **not** a required check).
- Steps: set up Rust and Python, `maturin develop` for the env crate, run the fast tests (determinism, mask/rejection test, a 2-minute smoke
  training that must beat a random agent), upload the report as an artifact.
- Full training is **not** in CI; it runs locally and only the summary (`rl/reports/*.json`, `docs/balance/rl.md`) is committed.

## 8. How to read results

Per evaluation: ≥ 200 held-out games (seeds not used in training), with confidence intervals. Always report next to the scripted AI on the
same seeds:

- finish turn p10 / p50 / p90 and the minimum;
- turn at which each of the four goals completes;
- order-type and structure-type frequencies, number of satellites launched, cargo requests;
- shortages, anomaly peak, disaster level reached;
- win rate against each scripted difficulty.

Interpretation rules:

- A big gap between agent and scripted AI is a *lead*, not a verdict: first check whether the agent found a legitimate better plan or a rule hole.
- Ceiling ≠ difficulty for people. Use the agent to find outliers (too fast, a goal never needed, a perk always winning), then confirm with humans.
- Compare like with like: same seeds, same opponent, same superpowers, same turn cap.

## 9. Risks and open questions

| Risk / question | Mitigation |
|---|---|
| Reward misspecification (agent optimises the proxy) | Inspect behaviour (replays, order histograms), keep shaping off in headline runs, compare two reward modes |
| Sparse reward at the start | Decaying shaping, curriculum vs `easy`, RL.2 parity check to confirm the goal is reachable through the action interface |
| Turn-simultaneity and non-stationary opponents (once self-play is added) | Opponent pool of past checkpoints; scripted opponents in the first runs |
| Compute: long episodes (100–300 turns × many orders) on CPU | Small network, compact observation, masking, vectorised Rust env; set a step budget up front and report it |
| Map-size dependency of the conv network | Fix the radius for the first runs; add padding or a graph encoder only if needed |
| Public helpers missing in the core for masks | Compose existing public items in the env crate; if a core change is truly needed, treat it as its own reviewed change |
| Python in a Rust/TS repo | Isolated `rl/` folder, own lockfile, optional CI job, no impact on the §0 baseline |
| Open: ship the final agent in the game? | Out of scope here (goal is balance testing); would need a separate decision (inference runtime, determinism, size) |

## 10. Open decisions for the owner

1. Reward mode for headline numbers: absolute (time to finish) or relative (beat the opponent)? Proposal: run both, headline on absolute.
2. Library choice: start with `sb3-contrib` MaskablePPO (less code) or a custom CleanRL-style PPO (more control)? Proposal: MaskablePPO first.
3. Where reports live: summaries in `docs/balance/rl.md` plus JSON in `rl/reports/` (proposal), or only in `docs/`?
4. Training budget per experiment (wall-clock or steps), so results are comparable across the sensitivity runs.
