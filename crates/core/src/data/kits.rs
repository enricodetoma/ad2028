//! Victory modes and deterministic scenario starting kits (ADR 0005, ADR 0006).

use crate::data::buildings;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::goals::{GoalId, PlayerPhase};
use crate::hex::HexCoord;
use crate::map::LunarMap;
use crate::resources::{ResourceKind as R, Stock};
use crate::state::{GameState, Satellite, Structure, StructureKind};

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
}

impl VictoryMode {
    /// All modes in code order.
    pub const ALL: [VictoryMode; 3] = [
        VictoryMode::FullCampaign,
        VictoryMode::Phase1Only,
        VictoryMode::MarsScenario,
    ];

    /// Stable snake_case key; locale keys are `victory_mode.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            VictoryMode::FullCampaign => "full_campaign",
            VictoryMode::Phase1Only => "phase1_only",
            VictoryMode::MarsScenario => "mars_scenario",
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
}

impl ScenarioKit {
    /// All kits in code order.
    pub const ALL: [ScenarioKit; 2] = [ScenarioKit::MarsStart, ScenarioKit::MarsLesson];

    /// Stable snake_case key.
    pub const fn key(self) -> &'static str {
        match self {
            ScenarioKit::MarsStart => "mars_start",
            ScenarioKit::MarsLesson => "mars_lesson",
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
            _ => None,
        }
    }
}

/// Finds a deterministic valid lunar hex near `center` for `kind`, avoiding occupied hexes.
fn place_near(
    state: &mut GameState,
    owner: crate::ids::PlayerId,
    center: HexCoord,
    kind: StructureKind,
) {
    let mut best: Option<HexCoord> = None;
    for r in 1..=6u32 {
        for c in center.spiral(r) {
            if state.structures.contains_key(&c) {
                continue;
            }
            if state
                .map
                .get(c)
                .is_some_and(|t| buildings::allowed_on(kind, t))
            {
                best = Some(c);
                break;
            }
        }
        if best.is_some() {
            break;
        }
    }
    if let Some(coord) = best {
        state.structures.insert(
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

    let base_stock = match kit {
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
    };

    for p in &mut state.players {
        p.stock = base_stock.saturating_add(&p.superpower.starting_bonus());
        p.phase = PlayerPhase::Phase2;
        for g in GoalId::ALL {
            p.goals.complete(g, 1);
        }
        p.goals.closed_loop_streak = 5;
        p.goals.shield_streak = 3;
        p.mars_arrival = Some(1);
        let landing =
            rules::MARS_LANDING_LIFE_SUPPORT.saturating_add(&p.superpower.mars_landing_bonus());
        p.mars_life_stock = match kit {
            ScenarioKit::MarsStart => landing,
            ScenarioKit::MarsLesson => landing.saturating_add(
                &Stock::ZERO
                    .with(R::Oxygen, 40)
                    .with(R::Water, 40)
                    .with(R::Food, 40)
                    .with(R::Energy, 40),
            ),
        };
    }

    state.update_vision();
}
