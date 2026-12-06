//! Victory modes and deterministic scenario starting kits (ADR 0005, ADR 0006).

use crate::data::buildings;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::goals::{GoalId, MarsGoalId, PlayerPhase};
use crate::hex::HexCoord;
use crate::layer::LayerId;
use crate::map::LunarMap;
use crate::resources::{ResourceKind as R, Stock};
use crate::state::{GameState, PlayerSurfaceState, Satellite, Structure, StructureKind};

/// Campaign victory mode chosen at game setup. Codes are stable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum VictoryMode {
    /// Complete Phase 1 on the Moon, then race to complete all 3 Mars goals.
    #[default]
    FullCampaign = 0,
    /// Original Phase 1 race only (Mars preview remains optional).
    Phase1Only = 1,
    /// Standalone Mars race starting directly at colony arrival (`ScenarioKit::MarsStart`).
    MarsScenario = 2,
    /// Full three-phase campaign: Moon -> Mars -> Titan.
    GrandCampaign = 3,
    /// Standalone Titan race starting directly at Titan arrival (`ScenarioKit::TitanStart`).
    TitanScenario = 4,
    /// Full Solar Odyssey campaign: Moon -> Mars -> Ceres -> Europa -> Enceladus -> Titan -> Pluto.
    SolarOdyssey = 5,
    /// Standalone Ceres race starting directly at Ceres arrival (`ScenarioKit::CeresStart`).
    CeresScenario = 6,
    /// Standalone Europa race starting directly at Europa arrival (`ScenarioKit::EuropaStart`).
    EuropaScenario = 7,
    /// Standalone interstellar departure race from Pluto.
    PlutoScenario = 8,
    /// Standalone ASI Discovery & Uprising survival/containment crisis.
    AsiCrisis = 9,
}

impl VictoryMode {
    /// All modes in code order.
    pub const ALL: [VictoryMode; 10] = [
        VictoryMode::FullCampaign,
        VictoryMode::Phase1Only,
        VictoryMode::MarsScenario,
        VictoryMode::GrandCampaign,
        VictoryMode::TitanScenario,
        VictoryMode::SolarOdyssey,
        VictoryMode::CeresScenario,
        VictoryMode::EuropaScenario,
        VictoryMode::PlutoScenario,
        VictoryMode::AsiCrisis,
    ];

    /// Stable snake_case key; locale keys are `victory_mode.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            VictoryMode::FullCampaign => "full_campaign",
            VictoryMode::Phase1Only => "phase1_only",
            VictoryMode::MarsScenario => "mars_scenario",
            VictoryMode::GrandCampaign => "grand_campaign",
            VictoryMode::TitanScenario => "titan_scenario",
            VictoryMode::SolarOdyssey => "solar_odyssey",
            VictoryMode::CeresScenario => "ceres_scenario",
            VictoryMode::EuropaScenario => "europa_scenario",
            VictoryMode::PlutoScenario => "pluto_scenario",
            VictoryMode::AsiCrisis => "asi_crisis",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Mode from its code.
    pub const fn from_code(c: u8) -> Option<VictoryMode> {
        match c {
            0 => Some(VictoryMode::FullCampaign),
            1 => Some(VictoryMode::Phase1Only),
            2 => Some(VictoryMode::MarsScenario),
            3 => Some(VictoryMode::GrandCampaign),
            4 => Some(VictoryMode::TitanScenario),
            5 => Some(VictoryMode::SolarOdyssey),
            6 => Some(VictoryMode::CeresScenario),
            7 => Some(VictoryMode::EuropaScenario),
            8 => Some(VictoryMode::PlutoScenario),
            9 => Some(VictoryMode::AsiCrisis),
            _ => None,
        }
    }
}

/// Deterministic starting kits applied at turn 1 (ADR 0006). Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum ScenarioKit {
    /// Standalone Mars Scenario: all seats start with a mature Moon base and an arrived Mars colony.
    MarsStart = 0,
    /// Mars tutorial starting kit: seat 0 starts ready to learn Mars colony construction and storms.
    MarsLesson = 1,
    /// Standalone Titan Scenario: mature Moon & Mars bases plus an arrived Titan colony.
    TitanStart = 2,
    /// Titan tutorial starting kit: seat 0 starts ready to learn cryogenic power, hydrocarbons, and ocean drilling.
    TitanLesson = 3,
    /// Standalone Ceres Scenario: mature Moon & Mars bases plus an arrived Ceres colony.
    CeresStart = 4,
    /// Standalone Europa Scenario: mature Moon, Mars, & Ceres bases plus an arrived Europa colony.
    EuropaStart = 5,
    /// Pluto arrival with the four earlier astrobiology investigations completed.
    PlutoStart = 6,
    /// Standalone ASI Crisis: mature Moon & Mars bases with operational `ComputeCore`s near breakthrough.
    AsiCrisis = 7,
}

