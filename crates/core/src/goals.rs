//! Phase 1, Phase 2 (Mars), and Phase 3 (Titan) completion goals and per-player phase state.

use crate::astrobiology::AstrobiologyPillar;
use crate::climate::shadow_share_permille;
use crate::data::ceres_climate;
use crate::data::climate as tables;
use crate::data::europa_climate;
use crate::data::kits::VictoryMode;
use crate::data::mars_climate;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::data::titan_climate;
use crate::hash::Fnv1a64;
use crate::layer::LayerId;
use crate::state::{GameState, StructureKind};
use crate::turn::Event;

/// Pluto chapter goal keys in the shared surface progress array's code order.
pub const PLUTO_GOAL_KEYS: [&str; 3] = [
    "kuiper_outpost",
    "astrobiology_synthesis",
    "beyond_the_solar_system",
];

/// A Phase 1 completion goal. Codes are stable (locale keys `goal.<name>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum GoalId {
    /// Oxygen, water, food and energy positive for several turns without Earth cargo.
    ClosedLoop = 0,
    /// An operational electromagnetic catapult.
    MassDriver = 1,
    /// Active shadow share at 100 % of the quota, held for several turns.
    SolarShield = 2,
    /// The Mars colony ship frame assembled in lunar orbit or at L2.
    CislunarShipyard = 3,
}

impl GoalId {
    /// Number of Phase 1 goals.
    pub const COUNT: usize = 4;

    /// All Phase 1 goals in code order.
    pub const ALL: [GoalId; Self::COUNT] = [
        GoalId::ClosedLoop,
        GoalId::MassDriver,
        GoalId::SolarShield,
        GoalId::CislunarShipyard,
    ];

    /// Stable snake_case key; locale keys are `goal.<key>.name` / `.desc`.
    pub const fn key(self) -> &'static str {
        match self {
            GoalId::ClosedLoop => "closed_loop",
            GoalId::MassDriver => "mass_driver",
            GoalId::SolarShield => "solar_shield",
            GoalId::CislunarShipyard => "cislunar_shipyard",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// A Phase 2 (Mars) completion goal. Codes are stable (locale keys `goal.<name>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum MarsGoalId {
    /// Self-sufficient Mars colony (habitat, local life support, power, no supply drops).
    Foothold = 0,
    /// Sustained Mars–Moon propellant export link.
    PropellantLink = 1,
    /// Mars terraforming atmosphere milestone (personal + global threshold).
    Terraforming = 2,
}

impl MarsGoalId {
    /// Number of Phase 2 goals.
    pub const COUNT: usize = 3;

    /// All Phase 2 goals in code order.
    pub const ALL: [MarsGoalId; Self::COUNT] = [
        MarsGoalId::Foothold,
        MarsGoalId::PropellantLink,
        MarsGoalId::Terraforming,
    ];

    /// Stable snake_case key; locale keys are `goal.<key>.name` / `.desc`.
    pub const fn key(self) -> &'static str {
        match self {
            MarsGoalId::Foothold => "mars_foothold",
            MarsGoalId::PropellantLink => "mars_propellant_link",
            MarsGoalId::Terraforming => "mars_terraforming",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// A Phase 3 (Titan) completion goal. Codes are stable (locale keys `titan_goal.<name>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum TitanGoalId {
    /// Self-sufficient cryogenic Titan colony (life support, power, no supply drops).
    CryoFoothold = 0,
    /// Two-stage Hydrocarbons -> Tholin/Propellant hub with sustained export.
    HydrocarbonHub = 1,
    /// Subsurface water-ammonia ocean breach (personal + global science threshold).
    SubsurfaceOcean = 2,
}

impl TitanGoalId {
    /// Number of Phase 3 goals.
    pub const COUNT: usize = 3;

    /// All Phase 3 goals in code order.
    pub const ALL: [TitanGoalId; Self::COUNT] = [
        TitanGoalId::CryoFoothold,
        TitanGoalId::HydrocarbonHub,
        TitanGoalId::SubsurfaceOcean,
    ];

    /// Stable snake_case key; locale keys are `titan_goal.<key>.name` / `.desc`.
    pub const fn key(self) -> &'static str {
        match self {
            TitanGoalId::CryoFoothold => "cryo_foothold",
            TitanGoalId::HydrocarbonHub => "hydrocarbon_hub",
            TitanGoalId::SubsurfaceOcean => "subsurface_ocean",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// A Ceres completion goal. Codes are stable (locale keys `ceres_goal.<key>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum CeresGoalId {
    /// Self-sufficient Main Belt colony (life support, power, no supply drops).
    CeresFoothold = 0,
    /// Low-gravity drydock & brine logistics hub exporting outer-system propellant.
    BeltSteppingStone = 1,
    /// Prebiotic brine + organic-clay survey unlocking Astrobiology Pillar 1 (`BioRegenEcology`).
    CeresPrebioticSurvey = 2,
}

impl CeresGoalId {
    /// Number of Ceres goals.
    pub const COUNT: usize = 3;

