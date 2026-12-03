# Art and audio style (Stage 4 steps 4.8–4.10)

All art and audio in the game is **original work made for this repository and licensed MIT** like the code. There are no third-party assets,
so there is nothing to attribute beyond the libraries listed on the credits page. If outside assets are ever added, record author, source and
license per file in `assets/LICENSES.md` and keep them compatible with an MIT project (CC0 or CC BY 4.0 at most).

## What exists

- **Map:** hexes drawn on Canvas 2D (`canvas-renderer.ts`); terrain by grey ramps and elevation shading, permanent shadow hatched, eternal light a bright inner ring.
  Deposits use faceted ice shards and mineral outcrops that turn with the camera. On occupied hexes, a smaller model sits beside the structure.
  All building kinds use prototype faceted 3D geometry
  (`building-models.ts`) projected with the map camera. Ceramic, photovoltaic silicon, cast steel and painted metal follow the model faces.
  Each metal or ceramic face samples a stable area of its material. Solar panels use the full photovoltaic pattern.
  A fixed world-space light shades the faces and casts shadows onto explored hex tops at their respective elevations. Drafted orders use silhouettes
  (`building-shapes.ts`).
- The **lunar terrain prototype** contains five static grayscale materials for the plain,
  highland, crater floor, crater rim and peak, in terrain code order. The renderer blends them into each known lunar hex's top face at playable zoom levels.
  The textures follow the map camera in both perspective and top-down views. Settings → Terrain textures (experimental) switches between the
  two looks during a game. [Texture atlas](../../web/src/assets/lunar-terrain.webp)
- **Icons and emblems:** `web/src/art.ts` draws an emblem per superpower and an icon per resource as small SVGs.
- **Sound effects:** `web/src/audio.ts`, short synthesised beeps.
- **Music:** `web/src/music.ts`, a generative ambient loop (four slow pad chords).

## Principles

- **Meaning never rests on colour alone:** every colour cue has a shape, a pattern or text (climate meter hatched and numeric, buildings by silhouette, sounds repeated in the log).
- Lunar palette: cold greys for regolith, deep blue-black for shadow, warm yellow (`#ffe066`) for light and emphasis, one hue per player (`PLAYER_COLORS`).
- Icons live on a 24×24 grid, 1 px dark outline, simple geometry; they are decorative (`aria-hidden`) and always sit next to their text.
- Icons and emblems are vector, audio is synthesised, and the lunar terrain prototype is a compact WebP downloaded when the renderer can use it.

## Lunar texture source

The built-in ImageGen tool generated the prototype atlas with the prompt below. The WebP asset was resized to 480 × 320 pixels.

> Use case: stylized-concept. Create a single prototype texture atlas for a lunar hex strategy game: five distinct grayscale terrain materials in a
> strict 3-column by 2-row equal-cell grid, landscape 3:2. Top row left to right: fine dusty regolith plain with scattered rounded pebbles and small impact
> pocks; coarse highland with clusters of broken angular rock; compact shadowed crater floor with fine dust and subtle shallow micro-impacts. Bottom row
> left to right: crater rim with striated, fractured bedrock and scree; exposed summit with broad sharp interlocking rock facets; unused cell flat medium
> gray. Exact straight cuts at x thirds and y halfway, no borders or gutters. Each swatch fills its entire cell, photographed directly overhead at the same
> scale, texture maps with diffuse neutral lighting, no dominant directional shadows or strong gradients. Aim for realistic lunar geology with readable
> broad features at small game tile sizes. No ground plane perspective, no hexagons, no sky, no horizon, no vegetation, no text or graphic labels.
> The game supplies its own palette, elevation, lighting, and resource icons.

## Building texture source

The built-in ImageGen tool generated the material atlas, encoded as a 160 × 160 WebP. [Building atlas](../../web/src/assets/building-materials.webp)

> Create one square 2×2 game-material atlas, four equal edge-to-edge swatches, no borders. Upper left is pale ceramic-coated aluminum with panel seams, flush rivets and subtle lunar abrasion. Upper right is dark desaturated graphite-blue crystalline photovoltaic silicon with tiny silver busbars. Lower left is medium gray rough cast steel, small scratches and machined ribs. Lower right is ochre industrial powder-coated metal with worn speckling. Orthographic straight-down flat albedo scans with even diffuse light, no cast shadows, no perspective, no text.

## Mars surface and orbital art

The Mars surface uses a separate, lazily loaded 480 × 320 WebP atlas with the same terrain order as the Moon.
The landing colony, MOXIE, Sabatier plant, geothermal plant, reactor, launchpad and atmosphere processor use the existing building material atlas.
Mars has a distinct geothermal outcrop and two static dust veils for regional and global storms.
The orbital view displays a textured globe and a schematic transfer curve ending at the Mars orbit marker.

