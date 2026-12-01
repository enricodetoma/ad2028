# Titan scenario plan — Phase 3 development

## Status (2026-12-02)

**Planned — design decisions locked (`§6`, 2026-12-02); nothing implemented yet.** Phase 2 (Mars) is complete in code and automated tests (`RULES_VERSION` = 10, `PROTOCOL_VERSION` = 2; see [`docs/mars-plan.md`](mars-plan.md)). This document plans **Phase 3 (Titan)**: a post-Mars outer Solar System phase grounded in empirical surface and atmospheric measurements from the **Huygens probe** (launched from **Cassini**, landed 14 January 2005) and the **Cassini orbiter**, designed to create a distinct cryogenic, zero-solar hydrocarbon gameplay loop (centered on a new 9th resource, `ResourceKind::Hydrocarbons`) without breaking Moon (Phase 1) or Mars (Phase 2) rules and baselines.

---

## 0. Scientific foundation (Cassini–Huygens empirical model → gameplay)

Unlike the airless Moon (Phase 1) and the thin-$\text{CO}_2$, solar-lit, iron-oxide desert of Mars (Phase 2), Titan is a **93.7 K (−179.5 °C) nitrogen–methane world under 1.45 bar of dense organic haze** with liquid hydrocarbon seas, solid water-ice bedrock, and a global subsurface water–ammonia ocean. Each mechanic in Phase 3 maps directly to Cassini–Huygens data:

| Cassini–Huygens finding (instrument) | Physical reality on Titan | Gameplay mapping in `ad2028` |
| --- | --- | --- |
| **Cryogenic water-ice bedrock** (`HASI`, `DISR`, `SSP`) | At ~94 K, $\text{H}_2\text{O}$ ice behaves like silicate bedrock; bright highlands and rounded 10–15 cm cobbles at the Huygens site are water ice shaped by methane runoff. Titan's air has essentially zero free or oxide-bound $\text{O}_2$. | `WaterIce` is abundant across `Highland` tiles instead of rare crater traps. With no $\text{CO}_2$ atmosphere for `MoxiePlant`, mining ice (`IceMiner`) and cracking it (`Electrolyzer`) is the **only** local source of breathable `Oxygen`. |
| **Damp organic-crust plains** (`SSP` penetrometer & `GCMS`) | Huygens landed on a flat plain (near Adiri / Shangri-La) whose crust yielded like wet sand/clay ("crème brûlée"). Probe heat vaporized **methane ($\text{CH}_4$)**, **ethane ($\text{C}_2\text{H}_6$)**, **acetylene ($\text{C}_2\text{H}_2$)**, **cyanogen ($\text{C}_2\text{N}_2$)**, **benzene ($\text{C}_6\text{H}_6$)**, and trace $\text{CO}_2$. | `Plain` tiles represent buildable damp alluvial organic plains with hydrocarbon seepage and cryogenic thermal-foundation needs (cryo-heating `Energy` upkeep). |
| **Liquid hydrocarbon lakes, seas & riverbeds** (`Cassini RADAR`, `VIMS`, `Huygens DISR`) | Polar basins (Kraken, Ligeia, Punga Maria, Ontario Lacus) and dendritic channels hold liquid $\text{CH}_4$–$\text{C}_2\text{H}_6$ with dissolved $\text{N}_2$ and evaporite rims. | New `Terrain::HydrocarbonSea = 5` (non-buildable for standard structures) and `DepositKind::HydrocarbonLake = 4` tapped by `MethaneHarvester` to extract raw liquid `Hydrocarbons` (`ResourceKind::Hydrocarbons = 8`, boosted during methane rain), feeding `TholinRefinery`, `TitanSpaceport`, and `AeroHub`. |
| **Equatorial tholin dunes** (`Cassini RADAR`, `VIMS`, `INMS`, `Huygens DISR`) | Photolysis of upper-atmospheric $\text{N}_2$ + $\text{CH}_4$ forms dark macromolecular organic polymers (**tholins**) that settle into vast equatorial linear dune fields (Shangri-La, Belet, Fensal). | New `DepositKind::TholinDunes = 5` on `Plain` tiles, processed by `TholinRefinery` (using `Hydrocarbons` + `Energy`) into structural carbon-polymer composites (`Minerals` substitute) and high-value organic feedstocks (`Credits`). |
| **Scarcity of native surface silicates & metals** (`Cassini Gravity/RSS`, `VIMS`) | Titan's rocky/metallic core sits beneath a ~50–100 km ice shell and global ocean; surface silicate/metal exposures are rare exogenous impact ejecta. | `DepositKind::Minerals` is **very scarce** on Titan (rare impact pockets near craters), forcing players to choose between expensive `Minerals` shipping (`TITAN_COST_PERMILLE`), contesting impact sites with `RegolithMine`, or building `TholinRefinery` polymer plants. |
| **Dense 1.45-bar $\text{N}_2$/$\text{CH}_4$ air & 0.138 g gravity** (`HASI`, `GCMS`) | ~94.2% $\text{N}_2$, ~5% $\text{CH}_4$, ~0.1–0.2% $\text{H}_2$ at ~1.45 bar and ~1/7 Earth gravity. Dense air eliminates explosive vacuum decompression risks (thermal insulation dominates) and makes rotorcraft flight (*Dragonfly*-class) and wind turbines highly effective. | `CryoTurbine` harvests dense-air winds (output *rises* during storms), and `AeroHub` operates rotorcraft survey sorties that expand Titan vision and ocean/surface telemetry. |
| **Near-zero surface sunlight** (`DISR`, `HASI`) | At ~9.5 AU (~1% solar flux) beneath thick orange photochemical haze, surface illumination is ~0.1% of Earth (~1–3 W/m²). | New `Light::DenseHaze = 3` (`solar_permille = 0`); **`SolarArray` is disabled on `LayerId::Titan`**. Power relies on lunar-fueled He-3 `Reactor`s, `CryoTurbine`s, and baseline `RtgArray`s. |
| **Active "methane-ological" weather cycle** (`Cassini ISS/VIMS/RADAR`, `Huygens DISR/GCMS`) | Convective methane clouds, rainstorms, flash fluvial runoff, and hydrocarbon squalls cycle methane between lakes and sky. | Deterministic `TitanWeather::{Haze, MethaneRain, CryoSquall}`: unlike Mars dust storms, storms **boost `CryoTurbine` and `MethaneHarvester`**, while **spiking cryogenic heating `Energy` upkeep**, **reducing surface vision during `CryoSquall`** (mitigated by `RadarOrbiter`), and **halting `TitanSpaceport` launches during `CryoSquall`**. |
| **Global subsurface $\text{H}_2\text{O}$–$\text{NH}_3$ ocean & cryovolcanism** (`Cassini Gravity/Libration`, `RADAR`) | Tidal flexing and libration indicate a global liquid water–ammonia ocean beneath the ice crust, with candidate cryovolcanic vents (Sotra Patera, Doom Mons). | New `DepositKind::CryoVent = 6` hosting `OceanDrill` to breach the crust, extract `Water`, and accumulate `titan_ocean_science` toward the `SubsurfaceOcean` victory goal. |