    /// All Ceres goals in code order.
    pub const ALL: [CeresGoalId; Self::COUNT] = [
        CeresGoalId::CeresFoothold,
        CeresGoalId::BeltSteppingStone,
        CeresGoalId::CeresPrebioticSurvey,
    ];

    /// Stable snake_case key; locale keys are `ceres_goal.<key>.name` / `.desc`.
    pub const fn key(self) -> &'static str {
        match self {
            CeresGoalId::CeresFoothold => "ceres_foothold",
            CeresGoalId::BeltSteppingStone => "belt_stepping_stone",
            CeresGoalId::CeresPrebioticSurvey => "ceres_prebiotic_survey",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// A Europa completion goal. Codes are stable (locale keys `europa_goal.<key>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum EuropaGoalId {
    /// Shielded sub-ice colony (`IceVaultHabitat` + positive life support without supply drops).
    ShieldedSubIceColony = 0,
    /// Tidally powered Jovian infrastructure (`TidalHarness` + `JovianLaunchpad` + `ClipperProbe` + export).
    JovianInfrastructure = 1,
    /// Subsurface ocean life search unlocking Astrobiology Pillar 2 (`RadiotrophicShielding`).
    EuropaOceanLifeSearch = 2,
}

impl EuropaGoalId {
    /// Number of Europa goals.
    pub const COUNT: usize = 3;

    /// All Europa goals in code order.
    pub const ALL: [EuropaGoalId; Self::COUNT] = [
        EuropaGoalId::ShieldedSubIceColony,
        EuropaGoalId::JovianInfrastructure,
        EuropaGoalId::EuropaOceanLifeSearch,
    ];

    /// Stable snake_case key; locale keys are `europa_goal.<key>.name` / `.desc`.
    pub const fn key(self) -> &'static str {
        match self {
            EuropaGoalId::ShieldedSubIceColony => "shielded_sub_ice_colony",
            EuropaGoalId::JovianInfrastructure => "jovian_infrastructure",
            EuropaGoalId::EuropaOceanLifeSearch => "europa_ocean_life_search",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Where a player stands in the campaign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PlayerPhase {
    /// Working on the four Phase 1 goals.
    Phase1 = 0,
    /// All four Phase 1 goals done; ready to launch a Mars colony ship.
    Phase1Complete = 1,
    /// Active in Phase 2 (colony ship launched or operating on Mars).
    Phase2 = 2,
    /// All three Mars goals completed; ready to launch a Titan expedition.
    Phase2Complete = 3,
    /// Active in Phase 3 (expedition launched or operating on Titan).
    Phase3 = 4,
    /// All three Titan goals completed.
    Phase3Complete = 5,
}

impl PlayerPhase {
    /// Stable snake_case key; locale keys are `phase.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            PlayerPhase::Phase1 => "phase1",
            PlayerPhase::Phase1Complete => "phase1_complete",
            PlayerPhase::Phase2 => "phase2",
            PlayerPhase::Phase2Complete => "phase2_complete",
            PlayerPhase::Phase3 => "phase3",
            PlayerPhase::Phase3Complete => "phase3_complete",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Progress towards Phase 1 goals. Completed goals latch (they stay done).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct GoalProgress {
    /// Consecutive turns of positive life-support balance without cargo arrivals.
    pub closed_loop_streak: u8,
    /// Consecutive turns with shade share at 100 % or more.
    pub shield_streak: u8,
    /// Turn on which each goal was completed.
    pub done: [Option<u32>; GoalId::COUNT],
}

impl GoalProgress {
    /// Whether a goal is completed.
    pub fn is_done(&self, goal: GoalId) -> bool {
        self.done.get(goal as usize).is_some_and(|d| d.is_some())
    }

    /// Whether all four goals are completed.
    pub fn all_done(&self) -> bool {
        self.done.iter().all(|d| d.is_some())
    }

    /// Marks a goal done on `turn` (no effect if already done). Returns whether it changed.
    pub fn complete(&mut self, goal: GoalId, turn: u32) -> bool {
        match self.done.get_mut(goal as usize) {
            Some(slot) if slot.is_none() => {
                *slot = Some(turn);
                true
            }
            _ => false,
        }
    }

    /// Mixes the progress into a state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u8(self.closed_loop_streak);
        h.write_u8(self.shield_streak);
        for d in &self.done {
            h.write_u32(d.unwrap_or(0));
        }
    }
}

/// Progress towards Phase 2 (Mars) goals. Completed goals latch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MarsGoalProgress {
    /// Consecutive turns the Mars self-sufficiency foothold conditions held.
    pub foothold_streak: u8,
    /// Cumulative propellant exported from Mars to Moon/orbit.
    pub propellant_exported: i64,
    /// Cumulative atmosphere added to Mars by this player.
    pub atmo_contributed: i64,
    /// Turn on which each Mars goal was completed.
    pub done: [Option<u32>; MarsGoalId::COUNT],
}

impl MarsGoalProgress {
    /// Whether a Mars goal is completed.
    pub fn is_done(&self, goal: MarsGoalId) -> bool {
        self.done.get(goal as usize).is_some_and(|d| d.is_some())
    }