The built-in ImageGen tool created the two original texture assets under the same license as the rest of the game.
[Surface atlas](../../web/src/assets/mars-terrain.webp) · [Orbital globe texture](../../web/src/assets/mars-globe.webp)

> Create one 3:2 square-cell texture atlas for an original Mars strategy game. Strict equal 3 columns by 2 rows, no gaps, no letters. In reading order: flat fine rusty windblown Martian sand with ripples; fractured rocky highlands and scattered basalt; dusty impact crater floor with compact grains and shallow pocks; broken layered crater rim with scree; exposed scoured summit bedrock with large facets; a neutral blank swatch. All are orthographic straight-down seamless-looking albedo samples, evenly illuminated, no strong cast shadows, no white borders. Aim for realistic broad visible textures for small hex tiles. Desaturated dusty red ochre to black-brown, not saturated orange.

> Photorealistic stylized Mars planetary surface albedo map for a sphere in a strategy game, 2:1 equirectangular whole-planet texture, directly mapped from longitude and latitude. Flat rectangle filled edge to edge, no sphere, no black, no atmosphere or labels, diffuse neutral illumination, no baked global shadow. Rust-red desert with broad dark basalt provinces, soft pale polar caps at very top and bottom, subtle impact craters, hint of a great off-equator canyon system. Left and right edges match seamlessly. Grounded natural muted ochre and oxide colors; robust readable broad patches at small scale.

## Titan surface and orbital textures

The built-in ImageGen tool created both textures for this repository under the MIT license. The 480 × 320 surface atlas uses six 160 × 160 cells in terrain code order. The top row is Plain, Highland and CraterFloor. The bottom row is CraterRim, Peak and HydrocarbonSea. The sea uses diagonal ripples to distinguish it from solid terrain. The 384 × 192 equirectangular globe matches the Mars texture dimensions and depicts Titan's amber haze and polar seas.

[Surface atlas](../../web/src/assets/titan-terrain.webp) · [Orbital globe texture](../../web/src/assets/titan-globe.webp)

> Use case: stylized-concept. A production game texture atlas for the Titan hex map in A.D. 2028. Landscape with a strict 3:2 canvas, exactly three equal columns by two equal rows of square materials with hard boundaries at exact thirds and half. All six cells fill straight to their edges without gutters, spacing, captions or frames. Reading order: upper left dark warm ochre-brown lowland coated in organic dust with broad shallow wind ripples; upper center pale blue-grey cryogenic water-ice highland, broad fractured plates; upper right dark warm-brown tholin-filled crater floor with fine compact matte granules and a few shallow pocks; lower left broken icy crater-rim scree, chunky angular fractures and alternating cool grey and dirty amber rubble; lower center brighter pale silver-blue frosted ice bedrock with bold irregular ridges; lower right very dark amber-indigo liquid methane sea, extremely subdued parallel diagonal ripples as a readable material cue, liquid only all the way to the cell edges. Orthographic straight-down flat albedo, even diffuse light, broad patterns readable at small scale, muted colors, no strong directional shadows. No perspective, icons, hex boundaries, coastline, structures, sky, typography or watermark.

> Use case: stylized-concept. Create a 2:1 full-bleed equirectangular texture map of Saturn's moon Titan for the A.D. 2028 orbital globe. The entire rectangular canvas is a longitude-latitude map for wrapping directly on a sphere. Titan is covered in soft muted golden-amber and ochre photochemical haze with broad low-contrast swirls and subtle brown water-ice terrain and equatorial dune provinces barely visible underneath. Near the upper edge place several dark, branching methane seas with irregular shorelines in a north polar grouping; a smaller isolated southern polar lake near the lower edge. Keep the lakes readable against the ochre haze at thumbnail scale. Uniform diffuse albedo with no baked day-night terminator, limb lighting, sphere preview, rings, labels, grid, borders, black backdrop, or stars. Match the left and right edges in color and texture for seamless horizontal wrap and keep the extreme pole rows consistent across longitude. This is a stylized game texture.

## Ceres and Europa illustrations

The [384 × 384 WebP atlas](../../web/src/assets/odyssey-icons.webp) contains 16 cells for the ten new buildings and six objectives. The build menu and the objectives panel use these decorative images beside their existing text. The map uses the faceted building models. The browser requests the atlas when an illustrated item is displayed.

The built-in ImageGen tool generated the atlas from this prompt:

> Use case: stylized-concept. Create ONE square sprite atlas for the original A.D. 2028 space strategy game, precisely a 4 columns by 4 rows grid of sixteen equal square cells, reading order specified below. All 16 cells are immediately adjacent with boundaries at exact quarters, each with a perfectly flat nearly-black navy background (#101927), generous internal padding at least 16%, and one centered compact subject per cell, never touching any grid boundary. Do not draw any visible grid, border, letters, text, insignia, captions or numbers. Grounded near-future space hardware and geography, stylized bevelled 3D game UI miniatures, clear silhouettes readable at 40px, upper-left lighting, clean industrial forms, cool silver and slate panels, amber accents for Ceres and cyan accents for Europa, high contrast on navy. Row 1 LEFT TO RIGHT: (1) Ceres brine extractor, low octagonal drill pump with twin ochre pipes over white carbonate crust; (2) Ceres organic clay lab, squat twin glass assay chambers and rust clay core rack; (3) Ceres solar concentrator, one large upward-facing elliptical silver mirror dish aimed at a tiny central receiver; (4) Ceres Belt drydock, broad orange skeletal assembly gantry with compact horizontally suspended shuttle. Row 2 LEFT TO RIGHT: (5) Europa ice-vault habitat, armoured bunker doorway embedded in an icy slab; (6) Europa radiolysis collector, upright cylindrical tanks with twin comb-like ice collecting electrodes; (7) Europa tidal harness, steel piston bridge spanning a jagged reddish ice crack; (8) Europa cryobot dock, tall gantry holding a vertical torpedo-shaped drill over blue ice shaft. Row 3 LEFT TO RIGHT: (9) Europa astrobiology lab, white hexagonal clean-room module with bright cyan sample airlock; (10) Europa Jovian launchpad, vertical white uncrewed probe beside a low tower on an angular pad; (11) Ceres foothold objective emblem, a cluster of three habitat domes inside a dark asteroid crater; (12) Ceres Belt stepping stone objective emblem, two small asteroid bodies linked by a single amber navigation arc and a tiny cargo craft. Row 4 LEFT TO RIGHT: (13) Ceres prebiotic survey objective emblem, ochre faceted clay sample under a silver magnification lens; (14) Europa shielded sub-ice colony objective emblem, an illuminated miniature habitat protected below a thick ice cross-section; (15) Europa Jovian infrastructure objective emblem, a small antenna and fuel gantry connected by a glowing line under a tiny banded Jupiter disc; (16) Europa ocean life search objective emblem, a deep blue ocean section with a tiny descending sensor and a magnified sample bubble. Treat rows and columns as strict logical cell boundaries and maintain consistent centered icon scale across all sixteen subjects. Deliver a single 1:1 composite PNG.

## Enceladus and Pluto illustrations

The [384 × 288 WebP atlas](../../web/src/assets/interstellar-icons.webp) contains five spacecraft, four Pluto buildings and three Pluto objectives. The launch panel, build menu and objectives panel display the artwork alongside their localized labels. The surface map uses faceted building and deposit models. The orbital view uses procedural globes, south-polar plumes and the Pluto–Charon departure trajectory.

The built-in ImageGen tool generated the atlas from this prompt:

> Create one landscape 4-column × 3-row sprite atlas for A.D. 2028, an original near-future space strategy game. Twelve centered miniatures, exactly equal square cells, strict cell boundaries at quarters and thirds, generous padding on every side, all with identical flat nearly black navy (#101927) backgrounds. No borders, lettering, emblems or numbers. Clean industrial bevelled sci-fi hardware and distinct silhouettes readable at 40px, upper-left lighting. Row 1: Enceladus plume skimmer spacecraft with a wide scoop; Enceladus cylindrical refueling depot with three white tanks and docking arms; Enceladus plume spectrometer spacecraft with one extended sensor boom; Charon optical relay with a large silver laser telescope on gimbals. Row 2: Solar Gravitational Lens precursor spacecraft with petal-shaped telescope shield; Pluto glacier extractor with a heavy ice auger over cream nitrogen ice; Pluto cryo-caldera tap with paired stainless-steel pipes over a cryovolcanic fissure; Pluto Kuiper beacon with a high terrestrial optical laser mast. Row 3: Pluto interstellar drydock, open rectangular gantry assembling a long uncrewed ark; Kuiper outpost objective, three warm habitat domes on a bright glacier; astrobiology synthesis objective, five small sample vials surrounding a central lit analytical core; beyond the Solar System objective, bright ascending interstellar craft following a narrow arc beyond two small planets. Use cool ice-blue accents for Enceladus and cream, muted pink and burnt orange for Pluto. Each cell has ONLY its specified subject.

## Limits (honest)

The lunar materials and building models are for visual playtesting. The raised side walls use procedural shading, and the music is a
minimal drone loop. Replacing any piece with commissioned work only needs to keep the same function and licensing rules above.
