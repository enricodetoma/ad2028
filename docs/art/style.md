# Art and audio style (Stage 4 steps 4.8–4.10)

All art and audio in the game is **original work made for this repository and licensed MIT** like the code. There are no third-party assets,
so there is nothing to attribute beyond the libraries listed on the credits page. If outside assets are ever added, record author, source and
license per file in `assets/LICENSES.md` and keep them compatible with an MIT project (CC0 or CC BY 4.0 at most).

## What exists

- **Map:** hexes drawn on Canvas 2D (`canvas-renderer.ts`); terrain by grey ramps and elevation shading, permanent shadow hatched, eternal light a bright inner ring, deposits as
  distinct shapes (diamond ice, triangle He-3, square minerals), structures as one silhouette per kind (`building-shapes.ts`) in the owner's colour.
- **Icons and emblems:** `web/src/art.ts` draws an emblem per superpower and an icon per resource as small SVGs.
- **Sound effects:** `web/src/audio.ts`, short synthesised beeps.
- **Music:** `web/src/music.ts`, a generative ambient loop (four slow pad chords).

## Principles

- **Meaning never rests on colour alone:** every colour cue has a shape, a pattern or text (climate meter hatched and numeric, buildings by silhouette, sounds repeated in the log).
- Lunar palette: cold greys for regolith, deep blue-black for shadow, warm yellow (`#ffe066`) for light and emphasis, one hue per player (`PLAYER_COLORS`).
- Icons live on a 24×24 grid, 1 px dark outline, simple geometry; they are decorative (`aria-hidden`) and always sit next to their text.
- Everything is vector or synthesised, so it scales to any UI size and costs no download.

## Limits (honest)

This is a coherent original set made by an engineer, not the work of an artist: the terrain has no textures or illustrations, there are no animations beyond the
tutorial highlight, no character or key art, and the music is a minimal drone loop. Replacing any piece with commissioned work only needs to keep the same
function and licensing rules above.