    /// Whether all three Mars goals are completed.
    pub fn all_done(&self) -> bool {
        self.done.iter().all(|d| d.is_some())
    }

    /// Marks a Mars goal done on `turn` (no effect if already done). Returns whether it changed.
    pub fn complete(&mut self, goal: MarsGoalId, turn: u32) -> bool {
        match self.done.get_mut(goal as usize) {
            Some(slot) if slot.is_none() => {
                *slot = Some(turn);
                true
            }
            _ => false,
        }
    }

    /// Mixes the Mars goal progress into a state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u8(self.foothold_streak);
        h.write_i64(self.propellant_exported);
        h.write_i64(self.atmo_contributed);
        for d in &self.done {
            h.write_u32(d.unwrap_or(0));
        }
    }
}

/// Progress towards Phase 3 (Titan) goals. Completed goals latch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TitanGoalProgress {
    /// Consecutive turns the Titan cryogenic self-sufficiency foothold conditions held.
    pub foothold_streak: u8,
    /// Cumulative hydrocarbon propellant exported from Titan to the network.
    pub propellant_exported: i64,
    /// Cumulative subsurface ocean science contributed by this player.
    pub ocean_science: i64,
    /// Turn on which each Titan goal was completed.
    pub done: [Option<u32>; TitanGoalId::COUNT],
}

impl TitanGoalProgress {
    /// Whether a Titan goal is completed.
    pub fn is_done(&self, goal: TitanGoalId) -> bool {
        self.done.get(goal as usize).is_some_and(|d| d.is_some())
    }

    /// Whether all three Titan goals are completed.
    pub fn all_done(&self) -> bool {
        self.done.iter().all(|d| d.is_some())
    }

    /// Marks a Titan goal done on `turn` (no effect if already done). Returns whether it changed.
    pub fn complete(&mut self, goal: TitanGoalId, turn: u32) -> bool {
        match self.done.get_mut(goal as usize) {
            Some(slot) if slot.is_none() => {
                *slot = Some(turn);
                true
            }
            _ => false,
        }
    }

