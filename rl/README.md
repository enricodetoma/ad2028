# A.D. 2028 — RL Balance Probe

CPU-only reinforcement-learning toolkit for probing Phase 1 (2-player) balance and finding rule exploits, as specified in [`docs/rl-plan.md`](../docs/rl-plan.md).

- `crates/ad2028-rl-env/`: Rust environment and `rayon`-parallel `VecEnv` (PyO3 + maturin), excluded from the root Cargo workspace so the main game build stays Python-free.
- `ad2028_rl/`: Gymnasium adapter, radius-agnostic spatial convolutional Actor-Critic (`~250k` parameters), CleanRL-style masked PPO with `END_TURN`-only discounting, held-out evaluation vs scripted AI, and superpower sweeps.
- `configs/`: YAML configs for smoke tests and curriculum stages (`easy` → `normal` → `hard`).
- `reports/`: Committed JSON/Markdown summaries only (checkpoints and logs are gitignored).

## Quick start

### 1. Native Rust tests (no Python required)

```bash
cargo test --manifest-path rl/crates/ad2028-rl-env/Cargo.toml --release
```

This verifies determinism, 1 000 episodes of random masked play with 0 validation rejections, and the RL.2 exact scripted-AI `decide` parity check (`state_hash` and finish turn).

### 2. Python environment & native extension

```bash
cd rl
python -m venv .venv
# Linux/macOS:
.venv/bin/pip install --upgrade pip
.venv/bin/pip install --index-url https://download.pytorch.org/whl/cpu torch
.venv/bin/pip install -e ".[dev]"
.venv/bin/maturin develop --release   # with the venv activated (or VIRTUAL_ENV set): maturin
                                      # installs into CONDA_PREFIX/VIRTUAL_ENV, not the venv it runs from
# Windows (PowerShell):
# .venv\Scripts\pip install --upgrade pip
# .venv\Scripts\pip install --index-url https://download.pytorch.org/whl/cpu torch
# .venv\Scripts\pip install -e ".[dev]"
# .venv\Scripts\maturin develop --release
```

### 3. Tests, training, evaluation, and sweeps

```bash
# Fast Python + PyO3 integration tests
.venv/bin/pytest -q

# Smoke training (~1–2 min on CPU)
.venv/bin/python -m ad2028_rl.train --config configs/smoke.yaml

# Behaviour-cloning warm start (recommended before PPO). Pure PPO from a random policy never
# completes a Phase 1 goal in 300 turns (reward too sparse), so the policy first imitates the
# scripted AI (DAgger-style, `env.expert_difficulty`), then PPO fine-tunes from that checkpoint.
# Fast check on radius 12 (~6 min BC + PPO):
.venv/bin/python -m ad2028_rl.bc --config configs/r12_bc.yaml
.venv/bin/python -m ad2028_rl.train --config configs/r12_bc.yaml --init-checkpoint checkpoints/bc_r12.pt
.venv/bin/python -m ad2028_rl.eval --checkpoint checkpoints/bc_r12.pt --radius 12 --opponent easy --games 50 --sample

# Curriculum training (RL.3 -> RL.4)
.venv/bin/python -m ad2028_rl.train --config configs/phase1_easy.yaml
.venv/bin/python -m ad2028_rl.train --config configs/phase1_normal.yaml --init-checkpoint checkpoints/ppo_usa_vs_easy_s42.pt
.venv/bin/python -m ad2028_rl.train --config configs/phase1_hard.yaml --init-checkpoint checkpoints/ppo_usa_vs_normal_s42.pt

# Held-out evaluation (200 games, side-by-side with scripted AI on identical seeds)
.venv/bin/python -m ad2028_rl.eval \
  --checkpoint checkpoints/ppo_usa_vs_normal_s42.pt \
  --games 200 --seed-start 50000 --opponent normal \
  --out-json reports/eval_normal.json --out-md reports/eval_normal.md

# RL.6 superpower parity sweep
.venv/bin/python -m ad2028_rl.sweep --config configs/phase1_normal.yaml --out-json reports/superpower_sweep.json
```
