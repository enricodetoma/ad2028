"""Fast integration tests for the Rust PyO3 env, RL.2 parity, and spatial PPO model."""

from __future__ import annotations

import numpy as np
import torch

import ad2028_rl_env as _rust
from ad2028_rl.env import Ad2028GymEnv, Ad2028VecEnv, EnvSpec
from ad2028_rl.model import SpatialActorCritic
from ad2028_rl.ppo import PPOConfig, train_ppo


def test_rl1_determinism_and_zero_validation_rejections() -> None:
    spec = EnvSpec(num_envs=4, radius=12, max_turns=20, opponent_difficulty="normal")
    vec1 = Ad2028VecEnv(spec)
    vec2 = Ad2028VecEnv(spec)
    seeds = [100, 101, 102, 103]
    _, _, mk1 = vec1.reset(seeds)
    _, _, mk2 = vec2.reset(seeds)
    assert np.array_equal(mk1, mk2)

    rng = np.random.default_rng(7)
    hashes1: list[int] = []
    hashes2: list[int] = []
    val_rej = 0

    for _ in range(80):
        acts = np.array([int(rng.choice(np.flatnonzero(mk1[i]))) for i in range(4)], dtype=np.int64)
        _, _, mk1, r1, _, _, _, info1 = vec1.step(acts, auto_reset=True)
        _, _, mk2, r2, _, _, _, info2 = vec2.step(acts, auto_reset=True)
        assert np.allclose(r1, r2)
        assert np.array_equal(mk1, mk2)
        for d in info1:
            hashes1.append(int(d["final_hash"]))
            val_rej += int(d["validation_rejections"])
        for d in info2:
            hashes2.append(int(d["final_hash"]))

    assert val_rej == 0
    assert hashes1 == hashes2


def test_rl2_scripted_parity_through_python() -> None:
    env_h, sim_h, env_fin, sim_fin, val_rej = _rust.scripted_parity_check(
        seed=2028, radius=24, max_turns=300, difficulty="normal"
    )
    assert val_rej == 0
    assert env_fin == sim_fin
    assert env_h == sim_h
    assert env_fin is not None


def test_gym_adapter_and_spatial_model_forward() -> None:
    env = Ad2028GymEnv(EnvSpec(radius=12, max_turns=15))
    obs, _ = env.reset(seed=2028)
    model = SpatialActorCritic(radius=12, conv_channels=32, scalar_hidden=64)
    assert model.param_count() < 500_000

    m = torch.from_numpy(obs["map"]).unsqueeze(0)
    sc = torch.from_numpy(obs["scalars"]).unsqueeze(0)
    mk = torch.from_numpy(obs["action_mask"]).unsqueeze(0)
    act, lp, ent, val = model.get_action_and_value(m, sc, mk)
    assert mk[0, int(act.item())].item() is True
    assert torch.isfinite(lp).all() and torch.isfinite(ent).all() and torch.isfinite(val).all()


def test_ppo_smoke_run(tmp_path) -> None:
    spec = EnvSpec(
        num_envs=2,
        radius=10,
        max_turns=15,
        opponent_difficulty="easy",
        shape_minerals=0.05,
    )
    cfg = PPOConfig(
        seed=1,
        total_timesteps=64,
        num_steps=32,
        num_minibatches=2,
        update_epochs=2,
        conv_channels=16,
        scalar_hidden=32,
        checkpoint_dir=str(tmp_path / "ckpts"),
        report_path=str(tmp_path / "smoke.json"),
    )
    summary = train_ppo(spec, cfg)
    assert summary["total_validation_rejections"] == 0
    assert (tmp_path / "smoke.json").exists()


def test_expert_actions_are_legal_and_bc_runs() -> None:
    from ad2028_rl.bc import BCConfig, train_bc

    spec = EnvSpec(num_envs=2, radius=12, max_turns=30, expert_difficulty="hard")
    vec = Ad2028VecEnv(spec)
    _, _, mk = vec.reset([11, 12])
    for _ in range(60):
        acts = vec.expert_actions()
        assert all(mk[i, acts[i]] for i in range(2))
        _, _, mk, *_ = vec.step(acts, auto_reset=True)

    summary = train_bc(
        spec,
        PPOConfig(conv_channels=8, scalar_hidden=16, torch_threads=1, checkpoint_dir="checkpoints"),
        BCConfig(total_timesteps=128, num_steps=32, checkpoint_path="checkpoints/test_bc.pt"),
    )
    assert summary["total_validation_rejections"] == 0
    state = torch.load(summary["checkpoint"], map_location="cpu", weights_only=True)
    model = SpatialActorCritic(radius=12, conv_channels=8, scalar_hidden=16)
    model.load_state_dict(state["model"])


def test_asi_disabled_masks_asi_actions_and_buildings() -> None:
    spec = EnvSpec(num_envs=1, radius=12, max_turns=20, asi_enabled=False, asi_crisis=False)
    vec = Ad2028VecEnv(spec)
    m, sc, mk = vec.reset([42])
    assert m.shape[1] == 35
    assert sc.shape[1] == 116
    h = vec.num_hexes
    spatial = _rust.NUM_SPATIAL_CHANNELS * h
    for ch in (12, 13):
        assert not mk[0, ch * h : (ch + 1) * h].any()
    for off in (4, 7, 8, 9):
        assert mk[0, spatial + off] == False  # noqa: E712


def test_asi_crisis_env_steps_and_model_forward() -> None:
    spec = EnvSpec(
        num_envs=2,
        radius=12,
        max_turns=35,
        opponent_difficulty="normal",
        expert_difficulty="normal",
        asi_enabled=True,
        asi_crisis=True,
    )
    vec = Ad2028VecEnv(spec)
    m, sc, mk = vec.reset([42, 43])
    assert sc[0, 91] == 1.0  # asi.enabled flag
    model = SpatialActorCritic(radius=12, conv_channels=16, scalar_hidden=32)

    val_rej = 0
    for _ in range(90):
        acts = vec.expert_actions()
        assert all(mk[i, acts[i]] for i in range(2))
        with torch.no_grad():
            a_t, lp, ent, val = model.get_action_and_value(
                torch.from_numpy(m), torch.from_numpy(sc), torch.from_numpy(mk)
            )
            assert torch.isfinite(lp).all() and torch.isfinite(ent).all() and torch.isfinite(val).all()
            assert all(mk[i, int(a_t[i].item())] for i in range(2))
        m, sc, mk, _, _, _, _, infos = vec.step(acts, auto_reset=True)
        for info in infos:
            val_rej += int(info["validation_rejections"])
    assert val_rej == 0