    /// Mixes the Titan goal progress into a state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u8(self.foothold_streak);
        h.write_i64(self.propellant_exported);
        h.write_i64(self.ocean_science);
        for d in &self.done {
            h.write_u32(d.unwrap_or(0));
        }
    }
}

/// Evaluates Phase 1, Phase 2, and Phase 3 goals at the end of a turn and handles phase transitions.
pub(crate) fn evaluate(state: &mut GameState, events: &mut Vec<Event>) {
    if state.asi.phase == crate::asi::AsiPhase::TotalDefeat {
        return;
    }
    let turn = state.turn;
    let n_players = state.players.len();
    let global_atmo = state.mars_atmosphere;
    let global_atmo_target = mars_climate::mars_atmo_global_target(n_players);
    let global_ocean = state.titan_ocean_mapped;
    let global_ocean_target = titan_climate::titan_ocean_global_target(n_players);

    for pi in 0..state.players.len() {
        let Some(id) = state.players.get(pi).map(|p| p.id) else {
            continue;
        };
        if state.players.get(pi).is_some_and(|p| p.asi.eliminated) {
            continue;
        }
        let has_moon_base = crate::asi::player_has_base_on(state, id, LayerId::Moon);
        let md = state
            .structures
            .values()
            .any(|s| s.owner == id && s.kind == StructureKind::MassDriver && s.operational());
        let modules = state
            .satellites
            .values()
            .filter(|s| {
                s.owner == id
                    && s.kind == SatelliteKind::ShipyardModule
                    && s.arrival_turn <= turn
                    && matches!(s.node, OrbitalNode::LunarOrbit | OrbitalNode::L2)
            })
            .count();

        let has_mars_colony = state.mars_colonies.contains_key(&id);
        let has_mars_infra = has_mars_colony
            && [
                StructureKind::Habitat,
                StructureKind::IceMiner,
                StructureKind::MoxiePlant,
                StructureKind::Greenhouse,
            ]
            .iter()
            .all(|k| {
                state
                    .mars_structures
                    .values()
                    .any(|s| s.owner == id && s.kind == *k && s.operational())
            })
            && state.mars_structures.values().any(|s| {
                s.owner == id
                    && s.operational()
                    && matches!(
                        s.kind,
                        StructureKind::SolarArray
                            | StructureKind::GeothermalPlant
                            | StructureKind::Reactor
                    )
            });

        let has_titan_colony = state.titan_colonies.contains_key(&id);
        let has_titan_op = |k: StructureKind| {
            state
                .titan_structures
                .values()
                .any(|s| s.owner == id && s.kind == k && s.operational())
        };
        let has_titan_infra = has_titan_colony
            && [
                StructureKind::Habitat,
                StructureKind::IceMiner,
                StructureKind::Electrolyzer,
                StructureKind::Greenhouse,
            ]
            .iter()
            .all(|k| has_titan_op(*k))
            && state.titan_structures.values().any(|s| {
                s.owner == id
                    && s.operational()
                    && matches!(
                        s.kind,
                        StructureKind::CryoTurbine
                            | StructureKind::RtgArray
                            | StructureKind::Reactor
                    )
            });
        let has_hub_infra = has_titan_colony
            && has_titan_op(StructureKind::MethaneHarvester)
            && has_titan_op(StructureKind::TholinRefinery)
            && has_titan_op(StructureKind::TitanSpaceport);
        let has_ocean_drill = has_titan_colony && has_titan_op(StructureKind::OceanDrill);

        let Some(p) = state.players.get_mut(pi) else {
            continue;
        };
        if p.phase == PlayerPhase::Phase3 {
            if !has_titan_colony {
                continue;
            }
            let titan_positive = rules::LIFE_SUPPORT
                .iter()
                .all(|k| p.titan_last_net.get(*k) > 0);
            let foothold_ok = has_titan_infra
                && titan_positive
                && !p.titan_in_shortage
                && p.last_titan_supply_turn != Some(turn);
            p.titan_goals.foothold_streak = if foothold_ok {
                p.titan_goals.foothold_streak.saturating_add(1)
            } else {
                0
            };

            let mut newly_titan = Vec::new();
            if p.titan_goals.foothold_streak >= rules::TITAN_FOOTHOLD_TURNS
                && p.titan_goals.complete(TitanGoalId::CryoFoothold, turn)
            {
                newly_titan.push(TitanGoalId::CryoFoothold);
                events.push(Event::TitanFootholdEstablished { player: id });
            }
            if has_hub_infra
                && p.titan_goals.propellant_exported >= rules::TITAN_PROPELLANT_EXPORT_TARGET
                && p.titan_goals.complete(TitanGoalId::HydrocarbonHub, turn)
            {
                newly_titan.push(TitanGoalId::HydrocarbonHub);
            }
            if has_ocean_drill
                && p.titan_goals.ocean_science >= titan_climate::TITAN_OCEAN_PLAYER_TARGET
                && global_ocean >= global_ocean_target
                && p.titan_goals.complete(TitanGoalId::SubsurfaceOcean, turn)
            {
                newly_titan.push(TitanGoalId::SubsurfaceOcean);
            }
            for goal in newly_titan {
                events.push(Event::TitanGoalCompleted { player: id, goal });
            }
            if p.titan_goals.all_done() {
                p.phase = PlayerPhase::Phase3Complete;
                events.push(Event::Phase3Completed { player: id });
            }
            continue;
        }
        if p.phase == PlayerPhase::Phase2 {
            if !has_mars_colony {
                continue;
            }
            // Goal 1 (Mars): self-sufficient life-support network, positive net, no supply pod this turn.
            let mars_positive = rules::LIFE_SUPPORT
                .iter()
                .all(|k| p.mars_last_net.get(*k) > 0);
            let foothold_ok = has_mars_infra
                && mars_positive
                && !p.mars_in_shortage
                && p.last_mars_supply_turn != Some(turn);
            p.mars_goals.foothold_streak = if foothold_ok {
                p.mars_goals.foothold_streak.saturating_add(1)
            } else {
                0
            };

            let mut newly_mars = Vec::new();
            if p.mars_goals.foothold_streak >= rules::MARS_FOOTHOLD_TURNS
                && p.mars_goals.complete(MarsGoalId::Foothold, turn)
            {
                newly_mars.push(MarsGoalId::Foothold);
                events.push(Event::MarsFootholdEstablished { player: id });
            }
            if p.mars_goals.propellant_exported >= rules::MARS_PROPELLANT_EXPORT_TARGET
                && p.mars_goals.complete(MarsGoalId::PropellantLink, turn)
            {
                newly_mars.push(MarsGoalId::PropellantLink);
            }
            if p.mars_goals.atmo_contributed >= mars_climate::MARS_ATMO_PLAYER_TARGET
                && global_atmo >= global_atmo_target
                && p.mars_goals.complete(MarsGoalId::Terraforming, turn)
            {
                newly_mars.push(MarsGoalId::Terraforming);
            }
            for goal in newly_mars {
                events.push(Event::MarsGoalCompleted { player: id, goal });
            }
            if p.mars_goals.all_done() {
                p.phase = PlayerPhase::Phase2Complete;
                events.push(Event::Phase2Completed { player: id });
            }
            continue;
        }
        if p.phase != PlayerPhase::Phase1 || !has_moon_base {
            continue;
        }

        // Phase 1 Goal 1: positive balances, no shortage, no cargo arrival this turn.
        let positive = rules::LIFE_SUPPORT.iter().all(|k| p.last_net.get(*k) > 0);
        let cond = positive && !p.in_shortage && p.last_cargo_turn != Some(turn);
        p.goals.closed_loop_streak = if cond {
            p.goals.closed_loop_streak.saturating_add(1)
        } else {
            0
        };
        // Phase 1 Goal 3: shade share at 100 % held for several turns.
        let share = shadow_share_permille(turn, n_players, p.shade);
        p.goals.shield_streak = if share >= 1000 {
            p.goals.shield_streak.saturating_add(1)
        } else {
            0
        };

        let mut newly = Vec::new();
        if p.goals.closed_loop_streak >= tables::CLOSED_LOOP_TURNS
            && p.goals.complete(GoalId::ClosedLoop, turn)
        {
            newly.push(GoalId::ClosedLoop);
        }
        if md && p.goals.complete(GoalId::MassDriver, turn) {
            newly.push(GoalId::MassDriver);
        }
        if p.goals.shield_streak >= tables::SHIELD_HOLD_TURNS
            && p.goals.complete(GoalId::SolarShield, turn)
        {
            newly.push(GoalId::SolarShield);
        }
        if u32::try_from(modules).unwrap_or(0) >= orbit::SHIPYARD_MODULES_REQUIRED
            && p.goals.complete(GoalId::CislunarShipyard, turn)
        {
            newly.push(GoalId::CislunarShipyard);
        }
        for goal in newly {
            events.push(Event::GoalCompleted { player: id, goal });
        }
        if p.goals.all_done() {
            p.phase = PlayerPhase::Phase1Complete;
            events.push(Event::Phase1Completed { player: id });
        }
    }

    // Ceres goals (evaluated whenever the Ceres surface is present).
    if state.outer_surface(LayerId::Ceres).is_some() {
        let global_ceres = state
            .outer_surface(LayerId::Ceres)
            .map_or(0, |s| s.global_metric);
        let global_ceres_target = ceres_climate::ceres_science_global_target(n_players);
        for pi in 0..state.players.len() {
            let Some(id) = state.players.get(pi).map(|p| p.id) else {
                continue;
            };
            let Some(surf) = state.outer_surface(LayerId::Ceres) else {
                continue;
            };
            if !surf.colonies.contains_key(&id) {
                continue;
            }
            let has_op = |k: StructureKind| {
                surf.structures
                    .values()
                    .any(|s| s.owner == id && s.kind == k && s.operational())
            };
            let has_ceres_infra = [
                StructureKind::Habitat,
                StructureKind::IceMiner,
                StructureKind::Electrolyzer,
                StructureKind::Greenhouse,
            ]
            .iter()
            .all(|k| has_op(*k))
                && surf.structures.values().any(|s| {
                    s.owner == id
                        && s.operational()
                        && matches!(
                            s.kind,
                            StructureKind::SolarConcentrator
                                | StructureKind::RtgArray
                                | StructureKind::Reactor
                                | StructureKind::SolarArray
                        )
                });
            let has_drydock_infra =
                has_op(StructureKind::BeltDrydock) && has_op(StructureKind::BrineExtractor);
            let has_survey_infra =
                has_op(StructureKind::BrineExtractor) && has_op(StructureKind::OrganicClayLab);

            let Some(p) = state.players.get_mut(pi) else {
                continue;
            };
            let mut unlock_ceres_pillar = false;
            if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Ceres) {
                let positive = rules::LIFE_SUPPORT.iter().all(|k| ps.last_net.get(*k) > 0);
                let foothold_ok = has_ceres_infra
                    && positive
                    && !ps.in_shortage
                    && ps.last_supply_turn != Some(turn);
                ps.foothold_streak = if foothold_ok {
                    ps.foothold_streak.saturating_add(1)
                } else {
                    0
                };

                if ps.foothold_streak >= rules::CERES_FOOTHOLD_TURNS && ps.goal_done[0].is_none() {
                    ps.goal_done[0] = Some(turn);
                    events.push(Event::SurfaceGoalCompleted {
                        layer: LayerId::Ceres,
                        player: id,
                        goal_index: CeresGoalId::CeresFoothold.code(),
                    });
                }
                if has_drydock_infra
                    && ps.export_total >= rules::CERES_EXPORT_TARGET
                    && ps.goal_done[1].is_none()
                {
                    ps.goal_done[1] = Some(turn);
                    events.push(Event::SurfaceGoalCompleted {
                        layer: LayerId::Ceres,
                        player: id,
                        goal_index: CeresGoalId::BeltSteppingStone.code(),
                    });
                }
                if has_survey_infra
                    && ps.science_total >= ceres_climate::CERES_SCIENCE_PLAYER_TARGET
                    && global_ceres >= global_ceres_target
                    && ps.goal_done[2].is_none()
                {
                    ps.goal_done[2] = Some(turn);
                    events.push(Event::SurfaceGoalCompleted {
                        layer: LayerId::Ceres,
                        player: id,
                        goal_index: CeresGoalId::CeresPrebioticSurvey.code(),
                    });
                    unlock_ceres_pillar = true;
                }
            }
            if unlock_ceres_pillar
                && p.astrobiology
                    .unlock_pillar(AstrobiologyPillar::Ceres, turn)
            {
                events.push(Event::AstrobiologyDiscovery {
                    player: id,
                    pillar: AstrobiologyPillar::Ceres,
                    tech: AstrobiologyPillar::Ceres.tech(),
                });
            }
        }
    }

