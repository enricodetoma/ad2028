# ADR 0004 — Phase 2 economy and per-layer life support

Status: accepted (2026-11-29, Mars plan step P2.1).

## Context

In the Phase 2 preview slice (`RULES_VERSION` 9), Moon and Mars structures both wrote into `PlayerState::stock`. Excess lunar Oxygen, Water, Food, and Energy silently paid for Mars colony upkeep, making Mars self-sufficiency trivial without building local life support.

## Decision

Use a **hybrid economy**:

- **Shared strategic ledger (`PlayerState::stock`):** `Credits`, `Minerals`, `Propellant`, and `Helium3` stay global across layers. Mars construction carries the `MARS_COST_PERMILLE` (1500) surcharge to model interplanetary shipping friction (mitigated by India's Mars perk and `MarsComms` satellites at `MarsOrbit`). Lunar `Helium3` is consumed on Mars by `StructureKind::Reactor`.
- **Isolated Mars life support (`PlayerState::mars_life_stock`):** `Oxygen`, `Water`, `Food`, and `Energy` for Mars structures and the Mars colony are tracked in a dedicated Mars life-support stock (`mars_last_net`, `mars_in_shortage`). Upon `MarsArrived`, the colony is seeded with `MARS_LANDING_LIFE_SUPPORT` (plus Pioneer and superpower landing bonuses).
- **Explicit interplanetary resupply (`Order::SendMarsSupply`):** a lunar launcher (`Launchpad` or `MassDriver`) can ship an emergency life-support bundle (`MARS_SUPPLY_COST`) that arrives after `MARS_SUPPLY_DELAY` turns and resets the Mars foothold streak (`last_mars_supply_turn`).

## Consequences

- Phase 1 lunar life-support balance and shortages are unaffected.
- A Mars colony must achieve genuine local production (`MoxiePlant`, `IceMiner`, `Greenhouse`, `SolarArray` / `GeothermalPlant` / `Reactor`) to pass `MarsGoalId::Foothold`.
- Lunar `He3Extractor` gains late-game strategic value as fuel for storm-proof `Reactor`s on Mars.
