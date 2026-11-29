# ADR 0005 — Mars unlock, Martian Pioneer perk, catch-up, and campaign victory

Status: accepted (2026-11-29, Mars plan step P2.1).

## Context

In `RULES_VERSION` 9, `Order::LaunchColonyShip` rejected anyone not in `GameState::pioneers`, locking non-pioneers out of Mars permanently, and `PlayerPhase` had no completion state beyond Phase 1 + a single foothold check.

## Decision

- **Catch-up unlocked:** any player in `PlayerPhase::Phase1Complete` with an operational `Shipyard` may execute `Order::LaunchColonyShip`.
- **Martian Pioneer advantage:** the first player/team to complete Phase 1 (`state.pioneers`, shared by teammates who finish together) keeps a meaningful head start:
  - colony ship cost scaled by `MARS_PIONEER_SHIP_PERMILLE` (750‰);
  - transit time reduced by `MARS_PIONEER_TRANSIT_DISCOUNT` (2 turns);
  - extra initial Mars life-support buffer (`MARS_PIONEER_LANDING_BONUS`) upon arrival.
- **Phase 2 goals and victory (`MarsGoalId`):** three goals decide Phase 2: `Foothold` (local life-support self-sufficiency without supply drops), `PropellantLink` (cumulative propellant exported via `SabatierPlant` + `MarsLaunchpad`), and `Terraforming` (player atmosphere contribution + global `mars_atmosphere` threshold). Completing all three transitions a player to `PlayerPhase::Phase2Complete`.
- **Match modes (`VictoryMode`):** `GameSetup::victory_mode` supports `FullCampaign` (Phase 1 → Mars victory), `Phase1Only` (Phase 1 goals end the race, Mars optional), and `MarsScenario` (starts on Mars via `ScenarioKit::MarsStart`).

## Consequences

- Catch-up players can still reach Mars and win if Pioneers stall during dust storms or under Earth climate penalties.
- Host and single-player lobbies can pick either a quick Phase 1 game, a standalone Mars match, or the full Moon-to-Mars campaign.