    // Europa goals (evaluated whenever the Europa surface is present).
    if state.outer_surface(LayerId::Europa).is_some() {
        let global_europa = state
            .outer_surface(LayerId::Europa)
            .map_or(0, |s| s.global_metric);
        let global_europa_target = europa_climate::europa_science_global_target(n_players);
        for pi in 0..state.players.len() {
            let Some(id) = state.players.get(pi).map(|p| p.id) else {
                continue;
            };
            let Some(surf) = state.outer_surface(LayerId::Europa) else {
                continue;
            };
            if !surf.colonies.contains_key(&id) {
                continue;
            }
            let has_op = |k: StructureKind| {
                surf.structures
                    .values()
                    .any(|s| s.owner == id && s.kind == k && s.operational())
            };
            let has_europa_infra = has_op(StructureKind::IceVaultHabitat)
                && (has_op(StructureKind::IceMiner) || has_op(StructureKind::CryobotDock))
                && (has_op(StructureKind::RadiolysisCollector)
                    || has_op(StructureKind::Electrolyzer))
                && has_op(StructureKind::Greenhouse)
                && surf.structures.values().any(|s| {
                    s.owner == id
                        && s.operational()
                        && matches!(
                            s.kind,
                            StructureKind::TidalHarness
                                | StructureKind::RtgArray
                                | StructureKind::Reactor
                        )
                });
            let clippers = state
                .satellites
                .values()
                .filter(|s| {
                    s.owner == id
                        && s.kind == SatelliteKind::ClipperProbe
                        && s.node == OrbitalNode::JovianFlyby
                        && s.arrival_turn <= turn
                })
                .count();
            let has_jovian_infra = has_op(StructureKind::TidalHarness)
                && has_op(StructureKind::JovianLaunchpad)
                && clippers >= 1;
            let has_ocean_labs =
                has_op(StructureKind::CryobotDock) && has_op(StructureKind::AstroBioLab);

            let Some(p) = state.players.get_mut(pi) else {
                continue;
            };
            let mut unlock_europa_pillar = false;
            if let Some(ps) = p.outer_surfaces.get_mut(&LayerId::Europa) {
                let positive = rules::LIFE_SUPPORT.iter().all(|k| ps.last_net.get(*k) > 0);
                let foothold_ok = has_europa_infra
                    && positive
                    && !ps.in_shortage
                    && ps.last_supply_turn != Some(turn);
                ps.foothold_streak = if foothold_ok {
                    ps.foothold_streak.saturating_add(1)
                } else {
                    0
                };

                if ps.foothold_streak >= rules::EUROPA_FOOTHOLD_TURNS && ps.goal_done[0].is_none() {
                    ps.goal_done[0] = Some(turn);
                    events.push(Event::SurfaceGoalCompleted {
                        layer: LayerId::Europa,
                        player: id,
                        goal_index: EuropaGoalId::ShieldedSubIceColony.code(),
                    });
                }
                if has_jovian_infra
                    && ps.export_total >= rules::EUROPA_EXPORT_TARGET
                    && ps.goal_done[1].is_none()
                {
                    ps.goal_done[1] = Some(turn);
                    events.push(Event::SurfaceGoalCompleted {
                        layer: LayerId::Europa,
                        player: id,
                        goal_index: EuropaGoalId::JovianInfrastructure.code(),
                    });
                }
                if has_ocean_labs
                    && ps.science_total >= europa_climate::EUROPA_SCIENCE_PLAYER_TARGET
                    && global_europa >= global_europa_target
                    && ps.goal_done[2].is_none()
                {
                    ps.goal_done[2] = Some(turn);
                    events.push(Event::SurfaceGoalCompleted {
                        layer: LayerId::Europa,
                        player: id,
                        goal_index: EuropaGoalId::EuropaOceanLifeSearch.code(),
                    });
                    unlock_europa_pillar = true;
                }
            }
            if unlock_europa_pillar
                && p.astrobiology
                    .unlock_pillar(AstrobiologyPillar::Europa, turn)
            {
                events.push(Event::AstrobiologyDiscovery {
                    player: id,
                    pillar: AstrobiologyPillar::Europa,
                    tech: AstrobiologyPillar::Europa.tech(),
                });
            }
        }
    }

