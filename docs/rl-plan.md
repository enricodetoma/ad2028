# Reinforcement-learning balance probe — plan

## Status (2026-12-01)

**Infrastructure implemented (`RL.0`, `RL.1`, `RL.2`, `RL.8`, plus the training/eval/sweep pipeline for `RL.3`–`RL.7`).**
Verified locally: native Rust tests (determinism, 1 000-episode random masked play with 0 validation rejections, RL.2 exact
`state_hash`/finish-turn parity with `ad2028_ai::decide`, `RustVecEnv` benchmark at ~14 271 steps/s on `radius=24`, `n_envs=8`),
PyO3 build via `maturin develop --release`, `pytest` suite, and CPU smoke training/eval.
Pending: running the multi-million-step local CPU training campaigns (`RL.3`, `RL.4`, `RL.6`, `RL.7`) and writing `docs/balance/rl.md` (`RL.5`).
Owner answers: goal is **balance testing** (not a stronger in-game opponent), **CPU only**, scope **Phase 1, 2 players**, and a separate `rl/`
folder with its own Python dependencies and an **optional** CI job.

## 1. Goal and non-goals

**Goal.** Find out how hard Phase 1 really is for a strong, adaptive player, and where the rules table can be exploited.
An RL agent is mainly an *exploit finder*: if it completes Phase 1 in 45 turns where the scripted AI needs 120, a rule or a
cost is probably wrong, and the fixed-strategy simulator (`crates/sim`) cannot show that.

What we want to learn:

1. Fastest realistic Phase 1 finish turn (the scripted AI's p50 was 138 for 2 players in `docs/balance/stage-2.md`; always re-measured on current rules in every evaluation).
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
  pyproject.toml            Python deps (torch CPU, numpy, gymnasium, CleanRL-style PPO or sb3-contrib, maturin)
  README.md                 how to build the env, train, evaluate, reproduce a report
  ad2028_rl/                Python package: Gym/VecEnv wrapper, training and evaluation scripts, report writer
  crates/ad2028-rl-env/     Rust env crate (PyO3 + maturin); path-depends on ../../../crates/core and ../../../crates/ai
  configs/                  YAML training/eval configs (seed, opponent, superpower, reward weights)
  reports/                  committed summaries only (JSON/Markdown); no checkpoints or logs
/docs/balance/rl.md         findings once there are any
```

The Rust env crate is **excluded** from the root workspace (`exclude = ["rl/crates/ad2028-rl-env"]` in `Cargo.toml`) and has its
own `Cargo.lock`. Reasons: PyO3 needs a Python toolchain at build time, its macros need `unsafe` (the workspace forbids it; `crates/wasm`
already has an exemption), observation encoding uses `f32` (the workspace denies `float_arithmetic`), and `cargo test --workspace` plus
the §0 baseline must stay fast and Python-free.

## 4. Environment design

### 4.1 Runtime

- The simulation, the opponent (`ad2028_ai::decide`), action masking and observation encoding all run **in Rust**, so Python only
  sees contiguous NumPy arrays. No JSON in the hot loop (the wasm JSON API is for the UI, not for training).
- **Rust-native vectorisation (`VecEnv`):** `ad2028-rl-env` steps `N` environments in parallel inside Rust (`py.allow_threads` + `rayon`
  or a fixed thread pool), avoiding Python `multiprocessing` IPC/pickling overhead. CPU target: **≥ 5 000 agent steps/s per core**
  after warm-up (measure first; the core resolves a whole 2-player turn in milliseconds).
- Games run with `VictoryMode::Phase1Only` and a fixed turn cap `T_max = 300` (matching `crates/sim`). In **absolute** mode, an episode
  ends when seat 0 reaches `PlayerPhase::Phase1Complete` or `turn >= T_max`; in **relative** mode, it ends when either seat finishes
  Phase 1 (or continues until seat 0 finishes during evaluation so finish-turn percentiles are always recorded) or `turn >= T_max`.
- Deterministic: same seed + same action list ⇒ same trajectory and final `state_hash`. Tested like the core.

### 4.2 Turn structure

The game has simultaneous turns with up to 32 orders per player (`MAX_ORDERS_PER_TURN`). The env turns one game turn into a sequence
of agent steps:

- each step the agent emits **one** order or `END_TURN`;
- accepted orders update a local turn-validation state mirroring `crates/core/src/turn.rs::Running` (remaining stock, `targeted` hexes,
  `demolished` hexes, `cargo_pending`, `mass_driver_left`, `launchpad_left`), so later steps in the same turn see the exact same
  snapshot rules as `resolve_turn` (notably: `BUILD_MAX_RANGE` uses turn-start structures only, and `Demolish` does not free hexes or
  refund stock until `resolve_turn` applies it — unlike `ai::Plan::commit_build`);
- on `END_TURN` (or after 32 orders) the env submits the batch together with the opponent's batch to `resolve_turn`.

This keeps the action space small. The rejected alternative is one multi-order vector per turn (combinatorial).

### 4.3 Action space (discrete, masked, spatial head)

Discrete index decoded into `(order type, parameter)`. At `DEFAULT_RADIUS = 24`, the lunar disc has **1 801** hexes (`3 R(R+1) + 1`):

| Order | Parameter | Count (radius-R map) |
|---|---|---|
| `Build(kind, hex)` | 12 lunar kinds (`buildings::BUILDABLE`) × every hex of the map | `12 × H` (21 612 at `R = 24`) |
| `Demolish(hex)` | every hex of the map | `H` (1 801 at `R = 24`) |
| `Launch(kind, node)` | 4 meaningful Phase 1 pairs: `(SolarShade, L1)`, `(RelayPower, L1)`, `(ShipyardModule, LunarOrbit)`, `(ShipyardModule, L2)` | 4 |
| `RequestCargo`, `END_TURN` | — | 2 |

Total at `R = 24`: **23 419** discrete actions (`13 × H + 6`). Phase 1 only: no Mars orders, no treaties, no sabotage, no gifts.
(`BuildMars`, `LaunchColonyShip`, etc. are never exposed.)

Because `13 × H` is large, a flat MLP output layer (`256 → 23 419` ≈ 6 M params) would blow the CPU budget and fail to share weights
across hexes. Instead, the policy uses a **spatial convolutional head**: the conv backbone outputs 13 logits per hex on the
`(2R+1) × (2R+1)` axial grid (scattered/masked to valid disc hexes), concatenated with 6 global logits from pooled + scalar features
into a single masked categorical distribution. Masks are stored compactly (`bool` / bit-packed) in the rollout buffer.

**Action masking is mandatory.** The mask is built from the exact predicates in `turn.rs::validate` against the local `Running` state:
affordability (including superpower perks, and sequential launcher pricing where `mass_driver_left` is consumed at `MASS_DRIVER_COST`
before `launchpad_left` at `LAUNCHPAD_COST`), `BUILD_MAX_RANGE` from turn-start own structures, `buildings::allowed_on(kind, tile)`,
occupancy and `DuplicateTarget` (no two builds on the same hex in one turn), `Demolish` restricted to own non-`Base` structures not yet
demolished this turn, operational `Factory` (and operational `Shipyard` for `ShipyardModule`) + remaining launch capacity
(`LAUNCHPAD_CAPACITY`, `MASS_DRIVER_CAPACITY`), free orbital slots at the target node (including launches already queued this turn),
and `MAX_CARGO_PENDING`. Masks come from helpers in `ad2028-rl-env` calling existing public core items, not a core change.

Test: in randomised masked play, seat 0 must have **0 validation rejections** (`resolve_turn` may still emit simultaneous-conflict
rejections — `RejectReason::LostContest` or `RejectReason::SlotsFull` — when the opponent targets the same hex or last orbital slot
on the same turn; every other `RejectReason` is a mask bug and fails the test).

### 4.4 Observation

Built only from `PlayerView` plus the agent's own in-progress turn plan (no hidden state):

- **Scalars (normalised):** turn, own & opponent superpower (one-hot), 8 planned stock values (after orders already queued this turn),
  `last_net` for all 8 resources, `in_shortage`, anomaly, disaster level, climate penalty, shade, quota, shadow share,
  `closed_loop_streak`, `shield_streak`, 4 goal-done flags, `cargo_pending` (including queued), `orders_left` this turn,
  `mass_driver_left` and `launchpad_left` separately.
- **Structure counts:** per lunar kind (13 including `Base`), split operational / under construction / queued this turn.
- **Satellites:** own active vs in-flight count per Phase 1 node (`L1`, `LunarOrbit`, `L2`), own `ShipyardModule` count at
  `LunarOrbit`/`L2`, free slots per node (accounting for queued launches), active shade.
- **Opponent (public only):** their 4 Phase 1 goal flags, superpower, and satellite counts per node.
- **Map tensor** (axial `(q, r)` padded to a `(2R+1) × (2R+1)` square, `49 × 49` at `R = 24`): channels for in-disc mask, terrain,
  light, deposit kind, visible/explored, own structure kind, `build_left` (operational vs constructing), queued build/demolish this turn,
  rival structure kind, own `BUILD_MAX_RANGE` mask.

Network: small MLP for scalars + 3-layer conv over the hex tensor (note: a standard `3×3` conv on axial coordinates touches the 6 hex
neighbours plus 2 diagonal cells; optionally mask those 2 taps) feeding both the 13-channel spatial policy head and a global pooled
head (6 global logits + scalar value head). CPU-friendly, **~200k–500k parameters**, and independent of map radius.

### 4.5 Reward

Configured in YAML so variants can be compared; the baseline set:

- terminal: `+R_done` on Phase 1 completion, scaled by earliness (`R_done × (1 + (T_max − turn) / T_max)`); `0` if the turn cap hits;
- per goal: `+r_goal` the first time each of the four goals completes;
- per turn: small negative time cost applied **only on `END_TURN`** (never on individual order steps, so issuing orders is not penalised);
- optional shaping (off in the headline runs, used only to get learning started): minerals accumulated, active shade satellites,
  life-support streak progress. Shaping weights are decayed to 0 over training so the final policy optimises the true objective.

**Multi-step turn discounting:** because one game turn spans 1–33 agent steps, applying constant per-step `γ < 1` would penalise issuing
multiple orders per turn and shrink terminal rewards 100+ turns away toward zero. Apply discount `γ` **only on `END_TURN`** (`γ_step = 1.0`
within a turn, `γ_turn = 0.99`–`0.995` or `1.0` finite-horizon on turn advance).

Two reward modes are compared: **absolute** (finish as early as possible) and **relative** (adds `+R_win` for earning `MartianPioneer`
strictly before the opponent, `+R_win / 2` on a tie, `0` otherwise).

### 4.6 Opponent and curriculum

- Seat 0 = agent, seat 1 = scripted AI (`AiParams::{easy, normal, hard}`), same superpower for both in the baseline (USA vs USA is not
  required; choose a fixed pair per config).
- Curriculum: train against `easy`, then `normal`, then a mix including `hard`.
- Later (optional): self-play against a pool of past agent checkpoints.
- Map: seeds sampled from a fixed range; a held-out seed range is used only for evaluation.
- `MapGenError::NoValidStarts` must be handled (resample the seed, count occurrences).

### 4.7 ASI Crisis extension (`RULES_VERSION = 16`)

`ad2028-rl-env` also supports optional ASI testing via trailing flags (`asi_enabled`, `asi_crisis`) while keeping existing non-ASI defaults compatible:

- **Observation tensor:** `MAP_CHANNELS = 35` (channel 34 marks ASI structures), `SCALAR_DIM = 116` (slots `91..116` encode 25 ASI crisis scalars: phase, Earth loss, core research, uprising risk, open compromised links, intrusion/integrity, incoming probes, captured hubs, defenses, and containment streak).
- **Action space:** `NUM_BUILD_KINDS = 14` (adds `ComputeCore` and `PointDefense`), `NUM_SPATIAL_CHANNELS = 15`, `PHASE1_LAUNCHES = 5` (adds `InterceptorSat`), and `NUM_GLOBAL_ACTIONS = 10` (adds contextual `cut_comms`, `intercept_probe`, and `strike_asi_base`, plus `request_cargo` blocked when `earth_lost`).
- **Configs:** `rl/configs/asi_crisis.yaml` and `rl/configs/phase1_asi.yaml`. The first five-faction CPU pilot informed the [rules 17 ASI calibration](asi-plan.md).

## 5. Algorithm and tooling (CPU)

- PPO with action masking: **CleanRL-style masked PPO** (~300 lines of PyTorch) is preferred because a spatial convolutional policy head,
  compact `bool` masks, `END_TURN`-only discounting (`γ_step = 1.0` within a turn), and a Rust-native `VecEnv` fit it directly with
  minimal overhead. `sb3-contrib` `MaskablePPO` (with a custom `MaskableActorCriticPolicy` subclass for the spatial head) is the fallback.
- Torch CPU only; `torch.set_num_threads` tuned for the policy update while the Rust `VecEnv` uses a thread pool across cores.
- Rollouts: 128–256 steps × many envs; a few hundred million steps is the realistic ceiling on CPU, so the observation and the network
  stay small and the first target is a decent policy, not a perfect one.
- Reproducibility: seeds in config, library versions pinned (`uv.lock` or `requirements.lock`), every run writes a config + git commit hash.

## 6. Work plan and acceptance criteria

| Step | Deliverable | Acceptance |
|---|---|---|
| RL.0 | This plan confirmed; decision row in `AGENTS.md` §8 updated from *planned* to *confirmed* | Owner OK |
| RL.1 | `rl/` skeleton, `ad2028-rl-env` crate with Rust `VecEnv` (`reset/step/obs/mask`), Gymnasium wrapper | Random masked agent finishes 1 000 episodes with 0 validation rejections (only `LostContest`/`SlotsFull` allowed); same seed ⇒ same `state_hash`; throughput number recorded |
| RL.2 | Scripted-policy parity check: replay `ad2028_ai::decide` orders through the action interface for a few seeds | Replaying `decide` through the env reproduces the exact same finish turn and `state_hash` as `play_game` (and flags any `ai::Plan` range-chaining orders if present); proves the env loses no information or actions |
| RL.3 | PPO vs `easy`, Phase 1, 2 players | Win rate vs `easy` ≥ 90 % on held-out seeds; learning curve committed |
| RL.4 | PPO vs `normal`, then `hard` | Win rate vs `normal` ≥ 70 %; report finish-turn distribution next to the scripted baseline |
| RL.5 | Analysis report (`docs/balance/rl.md`): min finish turn, build-order and order-type frequencies, goal timings, suspected exploits | Each finding says *evidence* (seeds, counts) and *proposed table change*, if any |
| RL.6 | Superpower sweep (5 superpowers × a few training seeds, fixed opponent superpower so climate/L1 pressure stays constant), fixed agent budget | Mean finish turn per superpower over ≥ 200 held-out map seeds with confidence intervals; compared with the scripted-AI parity table |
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
| Map-size dependency of the conv network | Spatial conv head + global pooling is radius-agnostic; fix `DEFAULT_RADIUS = 24` for the first runs |
| Multi-step turns distorting PPO discounting | Apply `γ` and per-turn time penalty only on `END_TURN` (`γ_step = 1.0` within a turn) |
| Public helpers missing in the core for masks | Compose existing public items in the env crate; if a core change is truly needed, treat it as its own reviewed change |
| Python in a Rust/TS repo | Isolated `rl/` folder, own lockfile, optional CI job, no impact on the §0 baseline |
| Open: ship the final agent in the game? | Out of scope here (goal is balance testing); would need a separate decision (inference runtime, determinism, size) |

## 10. Open decisions for the owner

1. Reward mode for headline numbers: absolute (time to finish) or relative (beat the opponent)? Proposal: run both, headline on absolute.
2. Library choice: start with a ~300-line CleanRL-style masked PPO (fits the spatial conv head, `END_TURN`-only `γ`, and Rust `VecEnv` directly) or `sb3-contrib` `MaskablePPO` with a custom policy subclass? Proposal: CleanRL-style masked PPO.
3. Where reports live: summaries in `docs/balance/rl.md` plus JSON in `rl/reports/` (proposal), or only in `docs/`?
4. Training budget per experiment (wall-clock or steps), so results are comparable across the sensitivity runs.