---

## 1. Design goals and hard constraints (`AGENTS.md` §4, §5, §9)

Every Phase 3 change must preserve the project invariants:

1. **Determinism (`crates/core`):** integer and fixed-point (`Permille` / `mul_div`) arithmetic only (`scripts/check-no-float.sh` must remain green). Single seeded `Pcg32` in `GameState` (`TITAN_SEED_SALT` independent stream so Moon `GOLDEN_MAP_2028_4P` and Mars maps stay bit-identical), `BTreeMap` iteration only, canonical order resolution `(phase, player_id, command_index)`. Any intentional golden hash update must be recorded explicitly.
2. **Language-agnostic core & i18n:** Rust emits stable enum codes/keys only — never prose. Every new key goes into `locales/en.json` and `locales/it.json` in the same change (`npm run check:locales`), using ICU plurals where needed.
3. **Host-authoritative multiplayer & fog of war:** `server/` relay stays completely stateless with respect to game rules. Host enforces Titan fog of war in `TitanView` (`titan_explored`) and `visible_events`, keeping `BUILD_MAX_RANGE <= VISION_RADIUS` at compile time (`AeroHub` increases vision/telemetry radius only, never `BUILD_MAX_RANGE`, so order rejections never leak hidden Titan hexes).
4. **Centralized content tables:** all Titan costs, weather tables, deposits, buildings, perks, and goals live in `crates/core/src/data/` (`const`/`match` tables); JSON in `data/` is reserved for scenarios (`data/scenarios/titan.json`).
5. **Saves, versioning, CSP, accessibility & bundle budgets:** replay saves (ADR 0001) and version bumps (ADR 0003) remain clean; zero inline `style` attributes in HTML/TS (CSSOM only via `web/src/dom.ts`); WCAG 2.2 AA (no colour-only or sound-only cues for haze, methane rain, squalls, hydrocarbon seas, or shortages); `scripts/check-bundle.mjs` budgets stay green (lazy-load `titan-terrain.webp` ≤ 25 KiB gzip and `titan-globe.webp` inside the lazy orbit chunk).

---

## 2. Architecture decisions (ADRs required before implementation)

Three short ADRs under `docs/adr/` lock the core design before Phase 3 rules code lands:

- **ADR 0007 — Phase 3 economy, `ResourceKind::Hydrocarbons`, zero-solar power, and Titan-local life support:**
  Add a 9th resource `ResourceKind::Hydrocarbons = 8` (`ResourceKind::COUNT = 9`, `Stock([i64; 9])`) as Titan's signature strategic resource (analogous to lunar `Helium3`), creating a genuine two-stage extraction → refining chain (`MethaneHarvester` → `Hydrocarbons` → `TholinRefinery` / `TitanSpaceport` / `AeroHub` / `OceanDrill`) handled natively by `Stock::covers()`. Hide the `hydrocarbons` row in the Phase 1/2 resource table (`web/src/game-ui.ts`) while `view.titan === null && stock.hydrocarbons === 0 && net.hydrocarbons === 0` so Phase 1/2 HUDs remain at 8 rows. Guard `rl/crates/ad2028-rl-env/src/obs.rs` (observation slots `11..19` / `19..27`) to iterate explicitly over the 8 Phase 1 resources so fixed tensor indices never collide when `COUNT = 9`. Record the deliberate `GOLDEN_SCRIPTED_GAME` hash update caused by `Stock::hash_into()` hashing 9 elements (while `GOLDEN_MAP_2028_4P` stays untouched). Isolate Titan life support (`Oxygen`, `Water`, `Food`, `Energy`) in `PlayerState::titan_life_stock` (`titan_last_net`, `titan_in_shortage`), seeded on `TitanArrived` and replenished only by local Titan production or explicit `Order::SendTitanSupply` pods (preferentially launched from Mars `MarsLaunchpad`, with lunar `Launchpad`/`MassDriver` fallback). Keep `Credits`, `Minerals`, `Propellant`, `Helium3`, and `Hydrocarbons` in the global strategic ledger (`PlayerState::stock`), with `TITAN_COST_PERMILLE` (e.g. `1750`‰) construction surcharge mitigated by `SaturnDepot` satellites and superpower perks. Disable `SolarArray` on `LayerId::Titan`; base Titan power on lunar `Helium3` (`Reactor`), `CryoTurbine`, and `RtgArray`. Define deterministic `Helium3` allocation between Mars and Titan `Reactor`s (Mars-then-Titan priority or proportional integer split with explicit UI shortage warning) when `Helium3` is scarce.
- **ADR 0008 — Mars → Titan unlock, Saturnian Pioneer perk, catch-up, and Grand Campaign victory:**
  Allow **any** player/team in `PlayerPhase::Phase2Complete` with the required launch capability (operational Mars `MarsLaunchpad` + lunar `Shipyard`, or `TITAN_SHIP_COST` in `Propellant`, `Minerals`, and `Helium3`) to execute `Order::LaunchTitanExpedition`. Grant the first team to complete Phase 2 (`state.titan_pioneers`, `Event::SaturnianPioneer`) concrete head-start perks (`TITAN_PIONEER_SHIP_PERMILLE = 750`, `TITAN_PIONEER_TRANSIT_DISCOUNT = 2` off `TITAN_TRANSIT_TURNS = 8`, `TITAN_PIONEER_LANDING_BONUS`). Add `PlayerPhase::{Phase3 = 4, Phase3Complete = 5}`, `TitanGoalId::{CryoFoothold = 0, HydrocarbonHub = 1, SubsurfaceOcean = 2}`, `Event::TitanCampaignWon`, and add `VictoryMode::{GrandCampaign = 3, TitanScenario = 4}` while keeping `VictoryMode::{FullCampaign = 0, Phase1Only = 1, MarsScenario = 2}` intact so existing Phase 1 and Mars regression baselines never change.
- **ADR 0009 — Titan surface terrain model, `Light::DenseHaze`, and multi-layer generalization:**
  Add `LayerId::Titan = 3`, `Terrain::HydrocarbonSea = 5` (utilizing the 6th cell of the 3×2 terrain atlas; never generated on Moon or Mars), `Light::DenseHaze = 3` (`solar_permille = 0`), and `DepositKind::{HydrocarbonLake = 4, TholinDunes = 5, CryoVent = 6}`. Factor common surface-layer helpers in `crates/core/src/turn.rs`, `economy.rs`, and `view.rs` so Moon, Mars, and Titan share one validated construction/demolition/contest/fog-of-war pipeline rather than triplicating code.

