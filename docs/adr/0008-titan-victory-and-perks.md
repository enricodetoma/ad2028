# ADR 0008 — Mars → Titan unlock, Saturnian Pioneer perk, catch-up, and Grand Campaign victory

Status: accepted (2026-12-02, Titan plan step P3.1).

## Context

Phase 2 ends at `PlayerPhase::Phase2Complete` and `VictoryMode::FullCampaign` (Moon → Mars) or `MarsScenario`. Phase 3 adds Titan as a third campaign stage while keeping existing Phase 1 and Mars campaign modes and baselines unchanged.

## Decision

- **Catch-up unlock (`Order::LaunchTitanExpedition`):** any player in `PlayerPhase::Phase2Complete` with an operational lunar `Shipyard` and an operational Mars `MarsLaunchpad` may launch an expedition to Titan (`TITAN_SHIP_COST` in `Propellant`, `Minerals`, and `Helium3`).
- **Saturnian Pioneer advantage:** the first team whose members all reach `PlayerPhase::Phase2Complete` receives `state.titan_pioneers` (`Event::SaturnianPioneer`) and concrete perks:
  - expedition ship cost scaled by `TITAN_PIONEER_SHIP_PERMILLE` (750‰);
  - transit time reduced by `TITAN_PIONEER_TRANSIT_DISCOUNT` (2 turns off `TITAN_TRANSIT_TURNS = 8`);
  - extra initial Titan life-support buffer (`TITAN_PIONEER_LANDING_BONUS`) on `TitanArrived`.
- **Phase 3 goals and victory (`TitanGoalId`):** three goals govern Titan: `CryoFoothold` (local life-support self-sufficiency without supply pods for `TITAN_FOOTHOLD_TURNS`), `HydrocarbonHub` (operational `MethaneHarvester` + `TholinRefinery` + `TitanSpaceport` and cumulative Titan hydrocarbon propellant export target), and `SubsurfaceOcean` (operational `OceanDrill` plus personal and global `titan_ocean_mapped` science thresholds). Completing all three moves a player to `PlayerPhase::Phase3Complete`.
- **Victory modes (`VictoryMode`):** keep `FullCampaign = 0` (Moon → Mars), `Phase1Only = 1`, and `MarsScenario = 2` unchanged; add `GrandCampaign = 3` (Moon → Mars → Titan victory) and `TitanScenario = 4` (standalone Titan race starting via `ScenarioKit::TitanStart`). In `GrandCampaign`, `mars_winners` is not triggered at Phase 2 completion; victory belongs to the first team to complete Phase 3 (`titan_winners`, `Event::TitanCampaignWon`).

## Consequences

- Existing Phase 1 and Phase 2 rules, victory modes, and balance baselines remain bit-for-bit stable.
- Players can either play the full three-world `GrandCampaign` or jump straight to Titan in `TitanScenario`.
