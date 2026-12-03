# ADR 0011 — Enceladus as an Orbital-Only Refueling Node (`OrbitalNode::EnceladusRefuel`)

Status: accepted (2026-12-03, Solar Odyssey plan step E0).

## Context

Enceladus (~500 km diameter, 0.011 g) vents supersonic water vapor, $\text{H}_2$, and complex organics from its South Polar Tiger Stripes into Saturn's E-ring. Musk's 2017 IAC paper specifically envisioned Enceladus as a deep-space propellant refueling station rather than a full human colony. Adding a hex surface map for Enceladus would add micromanagement without matching its low-gravity orbital role.

## Decision

- **Orbital-only representation:** model Enceladus strictly inside `crates/core/src/data/orbit.rs` as `OrbitalNode::EnceladusRefuel` (12 contested, sabotagable orbital slots under ADR 0002), with no `LayerId::Enceladus`, no `LunarMap`, and no Enceladus-local life-support buffer.
- **Three orbital units via `Order::Launch`:** `PlumeSkimmer` (harvests Tiger Stripe volatiles into `Propellant` and minor `Hydrocarbons`), `EnceladusRefuelDepot` (deep-space cryo-tanker hub), and `PlumeSpectrometer` (automated hydrothermal mass-spectrometry yielding `BioData` and Astrobiology Pillar 3).
- **Soft strategic gateway:** launching to Titan (in `SolarOdyssey` mode) or Pluto without an active own/allied `EnceladusRefuelDepot` remains legal, but incurs a 2× `Propellant` surcharge and +4 transit turns (`ENCELADUS_BYPASS_PROPELLANT_PERMILLE`, `ENCELADUS_BYPASS_TRANSIT_PENALTY`). An active depot removes the penalty and discounts outer supply pods.

## Consequences

- Players experience Enceladus as a contested Saturnian refueling chokepoint and astrobiology target with zero unnecessary surface-map bloat.