    // The Mars Pioneer flag belongs to a *team*: granted when every member finishes Phase 1.
    if state.pioneers.is_empty() {
        let mut teams: Vec<_> = state.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        for team in teams {
            let members: Vec<_> = state.players.iter().filter(|p| p.team == team).collect();
            if !members.is_empty() && members.iter().all(|p| p.phase != PlayerPhase::Phase1) {
                for m in members {
                    state.pioneers.push(m.id);
                    events.push(Event::MartianPioneer { player: m.id });
                }
            }
        }
        state.pioneers.sort();
    }

    // The Saturnian Pioneer flag belongs to a *team*: granted when every member finishes Phase 2.
    if state.victory_mode != VictoryMode::TitanScenario && state.titan_pioneers.is_empty() {
        let mut teams: Vec<_> = state.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        for team in teams {
            let members: Vec<_> = state.players.iter().filter(|p| p.team == team).collect();
            if !members.is_empty()
                && members.iter().all(|p| {
                    matches!(
                        p.phase,
                        PlayerPhase::Phase2Complete
                            | PlayerPhase::Phase3
                            | PlayerPhase::Phase3Complete
                    )
                })
            {
                for m in members {
                    state.titan_pioneers.push(m.id);
                    events.push(Event::SaturnianPioneer { player: m.id });
                }
            }
        }
        state.titan_pioneers.sort();
    }