---

## 3. Tracks and dependency ordering

```
Track A (Foundations & map):   P3.1 ADRs & multi-layer core ─► P3.2 Titan mapgen (Cassini-Huygens) ─► P3.3 Titan fog of war
                                                                                                           │
Track B (Titan simulation):    P3.4 Methane weather & ocean meter ─► P3.5 Titan buildings & zero-solar LS  │
                                       │                                                                   │
                                       └─────────────────────────► P3.6 Goals, perks & Grand victory ◄─────┘
                                                                               │
                                                                               ▼
                                                                   P3.7 Deep-space transit, TitanOrbit & 3-layer link
                                                                               │
Track C (Scenario, AI & sim):  P3.8 Titan kits & scenario ────────► P3.9 AI Phase 3 ─► P3.10 Sim & balance (titan.md)
                                                                               │
Track D (Client, art & UX):    P3.11 Protocol, WASM & saves ──────► P3.12 Titan visuals (palette, atlas, models, weather)
                                                                               │
                                                                               ▼
                                                                   P3.13 3-layer HUD, Titan panels & Saturn orbit view
                                                                               │
                                                                               ▼
                                                                   P3.14 i18n (en/it), cryo-audio & WCAG 2.2 AA
                                                                               │
Track E (Tutorial & exit):     P3.15 Titan tutorial lesson & E2E ─► P3.16 Phase 3 acceptance & docs update
```

---

## 4. Deliverables (`P3.1`–`P3.16`)

| Step | Deliverable | Track | Needs |
| ---- | ----------- | ----- | ----- |
| P3.1 | ADRs 0007–0009, `LayerId::Titan`, shared surface-layer helpers, Titan orders | A | — |
| P3.2 | Dedicated Cassini–Huygens Titan map generator (`HydrocarbonSea`, `TholinDunes`, `CryoVent`, ice bedrock) | A | P3.1 |
| P3.3 | Titan fog of war (`titan_explored`, filtered `TitanView` & events, `AeroHub` vision) | A | P3.2 |
| P3.4 | Titan climate (`TitanWeather`: `Haze`/`MethaneRain`/`CryoSquall` & `titan_ocean_mapped`) | B | P3.2 |
| P3.5 | 7 Titan buildings, zero-solar `DenseHaze`, Titan-local life support, dual-layer He-3 handling | B | P3.1, P3.4 |
| P3.6 | Phase 3 goals (3), Saturnian Pioneer & superpower Titan perks, `GrandCampaign` victory | B | P3.4, P3.5 |
| P3.7 | `SendTitanSupply`, `OrbitalNode::TitanOrbit` (`RadarOrbiter`, `SaturnDepot`), 3-layer interaction | B | P3.5, P3.6 |
| P3.8 | `ScenarioKit::{TitanStart, TitanLesson}` & standalone Titan Scenario | C | P3.1, P3.6 |
| P3.9 | Phase 3 AI (`PlayerView`-only: zero-solar power, tholins, squalls, 3 goals) | C | P3.3, P3.7, P3.8 |
| P3.10 | Sim CLI `--mode grand\|titan`, Titan metrics & balance pass (`docs/balance/titan.md`) | C | P3.9 |
| P3.11 | `RULES_VERSION` (11) & `PROTOCOL_VERSION` (3), saves, WASM `rules()`, TS protocol | D | P3.7, P3.8 |
| P3.12 | Titan palette, `titan-terrain.webp` (6 cells), 7 3D building + 3 deposit models, weather overlay | D | P3.11 |
| P3.13 | 3-layer HUD switcher, Titan weather/ocean/goals panels, Three.js Saturn & `titan-globe.webp` | D | P3.11, P3.12 |
| P3.14 | Complete `en`/`it` locales, cryo-audio cues, WCAG 2.2 AA audit | D | P3.13 |
| P3.15 | Titan tutorial lesson (`data/scenarios/titan.json`) & Playwright E2E specs (`titan.spec.ts`) | E | P3.8, P3.14 |
| P3.16 | Phase 3 acceptance, manual playthrough & docs update | E | all |

### Track A — Foundations and Titan map

#### P3.1 ADRs, `ResourceKind::Hydrocarbons`, `LayerId::Titan`, and shared surface-layer refactor
- **Goal:** lock Phase 3 architectural decisions, add the 9th resource `Hydrocarbons` safely, and eliminate duplicated Moon/Mars order-resolution boilerplate before adding a third planetary surface.
- **Work:**
  - Write `docs/adr/0007-phase-3-economy.md`, `docs/adr/0008-titan-victory-and-perks.md`, and `docs/adr/0009-titan-terrain-and-layers.md`.
  - Add `ResourceKind::Hydrocarbons = 8` (`ResourceKind::COUNT = 9`, `ResourceKind::ALL`, `key() => "hydrocarbons"`) in `crates/core/src/resources.rs`; update `rl/crates/ad2028-rl-env/src/obs.rs` (observation slots `11..19` / `19..27`) to iterate explicitly over the 8 Phase 1 resources so fixed tensor indices stay intact, and record the deliberate `GOLDEN_SCRIPTED_GAME` hash update from hashing 9 `Stock` slots.
  - Extend `LayerId` in `crates/core/src/layer.rs` with `Titan = 3`, updating `LayerId::ALL`, `key()` (`"titan"`), and `is_surface()` (`Moon | Mars | Titan`).
  - Factor shared surface-layer validation, build-cost calculation, contest resolution (ADR 0002), and demolition refund helpers in `crates/core/src/turn.rs` so Mars and Titan share one parameterized surface pipeline.
  - Add `Order::{LaunchTitanExpedition, BuildTitan { kind, coord }, DemolishTitan { coord }, SendTitanSupply}` in `crates/core/src/orders.rs` (mapping construction orders to `OrderPhase::Construction` and expedition/supply orders to `OrderPhase::Logistics`).
- **Tests:** unit tests for `ResourceKind::Hydrocarbons`, `LayerId::Titan`, shared build/demolish/contest helper invariants across Mars and Titan, `Order::phase()` ordering, and `rl/crates/ad2028-rl-env` observation shape tests.

