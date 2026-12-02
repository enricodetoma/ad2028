# ADR 0007 — Phase 3 economy, `ResourceKind::Hydrocarbons`, zero-solar power, and Titan-local life support

Status: accepted (2026-12-02, Titan plan step P3.1).

## Context

Phase 3 (Titan) models a 94 K nitrogen–methane world at 9.5 AU under dense photochemical haze (surface illumination ~0.1% of Earth), liquid hydrocarbon seas, water-ice bedrock, and scarce native surface silicates. Reusing only the 8 Phase 1/2 resources or allowing `SolarArray` on Titan would collapse Titan into a copy of Mars.

## Decision

- **9th resource (`ResourceKind::Hydrocarbons = 8`, `ResourceKind::COUNT = 9`):** `Stock` holds `[i64; 9]`. `MethaneHarvester` extracts liquid `Hydrocarbons` (boosted during `MethaneRain` and `CryoSquall`) which feeds `TholinRefinery`, `AeroHub`, `OceanDrill`, and `TitanSpaceport` in a deterministic two-stage loop: `MethaneHarvester`s produce into the global strategic `stock` first, then downstream consumers draw `Hydrocarbons` in canonical order (`titan_structures` `BTreeMap` coordinate order) and stall cleanly (zero output, zero upkeep, zero science/export) if `Hydrocarbons` is insufficient.
- **RL & HUD compatibility:** `rl/crates/ad2028-rl-env/src/obs.rs` iterates explicitly over the 8 Phase 1 resources so fixed observation indices `11..19` and `19..27` stay invariant. `web/src/game-ui.ts` hides the `hydrocarbons` row while `view.titan === null && stock.hydrocarbons === 0 && net.hydrocarbons === 0` so Phase 1 and Phase 2 screens retain their 8-row layout. `GOLDEN_SCRIPTED_GAME` is updated deliberately because `Stock::hash_into()` hashes 9 elements.
- **Zero-solar power (`Light::DenseHaze = 3`):** `solar_permille` returns `0` on `DenseHaze` and `available_on(StructureKind::SolarArray, LayerId::Titan)` is `false`. Titan power relies on `CryoTurbine` (wind-driven, boosted during storms), `RtgArray` (steady baseline, no He-3), and `Reactor` (lunar `Helium3`).
- **Deterministic Mars-then-Titan `Helium3` priority:** when a player operates `Reactor`s on both Mars and Titan and global `Helium3` cannot cover all of them, Mars `Reactor`s draw `REACTOR_HE3_UPKEEP` first and Titan `Reactor`s draw from the remaining `Helium3`; any starved `Reactor` emits `Event::ReactorHe3Starved { player, layer }` and produces nothing that turn.
- **Isolated Titan life support (`PlayerState::titan_life_stock`):** `Oxygen`, `Water`, `Food`, and `Energy` on Titan are isolated from Moon and Mars, seeded upon `TitanArrived`, and subject to `TITAN_HEATING_PERMILLE` on Titan `Energy` upkeep during storms. Explicit emergency resupply (`Order::SendTitanSupply`) prefers Mars `MarsLaunchpad` (4 turns, lower cost) and falls back to lunar launchers (6 turns, higher cost), resetting the Titan foothold streak on arrival.
- **Interplanetary surcharge:** Titan buildings carry `TITAN_COST_PERMILLE` (1750‰), mitigated by India's Titan perk and `SaturnDepot` satellites at `TitanOrbit` down to `TITAN_COST_FLOOR_PERMILLE` (1100‰).

## Consequences

- Moon and Mars balances stay intact while Titan presents a genuinely cryogenic, non-solar hydrocarbon loop.
- Lunar `He3Extractor` and Mars `MarsLaunchpad` remain strategically valuable during Phase 3.
