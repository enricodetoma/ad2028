# ADR 0014 — Multi-Surface UX ("Lock / Autopilot" Indicator), Payload Hygiene, and Procedural Rendering

Status: accepted (2026-12-03, Solar Odyssey plan step E0).

## Context

Solar Odyssey spans up to six planetary surfaces (Moon, Mars, Ceres, Europa, Titan, Pluto) plus Orbit/Enceladus. Managing six surfaces in simultaneous multiplayer creates cognitive-load and WebSocket payload risks, and raster graphics assets (`.webp` terrain atlases and globe textures) are deferred to a separate graphics agent.

## Decision

- **Solar System Bar & optional "Lock / Autopilot" UI indicator:** group layers cleanly in the HUD with non-colour-only alert badges (shortage, hazard/storm, astrobiology milestone). Provide an optional client-side **"Lock / Autopilot"** toggle/indicator on completed inner colonies that collapses routine build nudges and focuses attention on the active frontier while keeping all simulation rules (He-3, sabotage, climate, orbital contests, diplomacy) 100% live.
- **Lazy outer-surface generation & compact radii:** outer-body maps (`Ceres`, `Europa`, `Pluto`) use compact hex radii (`[5, 6, 7]`) and remain `None` in `PlayerView` until a player's expedition launches/arrives, limiting WebSocket frame growth.
- **Procedural-first rendering & graphics-agent hooks:** create **no raster image assets** during core/client implementation. Deliver procedural Canvas 2D palettes, non-colour-only terrain patterns/hatching, procedural 3D building/deposit models (`building-models.ts`, `building-shapes.ts`), procedural Three.js spheres/rings/plumes (`orbit-view.ts`), geometric `bio_data` SVG icon (`art.ts`), and lazy-import asset-slot hooks ready for the dedicated graphics agent.

## Consequences

- Every world is playable and WCAG 2.2 AA readable immediately upon implementation, and raster textures can be dropped in later without touching core rules or UI architecture.