#### P3.2 Dedicated Cassini–Huygens Titan surface generator
- **Goal:** generate an authentic, balanced Titan surface map on an independent seeded stream (`TITAN_SEED_SALT`) without touching Moon (`GOLDEN_MAP_2028_4P`) or Mars map hashes.
- **Work:**
  - Create `crates/core/src/data/titan_mapgen.rs` and implement `generate_titan(seed, players) -> Option<LunarMap>` in `crates/core/src/layer.rs` (`TITAN_RADII`).
  - Add `Terrain::HydrocarbonSea = 5` (`is_buildable() == false`), `Light::DenseHaze = 3`, and `DepositKind::{HydrocarbonLake = 4, TholinDunes = 5, CryoVent = 6}` in `crates/core/src/map.rs`.
  - Model Titan's Huygens/Cassini surface layout deterministically:
    - Set every tile to `Light::DenseHaze`.
    - Carve connected liquid hydrocarbon basins/channels (`Terrain::HydrocarbonSea`) bordered by `DepositKind::HydrocarbonLake` shoreline/basin tiles.
    - Populate bright water-ice `Highland` tiles with abundant `DepositKind::WaterIce` bedrock (no `Helium3`, no `Geothermal`).
    - Populate flat damp organic `Plain` tiles with equatorial/lowland `DepositKind::TholinDunes`.
    - Place rare exogenous impact `DepositKind::Minerals` pockets near sparse craters (`CraterRim` / `Plain`), making raw silicates/metals genuinely contested.
    - Place `DepositKind::CryoVent` fractures on `Plain`/`Highland` boundaries.
  - Enforce fair-start invariants per seat: buildable `Plain`/`Highland` landing hex, guaranteed `WaterIce` and `HydrocarbonLake` within `BUILD_MAX_RANGE`, `TholinDunes` within short expansion range, `CryoVent` within balanced exploration range, and equidistant access to rare `Minerals` pockets.
- **Tests:** determinism tests (same seed ⇒ identical Titan `state_hash`, Moon `GOLDEN_MAP_2028_4P` and Mars maps unchanged), fairness invariant checks across 2–8 players and `TITAN_RADII`, and verification that `Terrain::HydrocarbonSea` never appears on Moon or Mars maps.

#### P3.3 Titan fog of war and exploration
- **Goal:** enforce host-authoritative fog of war (`AGENTS.md` §4.3) on the Titan surface layer.
- **Work:**
  - Add `titan_explored: Vec<bool>`, `titan_arrival: Option<u32>` to `PlayerState`, and `titan: Option<LunarMap>`, `titan_colonies: BTreeMap<PlayerId, HexCoord>`, `titan_structures: BTreeMap<HexCoord, Structure>` to `GameState` (all mixed into `state_hash()`).
  - Extend `GameState::update_vision()` to reveal `VISION_RADIUS` around own/allied Titan colonies and `titan_structures`, reduced by `TITAN_SQUALL_VISION_PENALTY` (1 hex) during `TitanWeather::CryoSquall` and boosted by `AERO_HUB_VISION_BONUS` around operational `AeroHub`s (or cancelled during squalls by an active `RadarOrbiter` at `TitanOrbit`). Keep `BUILD_MAX_RANGE <= VISION_RADIUS` intact at compile time.
  - Add `TitanView` (`tiles: Vec<Option<Tile>>`, `visible: Vec<bool>`, `row_starts: Vec<u32>`, visible colonies/structures) to `PlayerView` in `crates/core/src/view.rs` (`None` until `titan_arrival <= turn`).
  - Filter `TitanConstructionStarted`, `TitanConstructionCompleted`, `TitanStructureDemolished`, and `TitanHexContested` in `visible_events()`.
- **Tests:** `view.rs` tests verifying unexplored Titan tiles are `None`, rival Titan structures stay hidden outside vision, `CryoSquall` shrinks vision while `AeroHub`/`RadarOrbiter` restore or expand it, allied/teammate vision is shared, and order errors never leak hidden hexes.

### Track B — Titan simulation

#### P3.4 Titan weather ("methane-ological" cycle) and subsurface ocean meter
- **Goal:** model Titan's active methane weather and subsurface ocean exploration in pure integer/fixed-point arithmetic.
- **Work:**
  - Create `crates/core/src/data/titan_climate.rs` and `crates/core/src/titan_climate.rs`.
  - Add deterministic weather fields to `GameState` (hashed in `state_hash()`):
    - `titan_weather: TitanWeather` (`Haze = 0`, `MethaneRain = 1`, `CryoSquall = 2`)
    - `titan_weather_turns_left: u8`, `titan_weather_cooldown: u8`, `titan_active_turns: u32`
    - `titan_ocean_mapped: i64` (shared global ocean science/mapping progress analogous to `mars_atmosphere`)
  - Advance weather via `GameState::rng` after `TITAN_WEATHER_GRACE_TURNS` using bounded duration and cooldown tables:
    - `TITAN_TURBINE_PERMILLE = [1000, 1400, 1750]` (`CryoTurbine` generates *more* power in windier `MethaneRain` / `CryoSquall` turns).
    - `TITAN_HARVESTER_PERMILLE = [1000, 1250, 1350]` (`MethaneHarvester` gains higher hydrocarbon flow during rain/squalls).
    - `TITAN_HEATING_PERMILLE = [1000, 1250, 1600]` (cryogenic heating `Energy` upkeep increases during storms, punishing uninsulated colonies without `Reactor`/`CryoTurbine` power).
    - `CryoSquall` blocks orbital launches from `TitanSpaceport` and applies `TITAN_SQUALL_VISION_PENALTY` unless mitigated by `RadarOrbiter`.
  - Emit `Event::TitanWeatherChanged { weather, duration }` and `Event::TitanOceanMilestone { level }`.
- **Tests:** deterministic weather transition tests, turbine/harvester boost vs heating-upkeep spike checks, squall launch-block checks, and cooldown invariants.

