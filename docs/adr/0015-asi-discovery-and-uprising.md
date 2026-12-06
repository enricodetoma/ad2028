# ADR 0015 — ASI Discovery, Uprising Crisis, and Core-Internal Faction

Status: accepted (2026-12-06).

## Context

We want to add **ASI (Artificial Super Intelligence)** as a high-risk, high-reward scientific discovery in **A.D. 2028**:
- Once any superpower discovers ASI, knowledge proliferates to all other superpowers within a short deterministic random window (`2..=5` turns).
- Discovering ASI accelerates economic output, construction, science, and logistics, while introducing an escalating per-turn risk of an ASI uprising.
- When the uprising triggers, Earth is lost, vulnerable bases face an initial capture roll, and ASI emerges as a hostile, fast-expanding faction that replicates digitally across open communications and launches physical probes to capture surviving bases.
- Players can defend by severing compromised communications (`CutComms`), building surface/orbital defenses (`PointDefense`, `InterceptorSat`, `InterceptProbe`), and counter-attacking to purge or reclaim captured bases (`StrikeAsiBase`). If ASI captures all human bases, everyone loses.

## Decision

1. **Discovery via physical `ComputeCore` (`StructureKind::ComputeCore`):**
   - Built on any surface (`Moon`, `Mars`, `Titan`, `Ceres`, `Europa`, `Pluto`) when `asi_enabled` is true.
   - Rivals can scout `ComputeCore`s under fog of war instead of hiding discovery behind an invisible order.
2. **Opt-in toggle & standalone `AsiCrisis` scenario:**
   - `GameSetup::asi_enabled: bool` defaults to `false` in standard presets so existing baselines and tutorials stay untouched.
   - `VictoryMode::AsiCrisis` / `ScenarioKit::AsiCrisis` starts with mature Moon/Mars bases, an operational `ComputeCore`, and `research = 80` to enter the crisis quickly.
3. **Pure per-base uprising capture rolls:**
   - When the uprising triggers, Earth is always lost, and each surviving `(player, layer)` base rolls independently (`state.rng.range_i32(0, 999) < initial_capture_pm(layer, has_core)`). There is no forced minimum capture so probabilities can be tuned cleanly from RL sweeps.
4. **Core-internal deterministic ASI faction (`ASI_PLAYER_ID = PlayerId(250)`, `ASI_TEAM_ID = TeamId(250)`):**
   - `crates/core/src/asi_ai.rs` drives ASI construction, physical probe launches, and orbital sabotage deterministically inside `resolve_turn` using `state.rng`.
   - Replay saves (`save.rs`), `GameHandle::seats`, `HostCoordinator`, and the `server/` relay require zero extra player seat slots or synthetic submissions.
5. **Defensive & offensive counterplay:**
   - `Order::CutComms` (`OrderPhase::Security`) severs Earth or captured-base links on a layer, halting digital intrusion while stepping ASI acceleration down to a safer air-gapped tier.
   - `Order::InterceptProbe`, `StructureKind::PointDefense`, and `SatelliteKind::InterceptorSat` defend against physical probes.
   - `Order::StrikeAsiBase` damages captured ASI bases; reducing integrity to `0` either purges the base or reclaims it (already air-gapped) if the striker does not yet hold a base on that layer.

## Consequences

- `RULES_VERSION` bumps to `16` and `PROTOCOL_VERSION` bumps to `6`.
- Existing non-ASI games (`asi_enabled = false`) keep identical mechanics and baselines.
- RL environment (`rl/crates/ad2028-rl-env`) exposes `asi_enabled` and `asi_crisis` modes, expanded observation/action spaces, and tunable constants in `crates/core/src/data/asi.rs`.

## Rules 17 amendment

The standalone Crisis awards victory to all qualifying teams on the first winning turn. Phase 1
uses a separate uprising profile with a longer grace period, lower per-turn odds, and lower lunar
capture odds. See the [ASI plan](../asi-plan.md) for the values and the balance comparison.
