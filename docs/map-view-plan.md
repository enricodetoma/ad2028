# Lunar map presentation: refactoring plan (proposal)

Status: **decided and implemented (2026-11-29), except where marked below.** The owner chose: perspective is the **default** view,
the view can be **rotated**, and full 3D (option D) is a **later goal**. Recorded in `AGENTS.md` §8.

Implementation notes (what differs from the proposal):

- M.1–M.4, M.6–M.8 are done: `web/src/projection.ts` (camera, picking helpers, screen-relative arrow steps), `web/src/relief.ts` (heights, low-sun light),
  `canvas-renderer.ts` (prisms, walls, painter's order, upright structures), `map-view.ts` (rotation and tilt animation, pan/zoom through the projection),
  settings `perspective` and `grid`, Q/E and two buttons, locale keys in `en` and `it`.
- **M.4:** cast shadows are expressed as slope darkening plus lit/dark side walls, not as separate hatched bands (the permanent-shadow hatching stays as the accessible cue).
- **M.5 (chunk cache) is deferred:** the renderer still redraws every frame with culling. Frame time is not measured on real hardware (M.9 stays open).
- **Occlusion rule found while testing:** raised rims hid ice deposits on crater floors. Deposits, structures and valid-site highlights are therefore drawn in a
  second pass above the terrain; only terrain itself is occluded.
- Unexplored hexes are drawn flat, so the view never leaks the height of fog-of-war hexes.
- Bundle cost: +2.9 KiB gzip initial (226.4 → 229.3 KiB, budget 260); the largest initial chunk is 55.5 KiB of 60, so there is little room left.

## 1. Problem

The lunar surface is a flat, top-down hex grid (`web/src/canvas-renderer.ts`): one colour per terrain, ±28 brightness for
elevation, structures as small 2D shapes. It is readable, but it looks like a board, not a place. Elevation, the most
interesting property of the South Pole (crater floors in permanent shadow, peaks of eternal light), is almost invisible.

## 2. Options considered

| Option | What it is | Pros | Cons |
|--------|------------|------|------|
| A. Top-down hex, better art | Same projection, textures, relief shading | Cheapest, no input changes | Still a board; does not fix the "boring" feeling |
| **B. 2.5D hex (oblique/isometric) in Canvas 2D** | Hexes projected at a tilt, extruded by elevation, low-sun lighting, upright buildings | Big visual gain; keeps Canvas 2D, bundle budget and the `MapRenderer` interface; the rules stay hex | Painter's order, picking with elevation, more draw cost (chunk cache becomes necessary) |
| C. Square isometric grid | Classic diamond tiles | Familiar look | Changes the **rules** (adjacency, distances, map generator, ADR 0002, golden hashes, saves); no gameplay reason |
| D. Full 3D terrain (Three.js) with a tiltable camera | Heightmap mesh, hex grid as a decal, real shadows | Most modern; one engine for surface and orbit (closes the open renderer row in §8) | Three.js (131 KiB gzip) moves into the initial download: 198 + 131 > 260 KiB budget; harder accessibility and testing; largest rewrite |
| E. "Hidden grid" | Organic terrain, the hex grid appears only on hover/placement | Feels like a modern 4X | Needs illustrated or procedural terrain art that we do not have; can be layered on B or D later |

**Recommendation: B now, with E as an option (grid visibility setting), and keep D as a later evaluation** once frame time
is measured on real hardware (`docs/performance.md` says it is not measured). Stay hexagonal: the hex grid is in the core
rules and changing it buys nothing for gameplay.

Why B fits the setting: at the lunar South Pole the Sun is always within a few degrees of the horizon. A tilted view with a
fixed low sun turns elevation into long shadows, which is exactly the game's resource story (shadowed ice, lit peaks).

## 3. Scope and constraints

- **Client only.** No change to `crates/core`, the map generator, rules, `RULES_VERSION`, golden hashes or saves.
  Elevation already crosses the boundary (`Tile.elevation` in `web/src/core.ts`).
- The UI keeps talking only to `MapRenderer` (`web/src/renderer.ts`). `ViewState` may gain fields; the interface methods stay.
- Accessibility rules hold: permanent shadow stays hatched, eternal light keeps its outline, deposits keep distinct shapes,
  player numbers stay next to colours (`AGENTS.md` §5). Labels stay in screen space.
- No inline `style` attributes (CSP rule in §0). No new runtime dependencies.
- Bundle budgets in `scripts/check-bundle.mjs` stay green.
- The flat top-down view stays available as a setting (fallback for low-end devices and for players who prefer it).

## 4. Steps

Each step is one PR-sized change with its tests, in order.

| # | Step | Files (main) | Tests |
|---|------|--------------|-------|
| M.1 | **Projection seam.** Extract a `Projection` (`worldToScreen(q, r, elevation)`, `screenRay(x, y)`, `faceOrder`) from `hexmath.ts`; the current behaviour becomes `TopDownProjection`. Pure refactor, no visual change. | `hexmath.ts`, `canvas-renderer.ts`, `map-view.ts` | Round-trip unit tests; existing e2e unchanged |
| M.2 | **Picking through the projection.** `pick` tests candidate hexes in reverse draw order against their projected top polygons (a raised hex can cover the one behind it). | `canvas-renderer.ts` | Unit tests for occlusion cases |
| M.3 | **Oblique projection + painter's order.** `ObliqueProjection` (vertical squash ≈ 0.6, elevation lift in screen pixels, quantised elevation steps); draw back-to-front by row; side faces where a neighbour is lower. | new `projection.ts`, `canvas-renderer.ts` | Snapshot of draw order on a small map; pick tests rerun with this projection |
| M.4 | **Low-sun lighting.** Fixed sun azimuth; face shading from slope; cast shadows as darker hatched bands toward the anti-sun side. Deterministic from elevation only. Permanent-shadow hatching and eternal-light outlines kept on top. | `canvas-renderer.ts`, new `terrain-shading.ts` | Pure function tests (shade from neighbour elevations) |
| M.5 | **Chunk cache.** Pre-render terrain per chunk and zoom bucket to offscreen canvases (already noted as a later optimisation); invalidate on map change only. Fog, highlights and structures stay per frame. | `canvas-renderer.ts` | Cache key/invalidation unit tests |
| M.6 | **Upright structures.** Buildings drawn as standing silhouettes anchored at the hex centre (extend `building-shapes.ts`); construction stays dashed/faded, ghosts outline-only; depth-sorted with terrain. | `building-shapes.ts`, `art.ts` | Every `BuildingKey` has an upright shape (guard test) |
| M.7 | **Camera.** Rotate the view in 60° steps (Q/E keys and buttons, so keyboard-only play still works); pan/zoom unchanged; `fit` accounts for the projection. | `map-view.ts`, `game-ui.ts` | Unit tests for rotated pick; e2e keyboard shortcut |
| M.8 | **Settings.** "Map view: top-down / perspective" and "Grid: always / on hover" (option E), stored like the other settings; new keys in `en.json` and `it.json` in the same change. | settings module, `locales/*.json` | `check:locales`; e2e toggles both |
| M.9 | **Measure and decide.** Frame time on a mid-range laptop and a phone for both views, recorded in `docs/performance.md`; if Canvas 2D is not enough, open an ADR for option D. | `docs/performance.md`, maybe `docs/adr/0004-*.md` | — |

## 5. Risks

- **E2E specs that click the map** depend on screen positions; they must locate hexes through the projection (expose a
  test-only helper or keep top-down as the default in e2e until M.7).
- **Occlusion hides small hexes** behind peaks: the rotation (M.7) and the hover highlight drawn above everything mitigate it.
- **Contrast** of the shaded faces must be rechecked against the hatching and player colours (pending accessibility audit, 4.6).
- **Art scope creep:** this plan uses procedural shading and vector shapes only; illustrated terrain is a separate decision
  (`docs/art/style.md`).

## 6. Open questions for the owner

1. ~~Perspective view as the default, or opt-in at first?~~ Default.
2. ~~Is view rotation wanted, or a fixed camera?~~ Rotation, in 60° steps.
3. ~~Is option D (everything in Three.js) a goal for later?~~ Yes, later; it needs M.9 measurements and an ADR first.