    // Mars campaign victory (`FullCampaign` / `MarsScenario` only): first team whose members all finish Phase 2.
    if matches!(
        state.victory_mode,
        VictoryMode::FullCampaign | VictoryMode::MarsScenario
    ) && state.mars_winners.is_empty()
    {
        let mut teams: Vec<_> = state.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        for team in teams {
            let members: Vec<_> = state.players.iter().filter(|p| p.team == team).collect();
            if !members.is_empty()
                && members
                    .iter()
                    .all(|p| p.phase == PlayerPhase::Phase2Complete)
            {
                for m in members {
                    state.mars_winners.push(m.id);
                    events.push(Event::MarsCampaignWon { player: m.id });
                }
            }
        }
        state.mars_winners.sort();
    }

    // Titan / Grand Campaign victory (`GrandCampaign` / `TitanScenario`): first team whose members all finish Phase 3.
    if matches!(
        state.victory_mode,
        VictoryMode::GrandCampaign | VictoryMode::TitanScenario
    ) && state.titan_winners.is_empty()
    {
        let mut teams: Vec<_> = state.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        for team in teams {
            let members: Vec<_> = state.players.iter().filter(|p| p.team == team).collect();
            if !members.is_empty()
                && members
                    .iter()
                    .all(|p| p.phase == PlayerPhase::Phase3Complete)
            {
                for m in members {
                    state.titan_winners.push(m.id);
                    events.push(Event::TitanCampaignWon { player: m.id });
                }
            }
        }
        state.titan_winners.sort();
    }

