# Solar Odyssey expansion plan — Ceres, Europa, Enceladus & Pluto

## Status (2026-12-03)

**E3 and E4 are implemented (`RULES_VERSION` = 14, `PROTOCOL_VERSION` = 5).** Enceladus is accessible in the Europa and Pluto scenarios. The Pluto–Charon scenario tests the interstellar departure with the four earlier research pillars already complete. The [illustrations](art/style.md#enceladus-and-pluto-illustrations) cover its new buildings, spacecraft and objectives. See the [Pluto simulation baseline](balance/pluto-baseline.json). The campaign-wide balance, tutorials and acceptance work are tracked in E5. The superpowers were rebalanced for Mars, Titan, Ceres and Europa at `RULES_VERSION` 15 (machine players only); see the [rules-15 change](balance/superpowers.md#change-at-rules_version-15-2026-12-03).

> [!IMPORTANT]
> **Explicit Multi-Agent Scope Boundaries (Confirmed 2026-12-03):**
> 1. **RL code boundary (develop & unit-test only — DO NOT run training):** During implementation, we **will develop, compile, and unit-test** the RL environment and Python training-interface code updates (`rl/crates/ad2028-rl-env/src/{obs.rs, actions.rs, env.rs, plan.rs, vec_env.rs}` and `rl/ad2028_rl/{env.py, model.py, train.py, eval.py}`, plus YAML configs and shape/parity unit tests) to support `ResourceKind::COUNT = 10` (`BioData`) and the new outer-system layers/scenarios. We will **NOT** execute RL training, BC/PPO campaigns, or hyperparameter sweeps — a separate RL agent will run those afterward.
> 2. **Graphics assets boundary (NO image assets — procedural rendering + hooks only):** During the initial engine implementation, **NO graphics assets** (no `.webp` terrain atlases such as `ceres-terrain.webp`, `europa-terrain.webp`, `pluto-terrain.webp`; no globe textures; no custom illustrations or external raster images) will be created or generated, because another dedicated graphics agent will produce them afterward. Implementation will ship only procedural Canvas 2D palettes, non-colour-only terrain hatching/patterns, procedural 3D geometric building/deposit shapes (`building-models.ts`, `building-shapes.ts`), procedural Three.js spheres/rings/plumes in `orbit-view.ts`, a geometric SVG resource icon for `bio_data` (`art.ts`), and clean lazy-load asset-slot hooks ready for the graphics agent.

---

## 0. Heliocentric & mission progression order

The Solar Odyssey campaign orders destinations outward from the Sun along realistic orbital-transfer staging from cislunar space to the Kuiper Belt:

| Order | Body | Distance | Role in Campaign | Map Representation | Status |
| :---: | --- | :---: | --- | --- | --- |
| 1 | **Moon** | 1.00 AU | Cislunar base, He-3 mining, L1 Solar Shield, Cislunar Shipyard | Hex surface (`LayerId::Moon`) | Implemented |
| 2 | **Mars** | 1.52 AU | First self-sufficient world, Sabatier propellant, terraforming | Hex surface (`LayerId::Mars`) | Implemented |
| 3 | **Ceres** | **2.77 AU** | Main Belt low-gravity stepping stone, brines/metals/organics, outer-system drydock | Hex surface (`LayerId::Ceres`) | Standalone scenario implemented (`E1`) |
| 4 | **Europa** | **5.20 AU** | Jovian radiation-shielded ocean outpost, tidal/radiolytic industry, primary life search | Hex surface (`LayerId::Europa`) | Standalone scenario implemented (`E2`) |
| 5 | **Enceladus** | **9.54 AU** (inner Saturnian orbit, 238,000 km) | **Refueling Station ONLY** — Tiger Stripe plume skimming, cryo-propellant gateway to Titan/Pluto, passive hydrothermal spectrometry | **Orbital refueling node ONLY** (`OrbitalNode::EnceladusRefuel` — no hex map) | Implemented in orbit (`E3`) |
| 6 | **Titan** | 9.54 AU (outer Saturnian orbit, 1.22M km) | Dense-atmosphere hydrocarbon & tholin hub, subsurface water–ammonia ocean | Hex surface (`LayerId::Titan`) + Astrobiology Pillar 4 hook | Implemented (+ `E3` hook) |
| 7 | **Pluto & Charon** | **~39.5 AU** | Kuiper Belt deep-freeze outpost, Charon-locked optical relay, SGL telescope & interstellar launchpad | **New hex surface** (`LayerId::Pluto`) + `OrbitalNode::CharonL1` | Standalone scenario implemented (`E4`) |

**Why Enceladus precedes Titan:** Both orbit Saturn (~9.54 AU), but Enceladus has a tiny gravity well (0.011 g) and vents water vapor, $\text{H}_2$, and organics directly into Saturn's E-ring. Modeling Enceladus **strictly as an orbital refueling & plume-skimming station** matches SpaceX's 2017 IAC refueling architecture, creates a contested Saturnian "gas station" soft gateway before committing to Titan's dense atmosphere, and avoids adding unneeded hex-map micromanagement.

---

## 1. Scientific foundations → gameplay mapping

### 1.1 Ceres (2.77 AU) — *Main Belt Stepping Stone*

Grounded in **NASA Dawn** (2015–2018) and Herschel observations:

| NASA Dawn / Herschel finding | Physical reality on Ceres | Gameplay mapping in `ad2028` |
| --- | --- | --- |
| **~940 km dwarf planet, ~0.029 g gravity** | ~35% of Main Belt mass, ~25% water by mass, escape velocity 0.51 km/s (vs. Mars 5.0 km/s), abundant belt silicates/metals. | **Strategic stepping stone:** building a `BeltDrydock` on Ceres exploits 0.029 g to cut `Propellant` and `Minerals` shipping surcharges (`CERES_STAGING_DISCOUNT`) for Europa, Enceladus, Titan, and Pluto expeditions. |
| **~13% Earth solar flux (~178 W/m²)** | Weak inner-belt sunlight requires large concentrators rather than standard panels. | New `Light::DimSolar = 4` (`solar_permille = 200`): standard `SolarArray`s yield minimal baseline power; `SolarConcentrator`s recover steady fuel-free `Energy`. |
| **Occator Crater (*Cerealia Facula*)** | Bright sodium-carbonate and ammonium-salt evaporite domes fed by a deep regional liquid brine reservoir tens of km down. | New `DepositKind::BrineFacula`: tapped by `BrineExtractor` for `Water` + carbonate/salt `Minerals` + `BioData` (**Astrobiology Pillar 1** brine assays). |
| **Ernutet Crater** | Indigenous aliphatic organic molecules bound to ammoniated phyllosilicate clays. | New `DepositKind::OrganicClay`: worked by `OrganicClayLab` for ammonia-boosted `Food` + `BioData` (**Astrobiology Pillar 1** prebiotic-chemistry assays). |
| **Ahuna Mons** | 4 km tall lonely cryovolcanic dome of mud, water ice, and salts. | Signature `Peak` / cryodome landmark surrounded by exposed ice and brine fractures. |
| **Transient vapor outgassing & Main Belt debris flux** | Herschel detected transient water-vapor plumes; belt proximity brings micrometeoroid showers. | Deterministic `CeresHazard::{Calm, VaporOutgassing, BeltDebrisShower}`: `VaporOutgassing` boosts `BrineExtractor` yield while slightly reducing optical vision; `BeltDebrisShower` spikes surface maintenance `Energy` upkeep unless mitigated by `BeltBeacon` at `CeresOrbit`. |

- **New Ceres structures (4):**
  1. `BrineExtractor` (on `BrineFacula`): consumes `Energy`, extracts `Water` + `Minerals` (salts) + `BioData`.
  2. `OrganicClayLab` (on `OrganicClay`): consumes `Energy` + `Water`, yields bonus `Food` + `BioData`.
  3. `SolarConcentrator` (on `Plain` / `Highland`): mirror-concentrator `Energy` for `Light::DimSolar`.
  4. `BeltDrydock` (on `Plain` / `Highland`): low-g assembly gantry; consumes `Minerals` + `Energy`, exports outer-system `Propellant` / structural kits, launches `CeresOrbit` satellites, and activates the outer-system staging discount.
- **Reused on Ceres:** `Outpost`, `Habitat`, `IceMiner`, `Electrolyzer`, `Greenhouse`, `RegolithMine` (abundant belt `Minerals`), `RtgArray`, `Reactor`.
- **Orbital node (`OrbitalNode::CeresOrbit`):** `DawnSurveyor` (expands Ceres vision & accelerates brine/organic assays) and `BeltBeacon` (mitigates `BeltDebrisShower` upkeep & trims outer-system transit surcharges).
- **Ceres goals (3):** `CeresFoothold` (self-sustaining life support + power for `CERES_FOOTHOLD_TURNS` with zero `SendSupply` drops), `BeltSteppingStone` (`BeltDrydock` + `BrineExtractor` outer-belt logistics quota), and `CeresPrebioticSurvey` (**Astrobiology Pillar 1** threshold).

### 1.2 Europa (5.20 AU) — *Jovian Ocean World & Radiation Frontier*

Grounded in **NASA Galileo** and **Europa Clipper** science:

| Galileo / Europa Clipper finding | Physical reality on Europa | Gameplay mapping in `ad2028` |
| --- | --- | --- |
| **Lethal Jovian radiation belts (~5.4 Sv/day)** | Europa orbits deep inside Jupiter's magnetosphere; unshielded surface electronics/crews degrade rapidly and low circular orbits are untenable. | Deterministic `EuropaCycle::{QuietTide, TidalFlex, RadiationStorm}` (Io plasma torus surges). Unshielded structures suffer heavy `RadiationStorm` maintenance `Energy`/`Minerals` spikes; crew shelter in `IceVaultHabitat`s, and orbiters use elliptical **`OrbitalNode::JovianFlyby`** slots (like *Europa Clipper*). |
| **Surface radiolysis paradox** | High-energy ions split surface $\text{H}_2\text{O}$ ice into oxidants ($\text{O}_2$, $\text{H}_2\text{O}_2$). | `RadiolysisCollector` harvests radiolytic oxidants into `Oxygen` + `Propellant` — and output **increases** during `RadiationStorm`, rewarding players who exploit Europa's worst hazard. |
| **~3.7% Earth sunlight (~50 W/m²)** | Solar arrays cannot sustain heavy cryogenic/shielded industry. | New `Light::JovianDim = 5` (`solar_permille = 0`, `SolarArray` disabled). Power relies on `TidalHarness`, `RtgArray`, and lunar-He-3 `Reactor`s. |
| **Chaos Terrain (*Conamara Chaos*) & *Lineae*** | Blocky disrupted ice rafts over shallow melt pockets, crisscrossed by reddish-brown tidally flexed double ridges; near-zero native rocky silicates. | New `Terrain::ChaosIce` (non-buildable jumbled ice rafts) and `DepositKind::LineaeCrack` (hydrated salts + tidal shear for `TidalHarness`). Scarcity of native `Minerals` makes Ceres `BeltDrydock` shipping vital. |
| **Global subsurface saltwater ocean (~2× Earth's oceans) & plumes** | Confirmed liquid ocean beneath the ice shell with candidate Hubble water-vapor plumes. | New `DepositKind::PlumeVent` on `ChaosIce`/fracture margins. `CryobotDock` melts nuclear probes through the ice shell for deep-ocean `Water` + telemetry; `AstroBioLab` executes sterile planetary-protection assays (**Astrobiology Pillar 2**). |

- **New Europa structures (6):**
  1. `IceVaultHabitat`: sub-ice radiation-shielded crew quarters (avoids `Habitat` `RadiationStorm` upkeep spikes).
  2. `RadiolysisCollector` (on `Plain` / `Highland`): harvests radiolytic $\text{O}_2$/$\text{H}_2\text{O}_2$ → `Oxygen` + `Propellant` (boosted during `RadiationStorm`).
  3. `TidalHarness` (on `LineaeCrack`): captures tidal flexing along fractures → steady non-solar `Energy` (boosted during `TidalFlex`).
  4. `CryobotDock` (on `PlumeVent` / `ChaosIce` margin): consumes `Energy` + `Helium3` (or heavy `Energy`), yields deep-ocean `Water` and raw `BioData` telemetry.
  5. `AstroBioLab`: sterile containment laboratory (`Energy` + `Water` upkeep); processes `CryobotDock` & plume samples into **Astrobiology Pillar 2** progress (`europa_bio_progress`) + `BioData`.
  6. `JovianLaunchpad`: radiation-hardened pad launching `JovianFlyby` probes and outer-system vessels (blocked during `RadiationStorm`).
- **Orbital node (`OrbitalNode::JovianFlyby` — elliptical flyby slots):** `ClipperProbe` (ice-penetrating radar & magnetometer; boosts `CryobotDock` `BioData` yield and reveals `PlumeVent` hexes) and `JovianRelay` (mitigates `RadiationStorm` penalties & lowers `EUROPA_COST_PERMILLE`).
- **Europa goals (3):** `ShieldedSubIceColony` (`IceVaultHabitat` + closed-loop life support surviving a `RadiationStorm` with zero shortages or supply pods), `JovianInfrastructure` (`TidalHarness` + `JovianLaunchpad` + active `ClipperProbe` constellation), and `EuropaOceanLifeSearch` (**Astrobiology Pillar 2** personal + global biosignature threshold).

### 1.3 Enceladus (9.54 AU) — *Refueling Station ONLY (Soft Strategic Gateway)*

Grounded in **NASA Cassini** (INMS, CDA, UVIS) and **Musk's 2017 IAC refueling architecture**:

| Cassini / 2017 IAC concept | Physical reality on Enceladus | Gameplay mapping in `ad2028` |
| --- | --- | --- |
| **Tiny 500 km moon (0.011 g) feeding Saturn's E-ring** | Continuous supersonic water-vapor & ice-grain geysers erupt from four warm **South Polar Tiger Stripes** (*Alexandria, Cairo, Damascus, Baghdad sulci*). | **Orbital Refueling Station ONLY (`OrbitalNode::EnceladusRefuel`):** 12 contested, sabotagable orbital slots under ADR 0002 — **zero hex surface map**, no habitats, no Enceladus-local life support. |
| **Accessible $\text{H}_2\text{O}$ vapor + $\text{CH}_4$ + $\text{CO}_2$ + $\text{H}_2$ in low gravity** | Automated orbital skimmers can collect volatiles directly from plume flythroughs without landing heavy surface bases. | `PlumeSkimmer`s harvest plume volatiles into steady `Propellant` + minor `Hydrocarbons`. `EnceladusRefuelDepot` acts as a **soft strategic gateway** to Titan and Pluto. |
| **Hydrothermal silica ($\ge 90^\circ\text{C}$), $\text{H}_2$, phosphorus & macromolecular organics** | Cassini "tasted" ocean chemistry directly inside the plumes, confirming an alkaline hydrothermal energy gradient. | `PlumeSpectrometer` conducts automated mass-spectrometry passes through the plumes → generates `BioData` and completes **Astrobiology Pillar 3** without any surface colony. |

- **Soft Strategic Gateway mechanic (confirmed 2026-12-03):**
  - Players access Enceladus via `Order::Launch` to `OrbitalNode::EnceladusRefuel` (from `JovianLaunchpad`, `BeltDrydock`, or lunar/Mars launchers) and inspect it via an **Enceladus Refueling & Plume Telemetry** panel inside the Orbit HUD.
  - Launching to **Titan** (in `SolarOdyssey` mode) or **Pluto** **does not require** `EnceladusRefuelDepot` as a hard lock; however, **without** an operational own/allied `EnceladusRefuelDepot`:
    - `TITAN_SHIP_COST` and `PLUTO_SHIP_COST` incur a **2× `Propellant` surcharge** and **+4 transit turns** (`ENCELADUS_BYPASS_PROPELLANT_PERMILLE = 2000`, `ENCELADUS_BYPASS_TRANSIT_PENALTY = 4`).
    - With an active `EnceladusRefuelDepot`, the surcharge is removed, `SendTitanSupply` / `SendPlutoSupply` delays are reduced, and `PlumeSkimmer` exports fuel directly into the global stockpile.
- **Enceladus orbital units (3):** `PlumeSkimmer`, `EnceladusRefuelDepot`, `PlumeSpectrometer`.

### 1.4 Titan (9.54 AU) — *Existing Phase 3 + Astrobiology Pillar 4 Hook*

Titan's Cassini–Huygens surface, methane weather (`Haze` / `MethaneRain` / `CryoSquall`), `Hydrocarbons` two-stage economy, `TitanOrbit`, and 3 goals (`CryoFoothold`, `HydrocarbonHub`, `SubsurfaceOcean`) remain as implemented in [`crates/core/src/`](../crates/core/src/).

- **Solar Odyssey integration:** Titan transit benefits from the Enceladus soft strategic gateway (`E3`), while `GrandCampaign` and `TitanScenario` keep their exact existing rules and baselines.
- **Astrobiology Pillar 4 (*Exotic Cryogenic & Ammonia-Ocean Assay*):** Operational `OceanDrill`, `AeroHub`, and `MethaneHarvester` output feeds `BioData` and `titan_bio_progress`, investigating whether Titan's methane lakes or subsurface $\text{H}_2\text{O}$–$\text{NH}_3$ ocean harbor non-aqueous or cryo-adapted chemistry.

### 1.5 Pluto & Charon (~39.5 AU) — *Kuiper Outpost & Interstellar Gateway*

Grounded in **NASA New Horizons** (2015) and **Solar Gravitational Lens (SGL) / Interstellar Precursor** mission concepts:

| New Horizons / SGL finding | Physical reality at Pluto & Charon | Gameplay mapping in `ad2028` |
| --- | --- | --- |
| **~39.5 AU, 44 K (−229 °C), ~0.06% sunlight, 5.5-hour light-time** | Solar power is negligible; deep-space logistics suffer extreme latency and mass cost. | New `Light::DeepFreeze = 6` (`solar_permille = 0`, `SolarArray` disabled). Relies on He-3 `Reactor`s, `RtgArray`s, and cryocaldera thermal recovery; high `PLUTO_COST_PERMILLE` mitigated by `KuiperBeacon` / `CharonOpticalRelay`. |
| **Sputnik Planitia** | 1,000 × 2,000 km basin of solid $\text{N}_2$/$\text{CO}$/$\text{CH}_4$ ice undergoing 10–40 km polygonal solid-state thermal convection. | New `Terrain::NitrogenGlacier` (non-buildable interior, tapped at rims) + `DepositKind::NitrogenIce` → `GlacierExtractor` yields `Hydrocarbons` + `Propellant`. |
| **Cthulhu Macula** | Ancient cratered equatorial belt blanketed in dark reddish-black cosmic-ray-irradiated tholins. | New `DepositKind::DeepTholin`: processed by `TholinRefinery` (reused from Titan) into radiation-hardened carbon-polymer `Minerals` + `BioData` baseline. |
| **Wright Mons / Piccard Mons** | Multi-km cryovolcanoes above a suspected liquid water–ammonia subsurface ocean. | New `DepositKind::CryoCaldera`: tapped by `CryoCalderaTap` for `Water`, low-grade radiogenic `Energy`, and **Astrobiology Pillar 5** `BioData`. |
| **Seasonal atmospheric freeze-out & glacial convection** | Pluto's thin $\text{N}_2$ atmosphere freezes onto the surface as it recedes, while Sputnik Planitia churns continuously. | Deterministic `PlutoCycle::{QuiescentFreeze, GlacierConvection, AtmoFreezeOut}`: `GlacierConvection` boosts `GlacierExtractor` while raising foundation `Energy` upkeep; `AtmoFreezeOut` spikes heating `Energy` upkeep and reduces vision unless countered by `CharonOpticalRelay`. |
| **Tidally locked Pluto–Charon binary & 550 AU SGL focal line** | Charon hovers fixed in Pluto's sky (19,600 km); Einstein's Solar Gravitational Lens begins at ~547 AU for kilopixel exoplanet imaging. | `OrbitalNode::CharonL1` hosts a stationary `CharonOpticalRelay` (high-bandwidth laser link slashing `PLUTO_COST_PERMILLE`) and launches the `SglPrecursor` telescope toward 550 AU. |

- **New Pluto structures (4):**
  1. `GlacierExtractor` (on `NitrogenIce` / `NitrogenGlacier` margin): extracts solid $\text{N}_2$/$\text{CH}_4$/$\text{CO}$ → `Hydrocarbons` + `Propellant` (boosted during `GlacierConvection`).
  2. `CryoCalderaTap` (on `CryoCaldera`): taps Wright Mons cryovolcanic conduits → `Water` + steady radiogenic `Energy` + **Astrobiology Pillar 5** `BioData`.
  3. `KuiperBeacon` (on `Plain` / `Highland`): deep-space optical laser ground terminal; lowers `PLUTO_COST_PERMILLE` and feeds interstellar telemetry.
  4. `InterstellarDrydock` (on `Plain` / `Highland`): **capstone megastructure** unlocked only by `InterstellarTech::SglExoplanetLock`; consumes `Helium3`, `Minerals`, `Hydrocarbons`, `Propellant`, and `BioData` to assemble the **Interstellar Precursor / Ark** and execute `Order::LaunchInterstellarExpedition`.
- **Reused on Pluto:** `Outpost`, `Habitat`, `IceMiner`, `Electrolyzer`, `Greenhouse`, `RtgArray`, `Reactor`, `TholinRefinery` (adapted for `DeepTholin`).
- **Orbital node (`OrbitalNode::CharonL1`):** `CharonOpticalRelay` (cancels `AtmoFreezeOut` vision loss & trims `PLUTO_COST_PERMILLE`) and `SglPrecursor` (unlocked after Astrobiology Synthesis; locks exoplanet target at 550 AU).
- **Pluto goals (3):** `KuiperOutpost` (44 K self-sufficient colony surviving `AtmoFreezeOut` with zero shortages or supply drops), `AstrobiologySynthesis` (**Astrobiology Pillar 5** + synthesis of Pillars 1–4 into the Unified Solar Biosignature Catalog), and `BeyondTheSolarSystem` (`SglPrecursor` deployed at `CharonL1` + `InterstellarDrydock` launching `Order::LaunchInterstellarExpedition` → **Solar Odyssey Victory**).

---

## 2. The search for extraterrestrial life ("The Unresolved Question") & `BioData`

Inspired by NASA's **CoLD (Confidence of Life Detection)** scale, the player conducts rigorous multi-world astrobiological campaigns across five bodies. By design, **the player NEVER obtains definitive proof confirming or ruling out extraterrestrial life** — every anomaly permits a plausible abiotic hypothesis alongside a biological one. Instead, the **scientific and engineering discoveries produced by the search itself** become the enabling technologies for interstellar travel.

### 2.1 Tenth resource: `ResourceKind::BioData = 9`

Per owner decision (2026-12-03), `BioData` is added as the 10th resource in [`crates/core/src/resources.rs`](../crates/core/src/resources.rs):
- `ResourceKind::BioData = 9` (`ResourceKind::COUNT = 10`, `Stock([i64; 10])`, key `"bio_data"`).
- **Sources:** `BrineExtractor` & `OrganicClayLab` (Ceres), `CryobotDock` & `AstroBioLab` (Europa), `PlumeSpectrometer` (Enceladus), `OceanDrill` & `AeroHub` (Titan), and `CryoCalderaTap` (Pluto).
- **Sinks:** Astrobiology pillar synthesis milestones, `SglPrecursor` target calibration, and `InterstellarDrydock` construction.
- **Phase 1–3 UI hygiene:** `web/src/game-ui.ts` hides the `bio_data` row whenever `stock.bio_data === 0 && net.bio_data === 0` and no outer-system astrobiology layer/node is active, keeping Phase 1–3 HUDs uncluttered.
- **Golden hash & RL coupling:** Adding a 10th slot to `Stock::hash_into()` deliberately updates `GOLDEN_SCRIPTED_GAME` (while `GOLDEN_MAP_2028_4P` stays untouched) and requires updating `rl/crates/ad2028-rl-env/src/obs.rs` to index resources explicitly.

### 2.2 Five Astrobiology Pillars → Five Interstellar Breakthroughs

Tracked in `PlayerState::astrobiology: AstrobiologyProgress` (per-pillar integer progress + `BioData` spend + 5-bit `unlocked_techs: u8` bitmask, all hashed in `state_hash()`):

| Pillar | Body | In-Game Tasks | Inconclusive Scientific Finding (CoLD-style) | Interstellar Breakthrough (`InterstellarTech`) & Gameplay Passive |
| :---: | --- | --- | --- | --- |
| **1** | **Ceres** | Assay `BrineFacula` (`BrineExtractor`) + `OrganicClay` (`OrganicClayLab`) & accumulate Ceres `BioData` | *"Aliphatic carbon chains and ammoniated clay catalysis confirmed in Occator/Ernutet brines; abiotic Fischer–Tropsch synthesis cannot be excluded."* | **`BioRegenEcology`** — Self-healing mineral-microbial bioregenerative life support; reduces outer-colony `Food`/`Water` upkeep. |
| **2** | **Europa** | Melt `PlumeVent` (`CryobotDock`) + run sterile assays in `AstroBioLab` + `ClipperProbe` | *"Anomalous $\delta^{13}\text{C}$ depletion and membrane-like vesicles detected beneath Chaos Terrain, yet Jovian radiolysis and trace contamination prevent confirmation."* | **`RadiotrophicShielding`** — Bio-inspired melanin/hydrogen-ice composite; mitigates Europa `RadiationStorm` and deep-space cosmic-ray penalties. |
| **3** | **Enceladus** | Deploy `PlumeSpectrometer` at `OrbitalNode::EnceladusRefuel` & assay Tiger Stripe geysers | *"Abundant $\text{H}_2$, $\ge 90^\circ\text{C}$ silica nanoparticles, and macromolecular organics confirm a habitable energy gradient; abiotic serpentinization remains equally viable."* | **`CryoCatalyticPropulsion`** — Chemosynthetic cryo-catalysis; boosts `Propellant` synthesis efficiency across outer refineries & skimmers. |
| **4** | **Titan** | Combine `OceanDrill` (`CryoVent`) + `AeroHub` + `MethaneHarvester` cryogenic telemetry | *"Surface $\text{H}_2$/acetylene anomalies and nitrogen-organic polymers suggest exotic cryo-chemistry, yet tholin/mineral catalytic sinks remain plausible."* | **`CryoMetabolicStasis`** — Azotosome-inspired cryogenic dormancy & tholin-polymer hull composites; trims deep-space expedition transit turns by 1. |
| **5** | **Pluto** | Tap `CryoCaldera` (`CryoCalderaTap`) + sample `DeepTholin` + synthesize Pillars 1–4 | *"Across five worlds, humanity uncovered every ingredient for life—and no definitive proof. The Solar System keeps its secret; the answer waits among the stars."* | **`SglExoplanetLock`** — Calibrates the 550 AU `SglPrecursor` to resolve habitable exoplanets and unlocks `InterstellarDrydock` + `Order::LaunchInterstellarExpedition`. |

Every unlocked pillar emits `Event::AstrobiologyDiscovery { pillar, tech }`, rendered in `web/` as a bilingual (`en`/`it`) **Astrobiology Field Log** entry (keeping `crates/core` 100% free of prose).

---

## 3. Hard constraints & architecture decisions (ADRs 0010–0014)

Every implementation step must preserve `AGENTS.md` §4, §5, §9:
- **Integer-only determinism (`crates/core`):** `scripts/check-no-float.sh` stays green, single `Pcg32` stream with independent outer-body seed salts, `BTreeMap` iteration only, canonical `(phase, player_id, command_index)` resolution.
- **Host-authoritative fog of war (`AGENTS.md` §4.3):** `server/` relay stays completely stateless w.r.t. game rules; `BUILD_MAX_RANGE <= VISION_RADIUS - max_vision_penalty` enforced by compile-time `assert!`; order errors never leak hidden hexes.
- **Zero inline `style` attributes:** all dynamic styling via CSSOM in `web/src/dom.ts` (`tests/e2e/csp.spec.ts` green).

Five short ADRs under [`docs/adr/`](adr/) lock the design before `E0` code lands:

- **ADR 0010 — Unified Multi-Surface State (`SurfaceMapState` & `PlayerSurfaceState`):**
  Refactor non-lunar surfaces in [`crates/core/src/state.rs`](../crates/core/src/state.rs) from duplicated per-planet fields (`mars_*`, `titan_*`) into `BTreeMap<LayerId, SurfaceMapState>` on `GameState` and `BTreeMap<LayerId, PlayerSurfaceState>` on `PlayerState`, sharing one validated pipeline across Mars, Ceres, Europa, Titan, and Pluto (`LayerId::{Ceres = 4, Europa = 5, Pluto = 6}`). Introduce unified `Order::{BuildSurface, DemolishSurface, LaunchExpedition, SendSupply}` (preserving replay-save compatibility via bumped `RULES_VERSION` and `PROTOCOL_VERSION`).
- **ADR 0011 — Enceladus as an Orbital-Only Refueling Node (`OrbitalNode::EnceladusRefuel`) & Soft Gateway:**
  Keep Enceladus strictly in [`crates/core/src/data/orbit.rs`](../crates/core/src/data/orbit.rs) (no `LayerId::Enceladus`, no `LunarMap`). Add per-node orbital production/throughput hooks for `PlumeSkimmer`, `EnceladusRefuelDepot`, and `PlumeSpectrometer`, and encode the soft strategic gateway rule (Titan/Pluto launches remain legal without a depot at 2× `Propellant` cost and +4 transit turns).
- **ADR 0012 — Tenth Resource `BioData` & Integer `AstrobiologyProgress`:**
  Add `ResourceKind::BioData = 9` (`COUNT = 10`) in [`crates/core/src/resources.rs`](../crates/core/src/resources.rs), update `rl/crates/ad2028-rl-env/src/obs.rs` explicitly, record the intentional `GOLDEN_SCRIPTED_GAME` update, and store 5-pillar research counters + `InterstellarTech` bitmask in `PlayerState::astrobiology` (zero prose in `crates/core`).
- **ADR 0013 — Campaign Modes (`SolarOdyssey`), Starting Kits & Baseline Isolation:**
  Keep `VictoryMode::{FullCampaign, Phase1Only, MarsScenario, GrandCampaign, TitanScenario}` and their balance baselines (`baseline.json`, `mars-baseline.json`, `titan-baseline.json`) completely unchanged. Add `VictoryMode::{SolarOdyssey = 5, CeresScenario = 6, EuropaScenario = 7, PlutoScenario = 8}` and `ScenarioKit::{CeresStart, EuropaStart, PlutoStart, CeresLesson, EuropaLesson, PlutoLesson}`, using independent seed salts (`CERES_SEED_SALT`, `EUROPA_SEED_SALT`, `PLUTO_SEED_SALT`).
- **ADR 0014 — Multi-Surface UX ("Lock / Autopilot" Indicator), Payload Hygiene & Asset-Free Rendering:**
  - **Solar System Bar & "Lock / Autopilot" UI indicator (confirmed 2026-12-03):** Group layers into a compact Solar System Bar with non-colour-only alert badges (shortage, hazard/storm, astrobiology ready). Add an optional **"Lock / Autopilot"** UI toggle/indicator per completed inner colony (e.g., Moon, Mars, Ceres) that collapses routine build reminders and highlights the active frontier — **strictly a UI/attention filter**, keeping all underlying simulation interactions (sabotage, He-3 supply/allocation, Earth climate penalty, orbital slot contests, war/treaties) 100% live and reversible with one click.
  - **Payload & bundle hygiene:** Keep outer-body map radii compact (`[5, 6, 7]`), generate each surface lazily only once the first player launches toward it (`None` in `PlayerView` beforehand), and ship procedural-only visuals with lazy-import asset-slot hooks for the future graphics agent.

---

## 4. Superpower asymmetric perks

Extending [`crates/core/src/data/superpowers.rs`](../crates/core/src/data/superpowers.rs) while keeping all existing Phase 1–3 perks bit-identical:

| Superpower | Ceres | Europa | Enceladus | Pluto & Interstellar |
| --- | --- | --- | --- | --- |
| **USA** | Faster `BeltDrydock` & expedition transit (`-1` turn) | Boosted `ClipperProbe` & `CryobotDock` `BioData` yield | Lower `PlumeSkimmer` launch cost | Faster `SglPrecursor` calibration (New Horizons heritage) |
| **China** | Faster Ceres build speed (`-1` build turn on heavy structures) | Cheaper `IceVaultHabitat` construction | Higher `EnceladusRefuelDepot` throughput | Reduced `InterstellarDrydock` build turns |
| **EU** | Higher `OrganicClayLab` prebiotic yield | Boosted `AstroBioLab` `BioData` rate (JUICE heritage) | Higher `PlumeSpectrometer` assay yield | Stronger `AstrobiologySynthesis` threshold bonus |
| **India** | Lower `CERES_COST_PERMILLE` & cheap `SolarConcentrator` | Mitigated `EUROPA_COST_PERMILLE` surcharge | Discounted orbital launch/upkeep | Lower `PLUTO_COST_PERMILLE` & `KuiperBeacon` efficiency |
| **Private Consortium** | Bonus `BeltDrydock` `Propellant`/`Minerals` export | Boosted `RadiolysisCollector` commercial yield | Extra `PlumeSkimmer` `Propellant` harvest (2017 IAC nod) | Extra Pluto landing buffer & `GlacierExtractor` yield |

---

## 5. Tracks, dependency ordering & milestones (`E0`–`E5`)

```
E0: Multi-surface core refactor, BioData (10th resource), AstrobiologyProgress & ADRs 0010–0014
 │
 ├──► E1: Ceres (2.77 AU — mapgen, brines/organics, BeltDrydock, Pillar 1, CeresScenario, procedural UI)
 │     │
 │     ▼
 ├──► E2: Europa (5.20 AU — mapgen, chaos/lineae, radiation/tides, Cryobot/AstroBioLab, Pillar 2, EuropaScenario)
 │     │
 │     ▼
 ├──► E3: Enceladus Refueling Station (OrbitalNode::EnceladusRefuel, skimmers/depots/spectrometer,
 │         soft gateway to Titan/Pluto, Pillar 3, Titan Pillar 4 hook)
 │     │
 │     ▼
 └──► E4: Pluto & Charon (~39.5 AU — mapgen, Sputnik Planitia/Wright Mons, AtmoFreezeOut, CharonL1,
           Pillar 5 + Synthesis, InterstellarDrydock, SglPrecursor, PlutoScenario)
       │
       ▼
      E5: SolarOdyssey integration, AI & sim baselines, RL code updates (no training runs),
          tutorials, i18n (en/it), audio, Lock/Autopilot HUD, E2E, CSP/WCAG & docs
```

| Milestone | Deliverable | Needs |
| :---: | --- | --- |
| **E0** | ADRs 0010–0014, unified `SurfaceMapState` / `PlayerSurfaceState`, `ResourceKind::BioData`, `AstrobiologyProgress`, `Order` generalization, RL `obs.rs` guard | — |
| **E1** | Ceres surface generator, `CeresHazard`, 4 Ceres buildings, `CeresOrbit`, Pillar 1 (`BioRegenEcology`), `CeresScenario`, Ceres AI/sim baseline, procedural Ceres visuals | E0 |
| **E2** | Europa surface generator, `EuropaCycle`, 6 Europa buildings, `JovianFlyby`, Pillar 2 (`RadiotrophicShielding`), `EuropaScenario`, Europa AI/sim baseline, procedural Europa visuals | E1 |
| **E3** | `OrbitalNode::EnceladusRefuel`, 3 orbital refueling/spectrometry units, soft strategic gateway penalties/discounts, Pillar 3 (`CryoCatalyticPropulsion`), Titan Pillar 4 hook (`CryoMetabolicStasis`), Orbit HUD Enceladus panel | E2 |
| **E4** | Pluto surface generator, `PlutoCycle`, 4 Pluto buildings, `CharonL1` (`CharonOpticalRelay`, `SglPrecursor`), Pillar 5 + Synthesis (`SglExoplanetLock`), `InterstellarDrydock` & `LaunchInterstellarExpedition`, `PlutoScenario`, Pluto AI/sim baseline, procedural Pluto–Charon visuals | E3 |
| **E5** | `VictoryMode::SolarOdyssey`, `--mode odyssey` sim balance, RL env/Python code updates (unit-tested only, **not trained**), `ceres`/`europa`/`pluto` tutorial lessons, Solar System Bar + "Lock / Autopilot" indicator, full `en`/`it` copy, audio cues, WCAG/CSP/Playwright E2E, graphics/RL handoff docs | E4 |

### Milestone breakdowns

- **E0 — Multi-surface core refactor & Astrobiology foundation:**
  - Author `docs/adr/0010`–`0014`.
  - Refactor Mars & Titan state into `BTreeMap<LayerId, SurfaceMapState>` and `BTreeMap<LayerId, PlayerSurfaceState>`, proving all existing Phase 1–3 Rust/WASM/sim tests stay green.
  - Add `ResourceKind::BioData = 9` (`COUNT = 10`), `AstrobiologyProgress` / `InterstellarTech`, `LayerId::{Ceres, Europa, Pluto}`, unified surface orders, and `rl/crates/ad2028-rl-env/src/obs.rs` explicit-resource guard.

- **E1 — Ceres (2.77 AU):**
  - Core: `crates/core/src/data/ceres_mapgen.rs`, `ceres_climate.rs`, `LayerId::Ceres` fair mapgen (`CERES_SEED_SALT`), `Light::DimSolar`, `DepositKind::{BrineFacula, OrganicClay}`, 4 structures, `OrbitalNode::CeresOrbit`, 3 Ceres goals, Pillar 1 (`BioRegenEcology`), `ScenarioKit::CeresStart`, `VictoryMode::CeresScenario`.
  - AI & Sim: `PlayerView`-only Ceres AI (`crates/ai`), `--mode ceres` in `crates/sim` (target 35–50 turns standalone), commit `docs/balance/ceres-baseline.json`.
  - Client (procedural only): charcoal-grey regolith + bright Occator carbonate faculae palette (`canvas-renderer.ts`), procedural 3D models/silhouettes (`building-models.ts`, `building-shapes.ts`), procedural Ceres sphere in `orbit-view.ts`, lazy terrain-atlas hook (unpopulated until graphics agent runs), `en`/`it` copy.

- **E2 — Europa (5.20 AU):**
  - Core: `crates/core/src/data/europa_mapgen.rs`, `europa_climate.rs` (`QuietTide` / `TidalFlex` / `RadiationStorm`), `LayerId::Europa` fair mapgen (`EUROPA_SEED_SALT`), `Terrain::ChaosIce`, `Light::JovianDim`, `DepositKind::{LineaeCrack, PlumeVent}`, 6 structures, `OrbitalNode::JovianFlyby`, 3 Europa goals, Pillar 2 (`RadiotrophicShielding`), `ScenarioKit::EuropaStart`, `VictoryMode::EuropaScenario`.
  - AI & Sim: radiation-storm preparedness, radiolysis harvesting & sterile lab scheduling in `crates/ai`; `--mode europa` in `crates/sim` (target 40–60 turns), commit `docs/balance/europa-baseline.json`.
  - Client (procedural only): cracked pale-blue ice + rust-red *lineae* Canvas 2D palette + animated radiation shimmer/hatching (respecting `prefers-reduced-motion`), procedural 3D models/silhouettes, procedural Jupiter + Europa in `orbit-view.ts`, lazy terrain-atlas hook, `en`/`it` copy.

- **E3 — Enceladus Refueling Station & Titan Pillar 4 Hook (9.54 AU):**
  - Core: `OrbitalNode::EnceladusRefuel` (12 slots) and `SatelliteKind::{PlumeSkimmer, EnceladusRefuelDepot, PlumeSpectrometer}`, soft strategic gateway penalties (`ENCELADUS_BYPASS_PROPELLANT_PERMILLE`, `ENCELADUS_BYPASS_TRANSIT_PENALTY`) on Titan/Pluto launches without a depot, Pillar 3 (`CryoCatalyticPropulsion`), and Titan `OceanDrill`/`AeroHub`/`MethaneHarvester` hook into Pillar 4 (`CryoMetabolicStasis`).
  - AI & Sim: teach `crates/ai` to contest `EnceladusRefuel` slots and weigh depot deployment vs. bypass penalty.
  - Client (procedural only): procedural icy Enceladus sphere with South Polar particle plume jets inside Saturn's E-ring in `orbit-view.ts`, dedicated **Enceladus Refueling & Plume Telemetry** panel in Orbit HUD, **Astrobiology Field Log** drawer, `en`/`it` copy.

- **E4 — Pluto & Charon + Interstellar Departure (~39.5 AU):**
  - Core: `crates/core/src/data/pluto_mapgen.rs`, `pluto_climate.rs` (`QuiescentFreeze` / `GlacierConvection` / `AtmoFreezeOut`), `LayerId::Pluto` fair mapgen (`PLUTO_SEED_SALT`), `Terrain::NitrogenGlacier`, `Light::DeepFreeze`, `DepositKind::{NitrogenIce, DeepTholin, CryoCaldera}`, 4 structures, `OrbitalNode::CharonL1` (`CharonOpticalRelay`, `SglPrecursor`), Pillar 5 + Synthesis (`SglExoplanetLock`), `Order::LaunchInterstellarExpedition`, `Event::InterstellarLaunchWon`, `ScenarioKit::PlutoStart`, `VictoryMode::PlutoScenario`.
  - AI & Sim: multi-world He-3 allocation across Mars/Europa/Titan/Pluto, freeze-out survival, interstellar launch pacing (`--mode pluto`, target 45–65 turns), commit `docs/balance/pluto-baseline.json`.
  - Client (procedural only): cream-peach Sputnik Planitia polygonal glaciers + dark burgundy Cthulhu Macula tholins Canvas 2D palette, procedural 3D models/silhouettes, procedural Pluto–Charon binary + 550 AU SGL trajectory vector in `orbit-view.ts`, Interstellar Departure victory screen & final Astrobiology Synthesis verdict dossier, `en`/`it` copy.

- **E5 — `SolarOdyssey` Integration, RL Code (No Training Runs), Tutorials & QA:**
  - Wire `VictoryMode::SolarOdyssey` (full 7-objective campaign) and `--mode odyssey` in `crates/sim`; commit `docs/balance/odyssey-baseline.json` + golden scripted Solar Odyssey test in `crates/core/src/tests.rs`.
  - Bump `RULES_VERSION` and `PROTOCOL_VERSION` (3 → 4) across Rust, WASM, TS client, and [`docs/protocol.md`](protocol.md); keep `server/` relay untouched.
  - Implement RL code updates (see §6.1) and verify compilation + unit/shape tests only (**zero RL training runs**).
  - Add Solar System Bar + per-colony optional **"Lock / Autopilot"** UI indicator (persisted locally in UI state, keeping all strategic interactions live).
  - Author geometric SVG icon for `bio_data` (`web/src/art.ts`), synthesized Web Audio cues (`web/src/audio.ts`), 3 tutorial lessons (`data/scenarios/{ceres,europa,pluto}.json` verified by `web/src/lessons.test.ts`), full `en`/`it` locale parity, WCAG 2.2 AA & CSP verification, and Playwright specs (`ceres.spec.ts`, `europa.spec.ts`, `pluto.spec.ts`, `odyssey.spec.ts` including online 2-browser fog of war).

---

## 6. Multi-agent handoff specifications

### 6.1 RL Agent Handoff (Code Developed & Unit-Tested Only; Training Deferred)

- **What our implementation WILL do:**
  - Update [`rl/crates/ad2028-rl-env/src/obs.rs`](../rl/crates/ad2028-rl-env/src/obs.rs), `actions.rs`, `env.rs`, `plan.rs`, and `vec_env.rs` so `ad2028-rl-env` compiles cleanly against `ResourceKind::COUNT = 10` (`BioData`), unified `SurfaceMapState` / `PlayerSurfaceState`, `OrbitalNode::EnceladusRefuel`, `AstrobiologyProgress`, and `VictoryMode::SolarOdyssey` / scenario modes (while keeping Phase 1 observation/action indices backward-compatible where appropriate or cleanly versioned).
  - Update Python wrappers and scripts in `rl/ad2028_rl/{env.py, model.py, train.py, eval.py}` and add starter YAML configs under `rl/configs/` (e.g., `ceres_smoke.yaml`, `odyssey_smoke.yaml`).
  - Run **compile and unit/smoke-shape tests only** (`cargo test` in `rl/crates/ad2028-rl-env` and `pytest rl/tests/test_env.py`) to guarantee zero interface drift or panics.
- **What our implementation will NOT do:**
  - We will **NOT** run BC training, PPO training, curriculum scripts, checkpoints, or hyperparameter sweeps (`ad2028-rl-train`, `ad2028-rl-sweep`, `ad2028-rl-eval` campaigns). That work is explicitly reserved for the dedicated RL agent after this codebase lands.

### 6.2 Graphics Agent Handoff (Zero Assets Created; Procedural Rendering + Hooks Only)

- **What our implementation WILL provide:**
  - Complete procedural Canvas 2D surface rendering (`web/src/canvas-renderer.ts`, `web/src/relief.ts`) with distinct, high-contrast palettes and non-colour-only terrain patterns/hatching (`ChaosIce`, `NitrogenGlacier`, `BrineFacula`, `OrganicClay`, `LineaeCrack`, `PlumeVent`, `NitrogenIce`, `DeepTholin`, `CryoCaldera`).
  - Complete procedural 3D faceted models (`web/src/building-models.ts`) and silhouettes (`web/src/building-shapes.ts`) for all 14 new buildings and 7 new deposit types, plus procedural spheres/rings/plumes in `web/src/orbit-view.ts` and the geometric SVG icon for `bio_data` in `web/src/art.ts`.
  - Clean dynamic-import asset hooks (e.g., optional terrain-atlas loader mapping `LayerId` → lazy WebP chunk when present, and optional globe-texture loader in `orbit-view.ts`) with graceful fallback to procedural rendering when assets are absent, plus documented budget entries in `scripts/check-bundle.mjs` and [`docs/art/style.md`](art/style.md).
- **Deferred assets for the Graphics Agent to produce afterward:**
  - Surface 3×2 WebP terrain atlases (480 × 320, ≤ 25 KiB gzip each): `ceres-terrain.webp`, `europa-terrain.webp`, `pluto-terrain.webp`.
  - Equirectangular globe textures for lazy Three.js `orbit-view.ts`: `ceres-globe.webp`, `jupiter-globe.webp`, `europa-globe.webp`, `enceladus-globe.webp`, `pluto-globe.webp`, `charon-globe.webp`.
  - Optional stylized illustrations for the Astrobiology Field Log & Interstellar Departure ending modal.

---

## 7. Risks & mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| **6-surface cognitive overload** | Players lose track of inner colonies while pushing toward Pluto | Keep Enceladus orbital-only; compact outer-body radii (`5..=7`); grouped Solar System Bar with alert badges; optional **"Lock / Autopilot" UI indicator** on finished inner colonies; standalone scenarios (`CeresScenario`, `EuropaScenario`, `PlutoScenario`). |
| **`ResourceKind::COUNT = 10` coupling** | Silent tensor mismatch in `rl/.../obs.rs`, golden hash drift, or empty `BioData: 0` row in Phase 1–3 UI | Update `obs.rs` explicitly in `E0`; record deliberate `GOLDEN_SCRIPTED_GAME` update; hide `bio_data` row in `game-ui.ts` while `bio_data == 0` and outer astrobiology is inactive. |
| **Helium-3 starvation across 4 nuclear worlds** | Mars, Europa, Titan, and Pluto `Reactor`s compete for finite lunar He-3 | Deterministic He-3 allocation order across layers + viable non-He-3 power on every body (`SolarConcentrator`, `TidalHarness`, `CryoTurbine`, `CryoCalderaTap`/`RtgArray`) + starvation metrics in `crates/sim`. |
| **WebSocket `PlayerView` payload growth** | Larger turn messages over Cloudflare Durable Objects | Lazy map generation (surfaces stay `None` until first expedition launches), compact outer-body radii, strict host fog of war, and frame-size checks in Playwright + soak tests. |
| **RL interface drift without running training** | Training scripts fail later when the RL agent picks up the repo | Compile `ad2028-rl-env` and run Rust + `pytest` shape/step/determinism unit tests in `E5` without running training loops. |
| **Procedural-first visuals before art pass** | New worlds must remain immediately readable and WCAG-compliant without WebP atlases | Distinct procedural palettes, relief shading, and non-colour-only terrain hatching/icons designed to stand on their own until the graphics agent drops in WebP atlases. |

---

## 8. Confirmed design decisions (2026-12-03)

All seven design choices are confirmed by the owner:

1. **10th resource (`BioData`):** Add `ResourceKind::BioData = 9` (`COUNT = 10`) in `Stock`, paired with 5-pillar `AstrobiologyProgress` and 5 `InterstellarTech` unlocks.
2. **Enceladus role & gateway rule:** **Refueling station only** (`OrbitalNode::EnceladusRefuel`, no hex map) acting as a **soft strategic gateway** (2× `Propellant` cost and +4 transit turns to Titan/Pluto without an active `EnceladusRefuelDepot`).
3. **Completed-colony UX:** Add an optional **"Lock / Autopilot" UI indicator** on completed inner worlds that declutters routine attention while keeping all strategic interactions (sabotage, He-3, climate, orbital contests) 100% live.
4. **Campaign mode name:** `SolarOdyssey` (English: *"Solar Odyssey"*, Italian: *"Odissea Solare"*).
5. **RL scope:** Develop and unit-test RL code updates (`ad2028-rl-env` + `ad2028_rl`), **do not run RL training/eval campaigns** (handled later by a dedicated RL agent).
6. **Graphics scope:** **Create no graphics assets** during implementation; use procedural rendering + asset-slot hooks only (handled later by a dedicated graphics agent).
7. **Planning workflow:** Save this document as `docs/solar-odyssey-plan.md` first for further iteration before starting Milestone `E0`.
