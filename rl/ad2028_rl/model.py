"""CPU-friendly spatial convolutional Actor-Critic with masked categorical policy."""

from __future__ import annotations

import numpy as np
import torch
import torch.nn as nn
from torch.distributions import Categorical

import ad2028_rl_env as _rust

NEG_INF = -1e8


def _ortho_init(layer: nn.Module, std: float = np.sqrt(2.0), bias_const: float = 0.0) -> nn.Module:
    if isinstance(layer, (nn.Conv2d, nn.Linear)):
        nn.init.orthogonal_(layer.weight, std)
        if layer.bias is not None:
            nn.init.constant_(layer.bias, bias_const)
    return layer


class HexConv2d(nn.Module):
    """3x3 convolution on axial (q, r) coordinates with the 2 non-neighbour diagonals zeroed."""

    def __init__(self, in_ch: int, out_ch: int) -> None:
        super().__init__()
        self.conv = _ortho_init(nn.Conv2d(in_ch, out_ch, kernel_size=3, padding=1))
        # On axial (r, q) grid, the 6 hex neighbours are:
        # (-1,0), (-1,+1), (0,-1), (0,+1), (+1,-1), (+1,0), plus self (0,0).
        # The two diagonal non-neighbours are (-1,-1) and (+1,+1).
        hex_mask = torch.ones((1, 1, 3, 3), dtype=torch.float32)
        hex_mask[0, 0, 0, 0] = 0.0
        hex_mask[0, 0, 2, 2] = 0.0
        self.register_buffer("hex_mask", hex_mask)

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        w = self.conv.weight * self.hex_mask
        return nn.functional.conv2d(x, w, self.conv.bias, padding=1)


class SpatialActorCritic(nn.Module):
    """Radius-agnostic spatial conv + scalar MLP Actor-Critic.

    Outputs:
    - spatial logits per valid disc hex (NUM_BUILD_KINDS Build kinds + 1 Demolish), gathered
      in row-major disc order `(B, NUM_SPATIAL_CHANNELS * H)`.
    - global logits (Phase 1/ASI launches + RequestCargo + EndTurn + contextual ASI actions) `(B, NUM_GLOBAL_ACTIONS)`.
    - Scalar value estimate `(B,)`.
    """

    def __init__(
        self,
        radius: int,
        map_channels: int = _rust.MAP_CHANNELS,
        scalar_dim: int = _rust.SCALAR_DIM,
        conv_channels: int = 48,
        scalar_hidden: int = 128,
    ) -> None:
        super().__init__()
        self.radius = radius
        self.spatial_channels = int(_rust.NUM_SPATIAL_CHANNELS)
        self.global_actions = int(_rust.NUM_GLOBAL_ACTIONS)

        coords = np.asarray(_rust.hex_grid_coords(radius), dtype=np.int64)
        self.num_hexes = int(coords.shape[0])
        self.action_dim = self.spatial_channels * self.num_hexes + self.global_actions
        self.register_buffer("hex_rows", torch.from_numpy(coords[:, 0].copy()))
        self.register_buffer("hex_cols", torch.from_numpy(coords[:, 1].copy()))

        # Scalar encoder
        self.scalar_net = nn.Sequential(
            _ortho_init(nn.Linear(scalar_dim, scalar_hidden)),
            nn.ReLU(),
            _ortho_init(nn.Linear(scalar_hidden, scalar_hidden)),
            nn.ReLU(),
        )

        # Map backbone (3 hex-masked 3x3 conv layers)
        self.conv1 = HexConv2d(map_channels, conv_channels)
        self.conv2 = HexConv2d(conv_channels, conv_channels)
        self.conv3 = HexConv2d(conv_channels, conv_channels)
        self.scalar_to_map = _ortho_init(nn.Linear(scalar_hidden, conv_channels))

        # Spatial policy head: (B, conv_channels, G, G) -> (B, 13, G, G)
        self.spatial_head = _ortho_init(
            nn.Conv2d(conv_channels, self.spatial_channels, kernel_size=1), std=0.01
        )

        # Global policy + critic head from (pooled map + scalar embedding)
        joint_dim = conv_channels * 2 + scalar_hidden
        self.joint_fc = nn.Sequential(
            _ortho_init(nn.Linear(joint_dim, scalar_hidden)),
            nn.ReLU(),
        )
        self.global_head = _ortho_init(
            nn.Linear(scalar_hidden, self.global_actions), std=0.01
        )
        self.value_head = _ortho_init(nn.Linear(scalar_hidden, 1), std=1.0)

    def forward_logits_and_value(
        self, map_obs: torch.Tensor, scalar_obs: torch.Tensor
    ) -> tuple[torch.Tensor, torch.Tensor]:
        sc = self.scalar_net(scalar_obs)  # (B, scalar_hidden)
        h = torch.relu(self.conv1(map_obs))
        # Inject global scalar context into the spatial feature map
        h = torch.relu(self.conv2(h) + self.scalar_to_map(sc).unsqueeze(-1).unsqueeze(-1))
        h = torch.relu(self.conv3(h))  # (B, C, G, G)

        # Spatial logits: (B, 13, G, G) -> gather valid disc hexes -> (B, 13, H) -> (B, 13*H)
        sp_grid = self.spatial_head(h)
        sp_hex = sp_grid[:, :, self.hex_rows, self.hex_cols]
        sp_logits = sp_hex.reshape(sp_hex.shape[0], -1)

        # Global pooled features (masked average + max over disc hexes)
        disc = map_obs[:, 0:1, :, :]  # (B, 1, G, G)
        disc_sum = disc.sum(dim=(2, 3)).clamp(min=1.0)
        mean_pool = (h * disc).sum(dim=(2, 3)) / disc_sum
        max_pool = (h + (1.0 - disc) * (-1e4)).amax(dim=(2, 3))

        joint = self.joint_fc(torch.cat([mean_pool, max_pool, sc], dim=-1))
        gl_logits = self.global_head(joint)
        logits = torch.cat([sp_logits, gl_logits], dim=-1)
        value = self.value_head(joint).squeeze(-1)
        return logits, value

    def get_value(self, map_obs: torch.Tensor, scalar_obs: torch.Tensor) -> torch.Tensor:
        _, value = self.forward_logits_and_value(map_obs, scalar_obs)
        return value

    def get_action_and_value(
        self,
        map_obs: torch.Tensor,
        scalar_obs: torch.Tensor,
        action_mask: torch.Tensor,
        action: torch.Tensor | None = None,
        deterministic: bool = False,
    ) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor]:
        logits, value = self.forward_logits_and_value(map_obs, scalar_obs)
        masked_logits = logits.masked_fill(~action_mask, NEG_INF)
        dist = Categorical(logits=masked_logits)
        if action is None:
            if deterministic:
                action = masked_logits.argmax(dim=-1)
            else:
                action = dist.sample()
        return action, dist.log_prob(action), dist.entropy(), value

    def param_count(self) -> int:
        return sum(p.numel() for p in self.parameters())