    // Standalone Ceres scenario victory (`VictoryMode::CeresScenario`).
    if state.victory_mode == VictoryMode::CeresScenario
        && !state.outer_winners.contains_key(&LayerId::Ceres)
    {
        let mut teams: Vec<_> = state.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        let mut winners = Vec::new();
        for team in teams {
            let members: Vec<_> = state.players.iter().filter(|p| p.team == team).collect();
            if !members.is_empty()
                && members.iter().all(|p| {
                    p.outer_surfaces
                        .get(&LayerId::Ceres)
                        .is_some_and(|ps| ps.goal_done.iter().all(Option::is_some))
                })
            {
                for m in members {
                    winners.push(m.id);
                    events.push(Event::OuterCampaignWon {
                        layer: LayerId::Ceres,
                        player: m.id,
                    });
                }
            }
        }
        if !winners.is_empty() {
            winners.sort();
            state.outer_winners.insert(LayerId::Ceres, winners);
        }
    }

    // Standalone Europa scenario victory (`VictoryMode::EuropaScenario`).
    if state.victory_mode == VictoryMode::EuropaScenario
        && !state.outer_winners.contains_key(&LayerId::Europa)
    {
        let mut teams: Vec<_> = state.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        let mut winners = Vec::new();
        for team in teams {
            let members: Vec<_> = state.players.iter().filter(|p| p.team == team).collect();
            if !members.is_empty()
                && members.iter().all(|p| {
                    p.outer_surfaces
                        .get(&LayerId::Europa)
                        .is_some_and(|ps| ps.goal_done.iter().all(Option::is_some))
                })
            {
                for m in members {
                    winners.push(m.id);
                    events.push(Event::OuterCampaignWon {
                        layer: LayerId::Europa,
                        player: m.id,
                    });
                }
            }
        }
        if !winners.is_empty() {
            winners.sort();
            state.outer_winners.insert(LayerId::Europa, winners);
        }
    }

    // Standalone ASI Crisis victory (`VictoryMode::AsiCrisis`).
    if state.victory_mode == VictoryMode::AsiCrisis
        && state.asi.phase == crate::asi::AsiPhase::Uprising
        && state.asi_winners.is_empty()
        && state
            .asi
            .uprising_turn
            .is_some_and(|u| turn >= u.saturating_add(crate::data::asi::ASI_CRISIS_SURVIVE_TURNS))
        && state
            .asi
            .faction
            .as_ref()
            .is_some_and(|f| f.captured_bases.is_empty())
    {
        let mut teams: Vec<_> = state.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        for team in teams {
            let members: Vec<_> = state.players.iter().filter(|p| p.team == team).collect();
            let eligible = !members.is_empty()
                && members.iter().all(|m| !m.asi.eliminated)
                && members.iter().all(|m| {
                    let bases = crate::asi::player_base_layers(state, m.id);
                    if bases.is_empty() {
                        return false;
                    }
                    let all_airgapped = bases
                        .iter()
                        .all(|&l| crate::asi::is_layer_airgapped(state, m.id, l));
                    if !all_airgapped {
                        return false;
                    }
                    let mut defs: usize = state
                        .satellites
                        .values()
                        .filter(|s| {
                            s.owner == m.id
                                && s.kind == SatelliteKind::InterceptorSat
                                && s.arrival_turn <= turn
                        })
                        .count();
                    for &l in &bases {
                        if let Some(structs) = crate::asi::surface_structures(state, l) {
                            defs = defs.saturating_add(
                                structs
                                    .values()
                                    .filter(|s| {
                                        s.owner == m.id
                                            && s.kind == StructureKind::PointDefense
                                            && s.operational()
                                    })
                                    .count(),
                            );
                        }
                    }
                    defs >= crate::data::asi::ASI_CRISIS_MIN_DEFENSES
                });
            if eligible {
                state.asi_winners.extend(members.iter().map(|m| m.id));
            }
        }
        state.asi_winners.sort();
        events.extend(
            state
                .asi_winners
                .iter()
                .map(|&player| Event::AsiCrisisWon { player }),
        );
    }
}