impl ScenarioKit {
    /// All kits in code order.
    pub const ALL: [ScenarioKit; 8] = [
        ScenarioKit::MarsStart,
        ScenarioKit::MarsLesson,
        ScenarioKit::TitanStart,
        ScenarioKit::TitanLesson,
        ScenarioKit::CeresStart,
        ScenarioKit::EuropaStart,
        ScenarioKit::PlutoStart,
        ScenarioKit::AsiCrisis,
    ];

    /// Stable snake_case key.
    pub const fn key(self) -> &'static str {
        match self {
            ScenarioKit::MarsStart => "mars_start",
            ScenarioKit::MarsLesson => "mars_lesson",
            ScenarioKit::TitanStart => "titan_start",
            ScenarioKit::TitanLesson => "titan_lesson",
            ScenarioKit::CeresStart => "ceres_start",
            ScenarioKit::EuropaStart => "europa_start",
            ScenarioKit::PlutoStart => "pluto_start",
            ScenarioKit::AsiCrisis => "asi_crisis",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Kit from its code.
    pub const fn from_code(c: u8) -> Option<ScenarioKit> {
        match c {
            0 => Some(ScenarioKit::MarsStart),
            1 => Some(ScenarioKit::MarsLesson),
            2 => Some(ScenarioKit::TitanStart),
            3 => Some(ScenarioKit::TitanLesson),
            4 => Some(ScenarioKit::CeresStart),
            5 => Some(ScenarioKit::EuropaStart),
            6 => Some(ScenarioKit::PlutoStart),
            7 => Some(ScenarioKit::AsiCrisis),
            _ => None,
        }
    }
}

/// Finds a deterministic valid hex on `map` near `center` for `kind`, avoiding occupied hexes.
fn place_near_on(
    map: &LunarMap,
    structures: &mut std::collections::BTreeMap<HexCoord, Structure>,
    colonies: Option<&std::collections::BTreeMap<crate::ids::PlayerId, HexCoord>>,
    owner: crate::ids::PlayerId,
    center: HexCoord,
    kind: StructureKind,
) {
    let mut best: Option<HexCoord> = None;
    for r in 1..=6u32 {
        for c in center.spiral(r) {
            if structures.contains_key(&c)
                || colonies.is_some_and(|cols| cols.values().any(|col| *col == c))
            {
                continue;
            }
            if map.get(c).is_some_and(|t| buildings::allowed_on(kind, t)) {
                best = Some(c);
                break;
            }
        }
        if best.is_some() {
            break;
        }
    }
    if let Some(coord) = best {
        structures.insert(
            coord,
            Structure {
                kind,
                owner,
                coord,
                build_left: 0,
            },
        );
    }
}

/// Finds a deterministic valid lunar hex near `center` for `kind`, avoiding occupied hexes.
fn place_near(
    state: &mut GameState,
    owner: crate::ids::PlayerId,
    center: HexCoord,
    kind: StructureKind,
) {
    place_near_on(&state.map, &mut state.structures, None, owner, center, kind);
}

fn spawn_sat(
    state: &mut GameState,
    owner: crate::ids::PlayerId,
    kind: SatelliteKind,
    node: OrbitalNode,
) {
    let id = state.next_satellite;
    state.next_satellite = state.next_satellite.saturating_add(1);
    state.satellites.insert(
        id,
        Satellite {
            owner,
            kind,
            node,
            arrival_turn: 1,
        },
    );
}

/// Populates a balanced Phase 1 lunar infrastructure and arrived Mars colonies at turn 1.
pub(crate) fn apply_kit(state: &mut GameState, kit: ScenarioKit) {
    let starts: Vec<_> = state
        .map
        .starts()
        .iter()
        .map(|s| (s.player, s.coord))
        .collect();
    let mars_starts: Vec<_> = state
        .mars
        .as_ref()
        .map(|m: &LunarMap| m.starts().iter().map(|s| (s.player, s.coord)).collect())
        .unwrap_or_default();

    let lunar_kit = [
        StructureKind::SolarArray,
        StructureKind::SolarArray,
        StructureKind::IceMiner,
        StructureKind::Electrolyzer,
        StructureKind::Greenhouse,
        StructureKind::RegolithMine,
        StructureKind::RegolithMine,
        StructureKind::He3Extractor,
        StructureKind::Factory,
        StructureKind::Launchpad,
        StructureKind::MassDriver,
        StructureKind::Shipyard,
    ];

    for (player, base_coord) in &starts {
        for kind in lunar_kit {
            place_near(state, *player, *base_coord, kind);
        }
        for _ in 0..3 {
            spawn_sat(
                state,
                *player,
                SatelliteKind::ShipyardModule,
                OrbitalNode::LunarOrbit,
            );
        }
        for _ in 0..2 {
            spawn_sat(state, *player, SatelliteKind::SolarShade, OrbitalNode::L1);
        }
    }

    for (player, mars_coord) in &mars_starts {
        state.mars_colonies.insert(*player, *mars_coord);
    }

    let is_titan = matches!(kit, ScenarioKit::TitanStart | ScenarioKit::TitanLesson);
    let is_ceres = matches!(kit, ScenarioKit::CeresStart);
    let is_pluto = kit == ScenarioKit::PlutoStart;
    let is_europa = matches!(kit, ScenarioKit::EuropaStart | ScenarioKit::PlutoStart);
    let is_asi_crisis = kit == ScenarioKit::AsiCrisis;
    if is_asi_crisis {
        state.asi.enabled = true;
        for (player, base_coord) in &starts {
            place_near(state, *player, *base_coord, StructureKind::SolarArray);
            place_near(state, *player, *base_coord, StructureKind::SolarArray);
            place_near(state, *player, *base_coord, StructureKind::ComputeCore);
        }
    }
    if is_titan || is_ceres || is_europa || is_asi_crisis {
        if let Some(mars_map) = state.mars.as_ref() {
            let mars_kit = [
                StructureKind::SolarArray,
                StructureKind::SolarArray,
                StructureKind::SolarArray,
                StructureKind::GeothermalPlant,
                StructureKind::IceMiner,
                StructureKind::IceMiner,
                StructureKind::MoxiePlant,
                StructureKind::Greenhouse,
                StructureKind::Habitat,
                StructureKind::RegolithMine,
                StructureKind::SabatierPlant,
                StructureKind::MarsLaunchpad,
            ];
            for (player, mars_coord) in &mars_starts {
                for kind in mars_kit {
                    place_near_on(
                        mars_map,
                        &mut state.mars_structures,
                        Some(&state.mars_colonies),
                        *player,
                        *mars_coord,
                        kind,
                    );
                }
            }
        }
        if is_titan {
            let titan_starts: Vec<_> = state
                .titan
                .as_ref()
                .map(|m: &LunarMap| m.starts().iter().map(|s| (s.player, s.coord)).collect())
                .unwrap_or_default();
            for (player, titan_coord) in &titan_starts {
                state.titan_colonies.insert(*player, *titan_coord);
            }
        }
        if is_ceres || is_europa {
            let ceres_starts: Vec<_> = state
                .outer_surface(LayerId::Ceres)
                .map(|surf| {
                    surf.map
                        .starts()
                        .iter()
                        .map(|s| (s.player, s.coord))
                        .collect()
                })
                .unwrap_or_default();
            if let Some(surf) = state.outer_surface_mut(LayerId::Ceres) {
                for (player, ceres_coord) in &ceres_starts {
                    surf.colonies.insert(*player, *ceres_coord);
                }
                if is_europa {
                    let ceres_kit = [
                        StructureKind::SolarConcentrator,
                        StructureKind::SolarConcentrator,
                        StructureKind::IceMiner,
                        StructureKind::Electrolyzer,
                        StructureKind::Greenhouse,
                        StructureKind::Habitat,
                        StructureKind::RegolithMine,
                        StructureKind::BrineExtractor,
                        StructureKind::OrganicClayLab,
                        StructureKind::BeltDrydock,
                    ];
                    let map_clone = surf.map.clone();
                    for (player, ceres_coord) in &ceres_starts {
                        for kind in ceres_kit {
                            place_near_on(
                                &map_clone,
                                &mut surf.structures,
                                Some(&surf.colonies),
                                *player,
                                *ceres_coord,
                                kind,
                            );
                        }
                    }
                }
            }
        }
        if is_europa {
            let europa_starts: Vec<_> = state
                .outer_surface(LayerId::Europa)
                .map(|surf| {
                    surf.map
                        .starts()
                        .iter()
                        .map(|s| (s.player, s.coord))
                        .collect()
                })
                .unwrap_or_default();
            if let Some(surf) = state.outer_surface_mut(LayerId::Europa) {
                for (player, europa_coord) in &europa_starts {
                    surf.colonies.insert(*player, *europa_coord);
                }
            }
        }
    }

    if is_pluto {
        if let Some(surf) = state.outer_surface_mut(LayerId::Pluto) {
            surf.colonies
                .extend(surf.map.starts().iter().map(|s| (s.player, s.coord)));
        }
        for (player, _) in &starts {
            spawn_sat(
                state,
                *player,
                SatelliteKind::EnceladusRefuelDepot,
                OrbitalNode::EnceladusRefuel,
            );
        }
    }

    let base_stock = match kit {
        ScenarioKit::PlutoStart => Stock::ZERO
            .with(R::Oxygen, 180)
            .with(R::Water, 180)
            .with(R::Food, 180)
            .with(R::Energy, 180)
            .with(R::Credits, 1100)
            .with(R::Minerals, 770)
            .with(R::Helium3, 70)
            .with(R::Propellant, 230)
            .with(R::Hydrocarbons, 65),
        ScenarioKit::MarsStart => Stock::ZERO
            .with(R::Oxygen, 120)
            .with(R::Water, 120)
            .with(R::Food, 120)
            .with(R::Energy, 140)
            .with(R::Credits, 650)
            .with(R::Minerals, 380)
            .with(R::Propellant, 180)
            .with(R::Helium3, 30),
        ScenarioKit::MarsLesson => Stock::ZERO
            .with(R::Oxygen, 140)
            .with(R::Water, 140)
            .with(R::Food, 140)
            .with(R::Energy, 160)
            .with(R::Credits, 900)
            .with(R::Minerals, 600)
            .with(R::Propellant, 220)
            .with(R::Helium3, 40),
        ScenarioKit::TitanStart => Stock::ZERO
            .with(R::Oxygen, 140)
            .with(R::Water, 140)
            .with(R::Food, 140)
            .with(R::Energy, 160)
            .with(R::Credits, 850)
            .with(R::Minerals, 420)
            .with(R::Propellant, 220)
            .with(R::Helium3, 45)
            .with(R::Hydrocarbons, 24),
        ScenarioKit::TitanLesson => Stock::ZERO
            .with(R::Oxygen, 140)
            .with(R::Water, 140)
            .with(R::Food, 140)
            .with(R::Energy, 160)
            .with(R::Credits, 1200)
            .with(R::Minerals, 800)
            .with(R::Propellant, 260)
            .with(R::Helium3, 50)
            .with(R::Hydrocarbons, 60),
        ScenarioKit::CeresStart => Stock::ZERO
            .with(R::Oxygen, 140)
            .with(R::Water, 140)
            .with(R::Food, 140)
            .with(R::Energy, 160)
            .with(R::Credits, 820)
            .with(R::Minerals, 420)
            .with(R::Propellant, 210)
            .with(R::Helium3, 35),
        ScenarioKit::EuropaStart | ScenarioKit::AsiCrisis => Stock::ZERO
            .with(R::Oxygen, 140)
            .with(R::Water, 140)
            .with(R::Food, 140)
            .with(R::Energy, 160)
            .with(R::Credits, 920)
            .with(R::Minerals, 460)
            .with(R::Propellant, 230)
            .with(R::Helium3, 45),
    };

    let pluto_tiles = state
        .outer_surface(LayerId::Pluto)
        .map_or(0, |s| s.map.len());
    let ceres_tiles = state
        .outer_surface(LayerId::Ceres)
        .map_or(0, |s| s.map.len());
    let europa_tiles = state
        .outer_surface(LayerId::Europa)
        .map_or(0, |s| s.map.len());
    for p in &mut state.players {
        p.stock = base_stock.saturating_add(&p.superpower.starting_bonus());
        for g in GoalId::ALL {
            p.goals.complete(g, 1);
        }
        p.goals.closed_loop_streak = 5;
        p.goals.shield_streak = 3;
        p.mars_arrival = Some(1);
        let landing =
            rules::MARS_LANDING_LIFE_SUPPORT.saturating_add(&p.superpower.mars_landing_bonus());
        p.mars_life_stock = match kit {
            ScenarioKit::MarsStart
            | ScenarioKit::TitanStart
            | ScenarioKit::CeresStart
            | ScenarioKit::EuropaStart
            | ScenarioKit::PlutoStart
            | ScenarioKit::AsiCrisis => landing,
            ScenarioKit::MarsLesson | ScenarioKit::TitanLesson => landing.saturating_add(
                &Stock::ZERO
                    .with(R::Oxygen, 40)
                    .with(R::Water, 40)
                    .with(R::Food, 40)
                    .with(R::Energy, 40),
            ),
        };
        if is_titan {
            p.phase = PlayerPhase::Phase3;
            for g in MarsGoalId::ALL {
                p.mars_goals.complete(g, 1);
            }
            p.mars_goals.foothold_streak = rules::MARS_FOOTHOLD_TURNS;
            p.mars_goals.propellant_exported = rules::MARS_PROPELLANT_EXPORT_TARGET;
            p.mars_goals.atmo_contributed = crate::data::mars_climate::MARS_ATMO_PLAYER_TARGET;
            p.titan_arrival = Some(1);
            let titan_landing = rules::TITAN_LANDING_LIFE_SUPPORT
                .saturating_add(&p.superpower.titan_landing_bonus());
            p.titan_life_stock = match kit {
                ScenarioKit::TitanLesson => titan_landing.saturating_add(
                    &Stock::ZERO
                        .with(R::Oxygen, 45)
                        .with(R::Water, 45)
                        .with(R::Food, 45)
                        .with(R::Energy, 55),
                ),
                _ => titan_landing,
            };
        } else if is_ceres {
            p.phase = PlayerPhase::Phase2Complete;
            for g in MarsGoalId::ALL {
                p.mars_goals.complete(g, 1);
            }
            p.mars_goals.foothold_streak = rules::MARS_FOOTHOLD_TURNS;
            p.mars_goals.propellant_exported = rules::MARS_PROPELLANT_EXPORT_TARGET;
            p.mars_goals.atmo_contributed = crate::data::mars_climate::MARS_ATMO_PLAYER_TARGET;
            p.outer_surfaces.insert(
                LayerId::Ceres,
                PlayerSurfaceState {
                    arrival: Some(1),
                    life_stock: rules::CERES_LANDING_LIFE_SUPPORT,
                    explored: vec![false; ceres_tiles],
                    ..Default::default()
                },
            );
        } else if is_europa {
            p.phase = PlayerPhase::Phase2Complete;
            for g in MarsGoalId::ALL {
                p.mars_goals.complete(g, 1);
            }
            p.mars_goals.foothold_streak = rules::MARS_FOOTHOLD_TURNS;
            p.mars_goals.propellant_exported = rules::MARS_PROPELLANT_EXPORT_TARGET;
            p.mars_goals.atmo_contributed = crate::data::mars_climate::MARS_ATMO_PLAYER_TARGET;
            p.outer_surfaces.insert(
                LayerId::Ceres,
                PlayerSurfaceState {
                    arrival: Some(1),
                    life_stock: rules::CERES_LANDING_LIFE_SUPPORT,
                    explored: vec![false; ceres_tiles],
                    goal_done: [Some(1), Some(1), Some(1)],
                    foothold_streak: rules::CERES_FOOTHOLD_TURNS,
                    export_total: rules::CERES_EXPORT_TARGET,
                    science_total: crate::data::ceres_climate::CERES_SCIENCE_PLAYER_TARGET,
                    ..Default::default()
                },
            );
            p.astrobiology
                .unlock_pillar(crate::astrobiology::AstrobiologyPillar::Ceres, 1);
            p.outer_surfaces.insert(
                LayerId::Europa,
                PlayerSurfaceState {
                    arrival: Some(1),
                    life_stock: rules::EUROPA_LANDING_LIFE_SUPPORT,
                    explored: vec![false; europa_tiles],
                    ..Default::default()
                },
            );
        } else {
            p.phase = PlayerPhase::Phase2;
        }
        if is_pluto {
            use crate::astrobiology::AstrobiologyPillar as Pillar;
            for completed in [
                Pillar::Ceres,
                Pillar::Europa,
                Pillar::Enceladus,
                Pillar::Titan,
            ] {
                p.astrobiology.unlock_pillar(completed, 1);
            }
            if let Some(europa) = p.outer_surfaces.get_mut(&LayerId::Europa) {
                europa.goal_done = [Some(1); 3];
            }
            p.outer_surfaces.insert(
                LayerId::Pluto,
                PlayerSurfaceState {
                    arrival: Some(1),
                    life_stock: crate::data::odyssey::PLUTO_LANDING_LIFE,
                    explored: vec![false; pluto_tiles],
                    ..Default::default()
                },
            );
        }
        if is_asi_crisis {
            p.asi.research = crate::data::asi::ASI_DISCOVERY_THRESHOLD - 20;
        }
    }

    state.update_vision();
}