#### P3.5 Titan buildings, zero-solar power, and Titan-local life support
- **Goal:** give Titan a distinct 94 K industrial ecology centered on water-ice cracking, methane harvesting, tholin synthesis, and non-solar power.
- **Work:**
  - Update `crates/core/src/state.rs` (`StructureKind` variants `19..=25`, preserving `0..=18` unchanged) and `crates/core/src/data/buildings.rs` (`available_on`, `TITAN_BUILDABLE`, `cost`, `build_turns`, `output`, `upkeep`, `allowed_on`):
    - **Reused on Titan (`available_on(k, LayerId::Titan)`):** `Outpost`, `Habitat`, `IceMiner` (water-ice bedrock), `Electrolyzer` (sole local `Oxygen` source), `Greenhouse` (`Food`), `RegolithMine` (rare impact `Minerals`), and `Reactor` (consumes lunar `Helium3` for high, weather-proof `Energy`).
    - **Explicitly excluded on Titan:** `SolarArray` (`solar_permille` returns `0` on `Light::DenseHaze`; `available_on(SolarArray, Titan) == false`), `MoxiePlant` (no atmospheric $\text{CO}_2$), `SabatierPlant`, `GeothermalPlant`, `MarsLaunchpad`, `AtmoProcessor`, and Moon-only heavy structures.
    - **7 new Titan-specific structures:**
      1. `MethaneHarvester = 19`: placed on `DepositKind::HydrocarbonLake` (including `HydrocarbonSea` shoreline/lake hexes); consumes `Energy`, extracts raw `Hydrocarbons` (scaled by `TITAN_HARVESTER_PERMILLE`).
      2. `TholinRefinery = 20`: placed on `DepositKind::TholinDunes`; consumes `Hydrocarbons` + `Energy` + minor `Water`, synthesizes carbon-polymer `Minerals` + `Credits` (solving Titan's native silicate scarcity).
      3. `CryoTurbine = 21`: buildable on `Plain`/`Highland`; zero upkeep, produces `Energy` scaled up by `TITAN_TURBINE_PERMILLE` during `MethaneRain`/`CryoSquall`.
      4. `RtgArray = 22`: buildable on `Plain`/`Highland`; high `Minerals` + `Credits` build cost, steady storm-proof baseline `Energy` (no `Helium3` needed, lower output per cost than `Reactor`).
      5. `AeroHub = 23`: *Dragonfly*-class rotorcraft base; consumes `Hydrocarbons` + `Energy`, expands Titan vision (`AERO_HUB_VISION_BONUS`) and adds passive `titan_ocean_science` / `Credits`.
      6. `OceanDrill = 24`: placed on `DepositKind::CryoVent`; consumes `Energy` + `Hydrocarbons` (or `Propellant`), produces `Water` and advances `titan_ocean_science` / `titan_ocean_mapped`.
      7. `TitanSpaceport = 25`: consumes `Hydrocarbons` + `Energy`, refines and exports Titan hydrocarbon `Propellant` to the Moon/Mars network (`TITAN_SPACEPORT_EXPORT`) and launches `TitanOrbit` satellites (blocked during `CryoSquall`).
  - Split Titan life support in `crates/core/src/economy.rs` per ADR 0007 (`titan_life_stock`, `titan_last_net`, `titan_in_shortage`, applying `TITAN_HEATING_PERMILLE` to Titan `Energy` upkeep). When a player operates `Reactor`s on both Mars and Titan and `Helium3` is insufficient for all of them, apply the deterministic allocation rule from ADR 0007.
- **Tests:** `available_on` & `allowed_on` tests (`SolarArray` rejected on Titan, `HydrocarbonSea` accepts `MethaneHarvester` only, `CryoVent` accepts `OceanDrill`), two-stage `Hydrocarbons` consumption stopping when `Hydrocarbons` runs out, `TITAN_HEATING_PERMILLE` storm upkeep tests, dual-layer He-3 allocation tests, and Moon/Mars surplus isolation tests.

#### P3.6 Phase 3 goals, Saturnian Pioneer & superpower perks, and Grand Campaign victory
- **Goal:** define a three-goal Titan endgame with asymmetric superpower strengths and clean separation from Phase 1/2 victory modes.
- **Work:**
  - Add `TitanGoalId` and `TitanGoalProgress` in `crates/core/src/goals.rs` (leaving `GoalId` `0..=3` and `MarsGoalId` `0..=2` untouched):
    1. `CryoFoothold = 0` (**Cryogenic Foothold**): operational `Habitat` + `IceMiner` + `Electrolyzer` + `Greenhouse` + power (`CryoTurbine` / `RtgArray` / `Reactor`), positive Titan `Oxygen`/`Water`/`Food`/`Energy` net balances, zero `titan_in_shortage`, and no `SendTitanSupply` arrival for `TITAN_FOOTHOLD_TURNS` consecutive turns.
    2. `HydrocarbonHub = 1` (**Hydrocarbon & Polymer Hub**): operational `MethaneHarvester` + `TholinRefinery` + `TitanSpaceport` completing the two-stage `Hydrocarbons` → refining/export loop and reaching `TITAN_PROPELLANT_EXPORT_TARGET` cumulative hydrocarbon `Propellant` exported.
    3. `SubsurfaceOcean = 2` (**Subsurface Ocean Breakthrough**): operational `OceanDrill` (and `AeroHub` survey support) reaching both personal `TITAN_OCEAN_PLAYER_TARGET` and global `titan_ocean_global_target(n_players)` (analogous to Earth climate / Mars terraforming shared milestones).
  - Add `PlayerPhase::{Phase3 = 4, Phase3Complete = 5}`, `state.titan_pioneers`, `state.titan_winners`, and `Event::{SaturnianPioneer, TitanFootholdEstablished, TitanGoalCompleted, Phase3Completed, TitanCampaignWon}`.
  - Add Titan perk methods on `Superpower` in `crates/core/src/data/superpowers.rs` for all 5 superpowers (keeping all existing Phase 1 and Phase 2 perk values bit-identical):
    - `Usa`: discounted `titan_ship_cost_permille` and `titan_supply_cost_permille`; bonus `AeroHub` / `OceanDrill` science yield.
    - `China`: `titan_build_turns_bonus` (offsets Titan construction time penalty) + faster `OceanDrill` build.
    - `Eu`: boosted `CryoTurbine` + `AeroHub` / `OceanDrill` science (`titan_science_permille`, reflecting ESA's Huygens heritage).
    - `India`: mitigated `TITAN_COST_PERMILLE` surcharge (`titan_cost_permille_bonus`) + `TholinRefinery` efficiency.
    - `PrivateConsortium`: boosted `MethaneHarvester` / `TholinRefinery` commercial yield (`titan_hydrocarbon_permille`) + extra Titan landing life-support buffer.
  - Implement `VictoryMode::{GrandCampaign = 3, TitanScenario = 4}` per ADR 0008.
- **Tests:** goal latching & streak reset tests, co-op team shared Titan unlock/victory tests, superpower perk tests, and verification that `Phase1Only` / `FullCampaign` / `MarsScenario` win conditions remain unchanged.

#### P3.7 Interplanetary transit, `TitanOrbit`, and Moon↔Mars↔Titan interdependence
- **Goal:** ensure Moon (He-3, Earth climate `Credits`), Mars (propellant/forward supply staging), and Titan (abundant hydrocarbon `Propellant` + `TholinRefinery` `Minerals`) form a coherent three-layer strategic triangle.
- **Work:**
  - Implement `Order::LaunchTitanExpedition` (`Phase2Complete` required, consumes `TITAN_SHIP_COST` in `Propellant`, `Minerals`, and `Helium3`, applies `SaturnianPioneer` & superpower discounts, arrives after `TITAN_TRANSIT_TURNS`).
  - Implement `Order::SendTitanSupply`: stages an emergency life-support pod from Mars `MarsLaunchpad` (`TITAN_SUPPLY_DELAY_MARS = 4`, lower propellant cost) if available, or falls back to a lunar `Launchpad`/`MassDriver` (`TITAN_SUPPLY_DELAY_MOON = 6`, higher cost); resets `foothold_streak` on arrival.
  - Extend `crates/core/src/data/orbit.rs` with `OrbitalNode::TitanOrbit = 7` and `SatelliteKind::{RadarOrbiter = 5, SaturnDepot = 6}`:
    - `RadarOrbiter`: cancels `CryoSquall` vision penalties and grants passive `titan_ocean_science` per turn.
    - `SaturnDepot`: reduces `TITAN_COST_PERMILLE` construction surcharge (capped) and expands `TitanSpaceport` export throughput.
    - Contested under ADR 0002 and sabotagable during `Relation::War`.
  - Keep Earth's `climate_penalty` reducing global `Credits` income in Phase 3 so laggards still influence leaders via climate or L1/Mars/Titan orbital sabotage.
- **Tests:** transit & catch-up tests, Mars-staged vs Moon-staged supply delivery tests, `TitanOrbit` slot contest & war sabotage tests, and 3-layer resource-loop integration tests.

### Track C — Scenario, AI, and balance

#### P3.8 Titan starting kits and standalone Titan Scenario
- **Goal:** make Titan immediately playable and testable in ~40–65 turns without playing 150+ Moon+Mars turns first.
- **Work:**
  - Extend `ScenarioKit` in `crates/core/src/data/kits.rs` with `TitanStart = 2` and `TitanLesson = 3`, plus `GameSetup::titan_scenario(seed, players)`.
  - `TitanStart` initializes Turn 1 with mature self-sustaining Moon & Mars bases (including `He3Extractor`, `SabatierPlant`, `MarsLaunchpad`, L1 `SolarShade`s), Phase 1 & Phase 2 goals marked complete, an arrived Titan colony per player (`PlayerPhase::Phase3`), and balanced starting strategic + Titan life-support stocks.
  - Expose `GrandCampaign` and `TitanScenario` in `crates/wasm/src/game.rs` and the New Game / Lobby UI in `web/`.
- **Tests:** replay save/load round-trips for `TitanStart` and `TitanLesson`, plus verification that `kit: None`, `MarsStart`, and `MarsLesson` produce unchanged hashes.

#### P3.9 Phase 3 AI strategy and difficulty levels
- **Goal:** make AI opponents play Phase 3 competently from `PlayerView` only (`crates/ai/src/lib.rs`).
- **Work:**
  - Extend `crates/ai/src/lib.rs` to:
    - Launch `Order::LaunchTitanExpedition` once `Phase2Complete` (both pioneers and catch-up seats).
    - Allocate build budgets across Moon, Mars, and Titan without abandoning lunar `He3Extractor` / `Credits` or Mars `MarsLaunchpad` support.
    - Build zero-solar Titan power (`CryoTurbine`, `RtgArray`, and `Reactor` when lunar `Helium3` net is positive) to survive `CryoSquall` heating spikes.
    - Establish `IceMiner` + `Electrolyzer` + `Greenhouse` + `Habitat` for `CryoFoothold`, prioritize `MethaneHarvester` (`Hydrocarbons` feedstock) before scaling `Hydrocarbons`-consuming structures (`TholinRefinery` on `TholinDunes`, `TitanSpaceport`, `AeroHub`, `OceanDrill`) to avoid resource stalls while overcoming scarce native `Minerals`, and scout `CryoVent` with `Outpost` / `AeroHub`.
    - Reserve `Order::SendTitanSupply` for genuine `titan_life_stock` emergencies; scale storm preparedness and multi-layer budgeting across `AiParams::{easy, normal, hard}`.
- **Tests:** deterministic AI decision tests across `PlayerView` snapshots (`Haze`, `MethaneRain`, `CryoSquall`, mineral/`Hydrocarbons` shortage, catch-up expedition) and full AI-vs-AI Titan completion tests.

#### P3.10 Sim CLI Phase 3 mode and balance pass
- **Goal:** measure and tune Titan pacing, weather pressure, He-3/`Hydrocarbons` flow, and superpower parity using `crates/sim`.
- **Work:**
  - Extend `crates/ai/src/selfplay.rs` and `crates/sim/src/lib.rs` with `--mode grand|titan` (alongside existing `phase1|full|mars`).
  - Record Phase 3 metrics: Titan arrival turn, turns from arrival to `CryoFoothold` / `HydrocarbonHub` / `SubsurfaceOcean` / win, Saturnian Pioneer vs non-pioneer win rate, superpower Titan win-rate parity, `MethaneRain` / `CryoSquall` counts, Titan shortages, `Reactor` He-3 starvation rate, and `Hydrocarbons` net/shortage rate.
  - Run large batches (`--games 500 --players 2,4,5 --difficulty easy,normal,hard`), tune `crates/core/src/data/` Titan tables until targets are met (40–65 turns in standalone `titan` mode, strict `hard < normal < easy` pacing, superpower mean finish spread ≤ 6 turns), document results in `docs/balance/titan.md`, and commit `docs/balance/titan-baseline.json` while verifying `docs/balance/baseline.json` and `docs/balance/mars-baseline.json` remain green.
- **Tests:** `ad2028-sim` schema & `--jobs 1` vs `--jobs 4` determinism tests, plus baseline checks for Phase 1, Mars, and Titan.

### Track D — Client, visuals, and audio

#### P3.11 Protocol, WASM API, saves, and golden hash
- **Goal:** expose Phase 3 cleanly across WASM and multiplayer boundaries (`AGENTS.md` §4.3, ADR 0003).
- **Work:**
  - Bump `RULES_VERSION` (`10 → 11` in `crates/core/src/data/rules.rs`) and `PROTOCOL_VERSION` (`2 → 3` in `crates/wasm/src/game.rs`, `web/src/protocol.ts`, `web/src/net-protocol.ts`).
  - Extend `crates/core/src/save.rs` order tokens (`T<kind>,<q>,<r>` for `BuildTitan`, `Z<q>,<r>` for `DemolishTitan`, `V` for `LaunchTitanExpedition`, `N` for `SendTitanSupply`) and add replay save/load + version-mismatch tests.
  - Record the updated `GOLDEN_SCRIPTED_GAME` hash (`Stock` now hashes 9 resources) and add a golden scripted grand-campaign test in `crates/core/src/tests.rs` (Phase 1 → Mars → Titan expedition → weather cycle → Titan victory).
  - Expose `titan_climate`, `titan_buildings`, `titan_goals`, and `valid_sites_titan` in `GameHandle::rules()` / `GameHandle` (`crates/wasm/src/game.rs`).
  - Add `'hydrocarbons'` to `RESOURCE_KEYS` in `web/src/protocol.ts`, update `Stock` test fixtures (`view-model.test.ts`, `events.test.ts`), and update `web/src/net-protocol.ts`, `web/src/host-coordinator.ts`, `web/src/net-session.ts`, and `docs/protocol.md`. Keep `server/` relay untouched.
- **Tests:** `cargo test --workspace`, `web/src/core-game.test.ts`, and `net-session` unit tests.

#### P3.12 Titan visual identity (palette, terrain atlas, 3D models, and weather overlay)
- **Goal:** make Titan's amber haze, water-ice highlands, tholin dunes, and liquid hydrocarbon lakes visually unmistakable while staying within bundle budgets and WCAG contrast rules.
- **Work:**
  - Add an original geometric SVG icon for `hydrocarbons` in `web/src/art.ts` (`ICONS`, tested in `web/src/art.test.ts`), distinct in silhouette from `water` and `propellant`.
  - Add `TITAN_TERRAIN_FILL` and warm amber-ochre atmospheric shading in `web/src/canvas-renderer.ts` and `web/src/relief.ts`:
    - `Plain`: dark organic-dusted ochre/brown lowlands.
    - `Highland`: pale blue-grey cryogenic water-ice bedrock.
    - `CraterFloor` / `CraterRim`: dark tholin-filled basins and icy-fractured rims.
    - `Peak`: bright frosted water-ice ridges.
    - `HydrocarbonSea`: deep glossy amber-indigo liquid surface with crisp shoreline highlight and subtle diagonal wave/liquid hatching (non-colour cue).
  - Generate an original MIT-licensed `web/src/assets/titan-terrain.webp` atlas (480 × 320, 3×2 grid using all 6 cells with `HydrocarbonSea` in cell 6), lazy-loaded behind the Terrain Textures setting and budgeted `titanTerrainGzipKiB: 25` in `scripts/check-bundle.mjs`; document its prompt and license in `docs/art/style.md`.
  - Add faceted 3D geometry (`web/src/building-models.ts`) and silhouettes (`web/src/building-shapes.ts`) for all 7 Titan buildings (`MethaneHarvester`, `TholinRefinery`, `CryoTurbine`, `RtgArray`, `AeroHub`, `OceanDrill`, `TitanSpaceport`) and the 3 new deposits (`HydrocarbonLake`, `TholinDunes`, `CryoVent`).
  - Render subtle orange photochemical haze, methane rain streaks, and squall wind veils on the Titan canvas during `MethaneRain` / `CryoSquall` (respecting `prefers-reduced-motion`).
- **Tests:** extend building-shape/model and resource-icon completeness guard tests in `web/` and run `npm run check:bundle`.

#### P3.13 Three-layer HUD, Titan weather/ocean/goals panels, and Saturn/Titan orbit view
- **Goal:** make managing Moon, Mars, and Titan clear without crowding Phase 1 or Phase 2 screens.
- **Work:**
  - Upgrade the layer switcher in `web/src/game-ui.ts` to `Moon` · `Mars` · `Titan` · `Orbit` with keyboard shortcuts and non-colour-only alert badges (shortage, active squall/storm, build completion) on inactive layers.
  - Filter the `hydrocarbons` row out of the resource table in `web/src/game-ui.ts` while `view.titan === null && stock.hydrocarbons === 0 && net.hydrocarbons === 0` so Phase 1 and Phase 2 screens keep their 8-row resource layout.
  - Update `web/src/view-model.ts`, `web/index.html`, and `web/src/events.ts` for Titan-local life support, Methane Weather badge + Cryo-Heating indicator, Subsurface Ocean progress bar (numeric + hatched pattern), 3 Titan Goal cards, Grand/Titan Victory dialog, and all new events / `RejectReason`s.
  - Extend lazy-loaded Three.js `web/src/orbit-view.ts` to render a schematic ringed **Saturn**, a lazily bundled `web/src/assets/titan-globe.webp` (equirectangular orange haze + dark polar seas), `OrbitalNode::TitanOrbit`, and Mars/Moon → Titan expedition & supply curves.
  - Enforce CSP rules strictly: zero inline `style` attributes (all dynamic styling through `web/src/dom.ts` CSSOM).
- **Tests:** `web/src/view-model.test.ts` and `web/src/events.test.ts` covering Titan life support, `Hydrocarbons` visibility/costs, weather states, ocean milestones, and all 3 Titan goals.

#### P3.14 Bilingual locales, cryo-audio cues, and accessibility pass
- **Goal:** 100% `en` and `it` translation parity, informative audio cues, and full keyboard/screen-reader accessibility.
- **Work:**
  - Update `locales/en.json` and `locales/it.json` simultaneously with `resource.hydrocarbons` (`"Hydrocarbons"` / `"Idrocarburi"`) and all Titan terrain, deposit, building, satellite, weather, ocean, goal, event, reject, tip, and scenario keys (accurate Cassini–Huygens terminology in both English and Italian, using ICU plurals).
  - Add synthesized Web Audio cues in `web/src/audio.ts` (methane squall alert, ocean drill breakthrough, Titan arrival) and an optional low crystalline/hydrocarbon ambient chord variation in `web/src/music.ts` (off by default, gesture-gated, never the sole signal).
  - Run an accessibility pass (axe-core, keyboard-only navigation across Moon↔Mars↔Titan↔Orbit, 360 px mobile layout, ARIA live-region announcements for weather shifts and Titan arrivals).
- **Tests:** `npm run check:locales`, `npm run lint`, `npm run typecheck`, `npm test`, and Playwright axe checks in `en` and `it`.

### Track E — Tutorial and exit

#### P3.15 Titan tutorial lesson and Playwright E2E suite
- **Goal:** teach Phase 3 interactively and verify single-player and online multiplayer Titan flows against the production build.
- **Work:**
  - Author `data/scenarios/titan.json` using `ScenarioKit::TitanLesson` from `P3.8` (teaching zero-solar power with `CryoTurbine`/`RtgArray`/`Reactor`, cracking bedrock `WaterIce` via `IceMiner` + `Electrolyzer`, extracting liquid `Hydrocarbons` with `MethaneHarvester` and refining polymers/propellant in `TholinRefinery`/`TitanSpaceport`, surviving a `CryoSquall`, and drilling `CryoVent` with `OceanDrill`), following `docs/translating.md`.
  - Verify `web/src/lessons.test.ts` plays `titan.json` to completion against the real WASM engine.
  - Add `tests/e2e/titan.spec.ts`: launch standalone Titan Scenario, switch across Moon/Mars/Titan/Orbit, build & demolish on Titan, verify `SolarArray` is excluded on Titan, inspect Methane Weather & Subsurface Ocean HUD, verify zero CSP violations under `web/public/_headers`, and run a 2-browser online Titan test against local `wrangler dev` confirming Titan fog of war holds between seats.
- **Tests:** `npm test` (including `lessons.test.ts`) and `npx playwright test --trace off`.

#### P3.16 Phase 3 acceptance
- **Goal:** verify every quality gate and update repository documentation before merging to `main`.
- **Acceptance criteria:**
  - [ ] All baseline checks in `AGENTS.md` §0 pass (`check-no-float.sh`, `cargo fmt`, `cargo clippy`, `cargo test --workspace`, `build:wasm`, `check:locales`, `lint`, `typecheck`, `vitest`, `build`, `check:bundle`, `check-licenses.mjs`, server tests, Playwright e2e).
  - [ ] Headless simulator (`ad2028-sim`) passes `docs/balance/baseline.json`, `docs/balance/mars-baseline.json`, and `docs/balance/titan-baseline.json` in `phase1`, `mars`, `titan`, and `grand` modes.
  - [ ] A human completes a standalone Titan Scenario and a Grand Campaign in the browser (single-player and online via relay) in both `en` and `it` with zero console or CSP errors.
  - [ ] `AGENTS.md`, `docs/extending.md`, `docs/art/style.md`, `docs/protocol.md`, and `CHANGELOG.md` updated for Phase 3.

---

## 5. Risks and mitigations

| Risk | Impact | Mitigation |
| ---- | ------ | ---------- |
| Three-layer cognitive overload (Moon + Mars + Titan at once) | Players miss life-support shortages or squall upkeep spikes on inactive layers | Add per-layer non-colour-only alert badges on the layer switcher (`P3.13`), keep Moon/Mars bases self-sustaining once Phase 1/2 complete, and offer standalone `TitanScenario` (`P3.8`). |
| Three-map `PlayerView` WebSocket payload growth online | Larger frames or relay message-cap pressure | Keep `TITAN_RADII` compact, enforce `titan_explored` fog of war (`P3.3`), and verify frame sizes in `tests/e2e` and soak checks. |
| Bundle size budget (`titan-terrain.webp`, `titan-globe.webp`, 7 new 3D models) | Breaching CI `scripts/check-bundle.mjs` limits | Lazy-import `titan-terrain.webp` (≤ 25 KiB gzip) and bundle `titan-globe.webp` inside the lazy Three.js chunk; enforce a dedicated budget line in `check-bundle.mjs`. |
| Helium-3 bottleneck starving both Mars and Titan `Reactor`s | Simultaneous power collapses across two outer colonies | Define deterministic He-3 allocation in ADR 0007, ensure `CryoTurbine` + `RtgArray` provide viable non-He-3 Titan power (`P3.5`), and track He-3 starvation in `ad2028-sim` (`P3.10`). |
| `RULES_VERSION` churn & Phase 1/2 baseline drift | Breaking existing Phase 1 / Mars balance baselines | Keep Phase 1/2 rules, `VictoryMode::FullCampaign`, and existing superpower perks untouched; isolate Titan generation with `TITAN_SEED_SALT` (`P3.2`) and gate on all three baselines in CI (`P3.10`). |
| `ResourceKind::COUNT = 9` coupling (`rl/.../obs.rs`, golden hash, Phase 1/2 HUD) | Silent tensor slot overwrite in `obs.rs` (`11..19`/`19..27`), golden hash mismatch, or empty `Hydrocarbons: 0` row in Phase 1/2 UI | Iterate explicit 8 Phase 1 resources in `rl/crates/ad2028-rl-env/src/obs.rs`, update `GOLDEN_SCRIPTED_GAME` deliberately in `P3.1`/`P3.11`, and filter `hydrocarbons` in `web/src/game-ui.ts` while `view.titan === null` and balances are zero. |
| Duplicated surface logic across Moon, Mars, and Titan | Divergent validation bugs or fog-of-war leaks | Factor shared surface-layer helpers in `P3.1` (`turn.rs`, `economy.rs`, `view.rs`) before adding Titan rules. |

---

## 6. Design decisions for the owner

Status: **decided (2026-12-02).** All seven choices below are confirmed and ready for `P3.1` implementation when requested:

| # | Question | Decision |
| - | -------- | -------- |
| 1 | **Resource model:** keep the existing 8 `ResourceKind`s or add a 9th `ResourceKind::Hydrocarbons`? | **Add 9th `ResourceKind::Hydrocarbons = 8` (`COUNT = 9`):** models Titan's liquid methane/ethane extraction (`MethaneHarvester`) → refining (`TholinRefinery`, `TitanSpaceport`, `AeroHub`, `OceanDrill`) cleanly via `Stock`, with `game-ui.ts` hiding the row in Phase 1/2 (`view.titan === null && stock === 0 && net === 0`) and `rl/.../obs.rs` guarded on the 8 Phase 1 resources. |
| 2 | **Terrain model:** add `Terrain::HydrocarbonSea = 5` or reuse `CraterFloor`? | **Add `Terrain::HydrocarbonSea = 5`:** uses the 6th slot of the 3×2 terrain atlas, cleanly separates liquid seas from solid impact basins, and stays off Moon/Mars maps. |
| 3 | **`VictoryMode` semantics:** add `GrandCampaign = 3` + `TitanScenario = 4`, or change `FullCampaign` to end on Titan? | **Keep `FullCampaign` as Moon→Mars and add `GrandCampaign` + `TitanScenario`:** preserves existing Mars campaign behavior and regression baselines while offering the full 3-phase arc and a quick Titan match. |
| 4 | **Solar power on Titan:** completely disable `SolarArray` (`Light::DenseHaze`), or allow a weak 100‰ trickle? | **Disable `SolarArray` on Titan:** matches Cassini–Huygens ~0.1% surface sunlight and makes `CryoTurbine`, `RtgArray`, and lunar He-3 `Reactor`s central to Titan's identity. |
| 5 | **He-3 allocation when `Helium3` runs short across Mars and Titan `Reactor`s:** prioritize one planet or split proportionally? | **Deterministic proportional or Mars-then-Titan priority with clear UI warning:** lock the exact integer rule in ADR 0007 so `ad2028-sim` and players never hit surprise order-dependent starvation. |
| 6 | **Origin of `SendTitanSupply` pods:** require Mars `MarsLaunchpad`, or also allow lunar launchers? | **Prefer Mars `MarsLaunchpad` (4 turns, cheaper propellant) with lunar fallback (6 turns, higher cost):** keeps Mars strategically relevant during Phase 3 without soft-locking players whose Mars launcher was demolished. |
| 7 | **Orbital schematic (`orbit-view.ts`):** show Saturn + rings + `TitanOrbit` on a schematic outer track in the same scene, or use a separate system view toggle? | **Same Three.js schematic on an outer track:** reuses existing camera/node selection (`Moon` / `L1–L5` / `Mars` / `Saturn–Titan`) with minimal bundle growth. |
