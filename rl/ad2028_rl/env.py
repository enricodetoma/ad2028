"""Gymnasium-compatible single-env and Rust-backed VecEnv wrappers."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

import gymnasium as gym
import numpy as np

import ad2028_rl_env as _rust


@dataclass
class EnvSpec:
    num_envs: int = 8
    radius: int = 24
    max_turns: int = 300
    agent_superpower: str = "usa"
    opponent_superpower: str = "usa"
    opponent_difficulty: str = "easy"
    reward_mode: str = "absolute"
    r_done: float = 10.0
    r_goal: float = 1.0
    r_turn: float = -0.01
    r_win: float = 5.0
    shape_minerals: float = 0.0
    shape_shade: float = 0.0
    shape_streak: float = 0.0
    stop_on_opponent_finish: bool = False
    seed_start: int = 1000
    seed_range_len: int = 10000
    # Scripted AI used as the behaviour-cloning demonstrator (`expert_actions`).
    expert_difficulty: str = "hard"
    # Enable opt-in ASI discovery & uprising (always on when `asi_crisis=True`).
    asi_enabled: bool = False
    # Standalone AsiCrisis scenario instead of Phase1Only.
    asi_crisis: bool = False


class Ad2028VecEnv:
    """Thin wrapper around `ad2028_rl_env.PyVecEnv` exposing NumPy arrays directly."""

    def __init__(self, spec: EnvSpec) -> None:
        self.spec = spec
        self._env = _rust.PyVecEnv(
            num_envs=spec.num_envs,
            radius=spec.radius,
            max_turns=spec.max_turns,
            agent_superpower=spec.agent_superpower,
            opponent_superpower=spec.opponent_superpower,
            opponent_difficulty=spec.opponent_difficulty,
            reward_mode=spec.reward_mode,
            r_done=spec.r_done,
            r_goal=spec.r_goal,
            r_turn=spec.r_turn,
            r_win=spec.r_win,
            shape_minerals=spec.shape_minerals,
            shape_shade=spec.shape_shade,
            shape_streak=spec.shape_streak,
            stop_on_opponent_finish=spec.stop_on_opponent_finish,
            seed_start=spec.seed_start,
            seed_range_len=spec.seed_range_len,
            expert_difficulty=spec.expert_difficulty,
            asi_enabled=spec.asi_enabled,
            asi_crisis=spec.asi_crisis,
        )
        self.num_envs: int = self._env.num_envs
        self.radius: int = self._env.radius
        self.grid_size: int = self._env.grid_size
        self.num_hexes: int = self._env.num_hexes
        self.action_dim: int = self._env.action_dim
        self.map_channels: int = self._env.map_channels
        self.scalar_dim: int = self._env.scalar_dim
        self.hex_coords: np.ndarray = np.asarray(
            _rust.hex_grid_coords(self.radius), dtype=np.int64
        )

    def set_shaping_weights(self, minerals: float, shade: float, streak: float) -> None:
        self._env.set_shaping_weights(minerals, shade, streak)

    def expert_actions(self) -> np.ndarray:
        """Scripted-demonstrator action per env for the current state, shape `(N,)` int64."""
        return self._env.expert_actions()

    def reset(
        self, seeds: list[int] | None = None
    ) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        return self._env.reset(seeds)

    def step(
        self, actions: np.ndarray, auto_reset: bool = True
    ) -> tuple[
        np.ndarray,
        np.ndarray,
        np.ndarray,
        np.ndarray,
        np.ndarray,
        np.ndarray,
        np.ndarray,
        list[dict[str, Any]],
    ]:
        act = np.asarray(actions, dtype=np.int64)
        return self._env.step(act, auto_reset=auto_reset)


class Ad2028GymEnv(gym.Env):
    """Single-environment Gymnasium adapter (useful for debugging and standard tools)."""

    metadata = {"render_modes": []}

    def __init__(self, spec: EnvSpec | None = None) -> None:
        super().__init__()
        s = spec or EnvSpec(num_envs=1)
        s = EnvSpec(**{**s.__dict__, "num_envs": 1})
        self._vec = Ad2028VecEnv(s)
        g = self._vec.grid_size
        self.observation_space = gym.spaces.Dict(
            {
                "map": gym.spaces.Box(
                    low=-10.0,
                    high=10.0,
                    shape=(self._vec.map_channels, g, g),
                    dtype=np.float32,
                ),
                "scalars": gym.spaces.Box(
                    low=-10.0,
                    high=10.0,
                    shape=(self._vec.scalar_dim,),
                    dtype=np.float32,
                ),
                "action_mask": gym.spaces.Box(
                    low=0, high=1, shape=(self._vec.action_dim,), dtype=np.bool_
                ),
            }
        )
        self.action_space = gym.spaces.Discrete(self._vec.action_dim)
        self._last_mask = np.zeros(self._vec.action_dim, dtype=np.bool_)

    def action_masks(self) -> np.ndarray:
        return self._last_mask

    def reset(
        self, *, seed: int | None = None, options: dict[str, Any] | None = None
    ) -> tuple[dict[str, np.ndarray], dict[str, Any]]:
        super().reset(seed=seed)
        seeds = [int(seed)] if seed is not None else None
        m, sc, mk = self._vec.reset(seeds)
        self._last_mask = mk[0]
        return {"map": m[0], "scalars": sc[0], "action_mask": mk[0]}, {}

    def step(
        self, action: int
    ) -> tuple[dict[str, np.ndarray], float, bool, bool, dict[str, Any]]:
        m, sc, mk, rew, term, trunc, te, infos = self._vec.step(
            np.array([int(action)], dtype=np.int64), auto_reset=False
        )
        self._last_mask = mk[0]
        info: dict[str, Any] = {"turn_ended": bool(te[0])}
        if infos:
            info["episode_stats"] = infos[0]
        return (
            {"map": m[0], "scalars": sc[0], "action_mask": mk[0]},
            float(rew[0]),
            bool(term[0]),
            bool(trunc[0]),
            info,
        )
