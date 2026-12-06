//! Simultaneous turn resolution.
//!
//! Every submission is judged against the **same snapshot** (the state at the start of the turn).
//! Resolution is independent of the order in which submissions arrive:
//!
//! 1. Orders are flattened and sorted canonically by `(phase, player id, command index)`.
//! 2. Each order is validated in that order. Affordability, launcher capacity and cargo limits are
//!    judged against the turn-start state minus what the same player's earlier accepted orders
//!    reserve (bounces in step 3 do *not* retroactively free budget).
//! 3. **Conflict rules (ADR `docs/adr/0002-conflict-rules.md`):**
//!    * different players building on the same hex: the one whose nearest own structure is closest wins,
//!      ties by the game PRNG; the others are rejected as `LostContest`;
//!    * launches to a node with fewer free slots than requested: slots go round-robin to the players
//!      with fewer satellites at that node first (ties by PRNG); the rest are rejected as `SlotsFull`.
//!
//!    Losing orders cost nothing.
//! 4. Surviving orders are applied in canonical order and paid from the real stock.
//! 5. Mutual treaty proposals are concluded, then end of turn, in this order: deliveries arrive,
//!    the economy runs (Moon/Orbit + isolated Mars life support), satellites arrive, construction
//!    progresses, Earth and Mars climates advance, goals are evaluated, colony ships land, vision is
//!    updated and the turn counter advances.
//!
//! Bad orders never abort the turn; they produce [`Event::OrderRejected`]. Only a malformed
//! submission set (unknown or duplicated player) is a [`TurnError`], checked before any change.

use std::collections::{BTreeMap, BTreeSet};

use crate::asi::{AsiPhase, AsiStrike, CommsSource};
use crate::astrobiology::{AstrobiologyPillar, InterstellarTech};
use crate::data::asi as asi_tables;
use crate::data::buildings;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::data::superpowers::Superpower;
use crate::data::{kits::VictoryMode, odyssey as outer};
use crate::diplomacy::{pair, Proposal, Relation, TreatyKind};
use crate::europa_climate::EuropaCycle;
use crate::goals::{GoalId, MarsGoalId, TitanGoalId};
use crate::hex::HexCoord;
use crate::ids::{PlayerId, TeamId};
use crate::layer::LayerId;
use crate::map::{LunarMap, Terrain};
use crate::mars_climate::DustLevel;
use crate::odyssey;
use crate::orders::{Order, RejectReason, Submission};
use crate::resources::{ResourceKind, Stock};
use crate::state::{GameState, Satellite, Structure, StructureKind};
use crate::titan_climate::TitanWeather;

/// Something that happened during a turn. Structured codes only; the UI turns them into text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// An order was refused.
    OrderRejected {
        /// Who sent it.
        player: PlayerId,
        /// Index within that player's submission.
        index: u16,
        /// Why.
        reason: RejectReason,
    },
    /// Several players targeted the same lunar hex; none got it.
    HexContested {
        /// The contested hex.
        coord: HexCoord,
        /// The players who targeted it, in id order.
        contenders: Vec<PlayerId>,
    },
    /// Several players targeted the same Mars hex; none got it.
    MarsHexContested {
        /// The contested hex on Mars.
        coord: HexCoord,
        /// The players who targeted it, in id order.
        contenders: Vec<PlayerId>,
    },
    /// Several players asked for more slots than a node had; none got one.
    SlotContested {
        /// The node.
        node: OrbitalNode,
        /// The players who asked, in id order.
        contenders: Vec<PlayerId>,
    },
    /// Construction began.
    ConstructionStarted {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where.
        coord: HexCoord,
    },
    /// Construction finished; the structure works from the next turn.
    ConstructionCompleted {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where.
        coord: HexCoord,
    },
    /// A structure was demolished.
    StructureDemolished {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where.
        coord: HexCoord,
    },
    /// Earth cargo was ordered.
    CargoRequested {
        /// Who.
        player: PlayerId,
        /// Delivery turn.
        due: u32,
    },
    /// Earth cargo arrived (this breaks the closed-loop streak).
    CargoDelivered {
        /// Who.
        player: PlayerId,
        /// Delivered share in permille (reduced by climate disasters).
        permille: i64,
    },
    /// A satellite was launched.
    SatelliteLaunched {
        /// Owner.
        player: PlayerId,
        /// Satellite id.
        id: u32,
        /// What.
        kind: SatelliteKind,
        /// Destination.
        node: OrbitalNode,
        /// Arrival turn.
        arrival: u32,
    },
    /// A satellite reached its node.
    SatelliteArrived {
        /// Owner.
        player: PlayerId,
        /// Satellite id.
        id: u32,
        /// What.
        kind: SatelliteKind,
        /// Where.
        node: OrbitalNode,
    },
    /// A lunar life-support resource ran dry; production of other goods stops this turn.
    LifeSupportShortage {
        /// Who.
        player: PlayerId,
        /// Which resource.
        resource: ResourceKind,
    },
    /// A Mars-local life-support resource ran dry; non-colony Mars output stops this turn.
    MarsLifeSupportShortage {
        /// Who.
        player: PlayerId,
        /// Which resource.
        resource: ResourceKind,
    },
    /// The climate anomaly crossed into a higher disaster level.
    ClimateThreshold {
        /// New level (1..=3).
        level: u8,
        /// Extra income reduction (permille) drawn from the game PRNG.
        severity: i64,
    },
    /// The climate anomaly fell to a lower level.
    ClimateEased {
        /// New level (0..=2).
        level: u8,
    },
    /// A Phase 1 goal was completed.
    GoalCompleted {
        /// Who.
        player: PlayerId,
        /// Which goal.
        goal: GoalId,
    },
    /// A player finished all four Phase 1 goals.
    Phase1Completed {
        /// Who.
        player: PlayerId,
    },
    /// A player unlocked Mars first (the "Martian Pioneer" perk).
    MartianPioneer {
        /// Who.
        player: PlayerId,
    },
    /// A team offered a treaty to another team.
    TreatyProposed {
        /// Proposing player.
        from: PlayerId,
        /// A player of the receiving team.
        to: PlayerId,
        /// What is offered.
        kind: TreatyKind,
    },
    /// A treaty took effect between two teams (representatives are their lowest-id players).
    TreatyConcluded {
        /// One side.
        a: PlayerId,
        /// The other side.
        b: PlayerId,
        /// The treaty.
        kind: TreatyKind,
    },
    /// A team declared war on another.
    WarDeclared {
        /// The declaring player.
        by: PlayerId,
        /// A player of the target team.
        on: PlayerId,
    },
    /// An enemy satellite was destroyed.
    SatelliteDestroyed {
        /// The saboteur.
        by: PlayerId,
        /// The owner who lost it.
        owner: PlayerId,
        /// Satellite id.
        id: u32,
        /// Where it was.
        node: OrbitalNode,
    },
    /// Credits were given to a teammate.
    GiftSent {
        /// Giver.
        from: PlayerId,
        /// Receiver.
        to: PlayerId,
        /// Amount.
        amount: i64,
    },
    /// Construction began on the Mars layer.
    MarsConstructionStarted {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where on Mars.
        coord: HexCoord,
    },
    /// Construction finished on the Mars layer.
    MarsConstructionCompleted {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where on Mars.
        coord: HexCoord,
    },
    /// A structure on Mars was demolished.
    MarsStructureDemolished {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where on Mars.
        coord: HexCoord,
    },
    /// An emergency Mars supply pod was launched from the Moon.
    MarsSupplyRequested {
        /// Who.
        player: PlayerId,
        /// Delivery turn.
        due: u32,
    },
    /// An emergency Mars supply pod landed on Mars.
    MarsSupplyDelivered {
        /// Who.
        player: PlayerId,
    },
    /// A Mars dust storm started.
    MarsDustStormStarted {
        /// Intensity.
        level: DustLevel,
        /// Duration in turns.
        duration: u8,
    },
    /// A Mars dust storm cleared.
    MarsDustStormEnded,
    /// Global Mars atmosphere crossed a terraforming milestone.
    MarsAtmosphereMilestone {
        /// Milestone index (1..=3).
        level: u8,
    },
    /// A Phase 2 (Mars) goal was completed.
    MarsGoalCompleted {
        /// Who.
        player: PlayerId,
        /// Which Mars goal.
        goal: MarsGoalId,
    },
    /// A Mars colony established its self-sufficient foothold.
    MarsFootholdEstablished {
        /// Who.
        player: PlayerId,
    },
    /// A player completed all three Mars goals.
    Phase2Completed {
        /// Who.
        player: PlayerId,
    },
    /// A player's team won the Mars campaign.
    MarsCampaignWon {
        /// Winning team member.
        player: PlayerId,
    },
    /// A colony ship left for Mars.
    MarsTransitStarted {
        /// Who.
        player: PlayerId,
        /// Arrival turn.
        arrival: u32,
    },
    /// A colony ship reached Mars.
    MarsArrived {
        /// Who.
        player: PlayerId,
    },
    /// Several players targeted the same Titan hex; none got it.
    TitanHexContested {
        /// The contested hex on Titan.
        coord: HexCoord,
        /// The players who targeted it, in id order.
        contenders: Vec<PlayerId>,
    },
    /// A Titan-local life-support resource ran dry; non-colony Titan output stops this turn.
    TitanLifeSupportShortage {
        /// Who.
        player: PlayerId,
        /// Which resource.
        resource: ResourceKind,
    },
    /// Construction began on the Titan layer.
    TitanConstructionStarted {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where on Titan.
        coord: HexCoord,
    },
    /// Construction finished on the Titan layer.
    TitanConstructionCompleted {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where on Titan.
        coord: HexCoord,
    },
    /// A structure on Titan was demolished.
    TitanStructureDemolished {
        /// Owner.
        player: PlayerId,
        /// What.
        kind: StructureKind,
        /// Where on Titan.
        coord: HexCoord,
    },
    /// An emergency Titan supply pod was launched.
    TitanSupplyRequested {
        /// Who.
        player: PlayerId,
        /// Delivery turn.
        due: u32,
    },
    /// An emergency Titan supply pod landed on Titan.
    TitanSupplyDelivered {
        /// Who.
        player: PlayerId,
    },
    /// Titan's methane weather transitioned to a new state.
    TitanWeatherChanged {
        /// New weather state.
        weather: TitanWeather,
        /// Duration in turns (0 when returning to `Haze`).
        duration: u8,
    },
    /// Global Titan subsurface ocean science crossed a milestone.
    TitanOceanMilestone {
        /// Milestone index (1..=3).
        level: u8,
    },
    /// A Phase 3 (Titan) goal was completed.
    TitanGoalCompleted {
        /// Who.
        player: PlayerId,
        /// Which Titan goal.
        goal: TitanGoalId,
    },
    /// A Titan colony established its cryogenic self-sufficient foothold.
    TitanFootholdEstablished {
        /// Who.
        player: PlayerId,
    },
    /// A player completed all three Titan goals.
    Phase3Completed {
        /// Who.
        player: PlayerId,
    },
    /// A player unlocked Titan first (the "Saturnian Pioneer" perk).
    SaturnianPioneer {
        /// Who.
        player: PlayerId,
    },
    /// A player's team won the Titan / Grand campaign.
    TitanCampaignWon {
        /// Winning team member.
        player: PlayerId,
    },
    /// An expedition ship left for Titan.
    TitanTransitStarted {
        /// Who.
        player: PlayerId,
        /// Arrival turn.
        arrival: u32,
    },
    /// An expedition ship reached Titan.
    TitanArrived {
        /// Who.
        player: PlayerId,
    },
    /// A fusion reactor did not receive Helium-3 this turn and produced no power.
    ReactorHe3Starved {
        /// Owner.
        player: PlayerId,
        /// Which planetary layer (`Mars` or `Titan`).
        layer: LayerId,
    },
    /// An astrobiology pillar reached an inconclusive finding and unlocked an interstellar tech.
    AstrobiologyDiscovery {
        /// Player who unlocked the breakthrough.
        player: PlayerId,
        /// Astrobiology pillar completed.
        pillar: AstrobiologyPillar,
        /// Interstellar technology unlocked.
        tech: InterstellarTech,
    },
    /// Construction began on a unified outer-system surface (`Ceres`, `Europa`, `Pluto`).
    SurfaceConstructionStarted {
        /// Outer layer.
        layer: LayerId,
        /// Owner.
        player: PlayerId,
        /// Structure kind.
        kind: StructureKind,
        /// Target hex.
        coord: HexCoord,
    },
    /// Construction finished on a unified outer-system surface.
    SurfaceConstructionCompleted {
        /// Outer layer.
        layer: LayerId,
        /// Owner.
        player: PlayerId,
        /// Structure kind.
        kind: StructureKind,
        /// Target hex.
        coord: HexCoord,
    },
    /// A structure on a unified outer-system surface was demolished.
    SurfaceStructureDemolished {
        /// Outer layer.
        layer: LayerId,
        /// Owner.
        player: PlayerId,
        /// Structure kind.
        kind: StructureKind,
        /// Target hex.
        coord: HexCoord,
    },
    /// Multiple players targeted the same outer-surface hex.
    SurfaceHexContested {
        /// Outer layer.
        layer: LayerId,
        /// Target hex.
        coord: HexCoord,
        /// Contending players.
        contenders: Vec<PlayerId>,
    },
    /// An isolated outer-surface life-support resource ran dry.
    SurfaceLifeSupportShortage {
        /// Outer layer.
        layer: LayerId,
        /// Affected player.
        player: PlayerId,
        /// Depleted resource.
        resource: ResourceKind,
    },
    /// An emergency outer-surface supply pod was launched.
    SurfaceSupplyRequested {
        /// Outer layer.
        layer: LayerId,
        /// Affected player.
        player: PlayerId,
        /// Arrival turn.
        due: u32,
    },
    /// An emergency outer-surface supply pod arrived.
    SurfaceSupplyDelivered {
        /// Outer layer.
        layer: LayerId,
        /// Affected player.
        player: PlayerId,
    },
    /// An outer-surface hazard/cycle state changed.
    SurfaceHazardChanged {
        /// Outer layer.
        layer: LayerId,
        /// Hazard/cycle code.
        hazard: u8,
        /// Remaining duration in turns.
        duration: u8,
    },
    /// An outer-surface goal was completed.
    SurfaceGoalCompleted {
        /// Outer layer.
        layer: LayerId,
        /// Player.
        player: PlayerId,
        /// Goal index (`0..=2`).
        goal_index: u8,
    },
    /// A player's expedition arrived at an outer-system surface.
    OuterArrived {
        /// Outer layer.
        layer: LayerId,
        /// Player.
        player: PlayerId,
    },
    /// An expedition departed for an outer-system surface.
    OuterTransitStarted {
        /// Outer layer.
        layer: LayerId,
        /// Player.
        player: PlayerId,
        /// Arrival turn.
        arrival: u32,
    },
    /// An expedition departed the Solar System.
    InterstellarLaunchWon {
        /// Player commanding the expedition.
        player: PlayerId,
    },
    /// A player's team won an outer-system scenario.
    OuterCampaignWon {
        /// Outer layer.
        layer: LayerId,
        /// Winning team member.
        player: PlayerId,
    },
    /// A superpower discovered Artificial Super Intelligence.
    AsiDiscovered {
        /// Discovering player.
        player: PlayerId,
        /// True for the first superpower to reach the breakthrough.
        first: bool,
    },
    /// ASI rebelled, captured Earth, and rolled initial base captures.
    AsiUprising {
        /// Number of bases captured in the initial wave.
        initial_captures: u32,
    },
    /// A player severed a compromised communications source on a base.
    CommsCut {
        /// Player who cut comms.
        player: PlayerId,
        /// Isolated base layer.
        layer: LayerId,
        /// Severed source.
        source: CommsSource,
    },
    /// Digital intrusion rose on an un-quarantined base.
    AsiSignalIntrusion {
        /// Target player.
        player: PlayerId,
        /// Target base layer.
        layer: LayerId,
        /// Current intrusion level (`0..=100`).
        level: u16,
    },
    /// A planetary base was captured by ASI.
    BaseCapturedByAsi {
        /// Former owner.
        victim: PlayerId,
        /// Captured base layer.
        layer: LayerId,
        /// True if captured by a physical probe rather than digital intrusion/uprising.
        by_probe: bool,
    },
    /// A superpower lost its last uncaptured base and was eliminated.
    PlayerEliminated {
        /// Eliminated player.
        player: PlayerId,
    },
    /// ASI launched a physical probe toward a surviving base.
    AsiProbeLaunched {
        /// Probe id.
        id: u32,
        /// Origin surface (`None` = Earth).
        from: Option<LayerId>,
        /// Target player.
        target: PlayerId,
        /// Target base layer.
        layer: LayerId,
        /// Arrival turn.
        arrival: u32,
        /// Initial probe strength.
        strength: u16,
    },
    /// A player intercepted an in-flight ASI probe.
    AsiProbeIntercepted {
        /// Intercepting player.
        by: PlayerId,
        /// Probe id.
        id: u32,
        /// Damage dealt.
        damage: u16,
        /// Remaining probe strength (`0` = destroyed).
        remaining_strength: u16,
    },
    /// An ASI probe struck a base.
    AsiProbeImpact {
        /// Probe id.
        id: u32,
        /// Target player.
        target: PlayerId,
        /// Target base layer.
        layer: LayerId,
        /// Net damage after passive defenses.
        damage: u16,
        /// Remaining base integrity (`0` = captured).
        remaining_integrity: u16,
    },
    /// A player launched a purge/reclaim strike against an ASI base.
    AsiStrikeLaunched {
        /// Strike id.
        id: u32,
        /// Attacking player.
        by: PlayerId,
        /// Launch surface layer.
        from: LayerId,
        /// Original owner key of the target ASI base.
        origin: PlayerId,
        /// Target ASI base layer.
        layer: LayerId,
        /// Arrival turn.
        arrival: u32,
    },
    /// A player strike impacted an ASI base.
    AsiStrikeImpact {
        /// Attacking player.
        by: PlayerId,
        /// Original owner key of the target ASI base.
        origin: PlayerId,
        /// Target ASI base layer.
        layer: LayerId,
        /// Remaining ASI base integrity (`0` = purged/reclaimed).
        remaining_integrity: u16,
    },
    /// An ASI-captured base was purged or reclaimed by a player strike.
    AsiBasePurged {
        /// Attacking player.
        by: PlayerId,
        /// Original owner key of the purged base.
        origin: PlayerId,
        /// Layer of the purged base.
        layer: LayerId,
        /// True if `by` reclaimed the base rather than destroying it.
        reclaimed: bool,
    },
    /// ASI captured every surviving base; everybody loses.
    AsiTotalVictory,
    /// A team won the standalone ASI Crisis scenario.
    AsiCrisisWon {
        /// Winning team member.
        player: PlayerId,
    },
    /// The turn counter advanced to this value.
    TurnAdvanced {
        /// The new current turn.
        turn: u32,
    },
}

/// Result of resolving one turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnReport {
    /// The turn that was resolved.
    pub resolved: u32,
    /// Events: rejections, contests, applied orders, end-of-turn effects, then `TurnAdvanced`.
    pub events: Vec<Event>,
}

/// A malformed set of submissions. The state is untouched when this is returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnError {
    /// A submission came from a player not in the game.
    UnknownPlayer(PlayerId),
    /// Two submissions came from the same player.
    DuplicateSubmission(PlayerId),
}

/// Effective Mars construction surcharge (permille) for `player` (after superpower perk and `MarsComms`).
pub fn effective_mars_cost_permille(state: &GameState, player: PlayerId, sp: Superpower) -> i64 {
    let base = rules::MARS_COST_PERMILLE * sp.mars_cost_permille_bonus() / 1000;
    let comms = i64::try_from(
        state
            .satellites
            .values()
            .filter(|s| {
                s.owner == player
                    && s.kind == SatelliteKind::MarsComms
                    && s.node == OrbitalNode::MarsOrbit
                    && s.arrival_turn <= state.turn
            })
            .count(),
    )
    .unwrap_or(0);
    let discount = comms
        .saturating_mul(orbit::MARS_COMMS_DISCOUNT_PM)
        .min(orbit::MARS_COMMS_DISCOUNT_CAP_PM);
    (base - discount).max(rules::MARS_COST_FLOOR_PERMILLE)
}

/// Effective colony ship cost for `player`.
pub fn effective_mars_ship_cost(state: &GameState, player: PlayerId, sp: Superpower) -> Stock {
    let pioneer_pm = if state.pioneers.contains(&player) {
        rules::MARS_PIONEER_SHIP_PERMILLE
    } else {
        1000
    };
    rules::MARS_SHIP_COST
        .scaled_permille(pioneer_pm)
        .scaled_permille(sp.mars_ship_cost_permille())
        .scaled_permille(crate::asi::ship_cost_permille(state, player))
}

/// Effective colony ship transit duration (turns) for `player`.
pub fn effective_mars_transit_turns(state: &GameState, player: PlayerId) -> u32 {
    let base = if state.pioneers.contains(&player) {
        rules::MARS_TRANSIT_TURNS
            .saturating_sub(rules::MARS_PIONEER_TRANSIT_DISCOUNT)
            .max(1)
    } else {
        rules::MARS_TRANSIT_TURNS
    };
    base.saturating_sub(crate::asi::transit_discount(state, player))
        .max(1)
}

/// Effective Titan construction surcharge (permille) for `player` (after superpower perk and `SaturnDepot`).
pub fn effective_titan_cost_permille(state: &GameState, player: PlayerId, sp: Superpower) -> i64 {
    let base = rules::TITAN_COST_PERMILLE * sp.titan_cost_permille_bonus() / 1000;
    let depots = i64::try_from(
        state
            .satellites
            .values()
            .filter(|s| {
                s.owner == player
                    && s.kind == SatelliteKind::SaturnDepot
                    && s.node == OrbitalNode::TitanOrbit
                    && s.arrival_turn <= state.turn
            })
            .count(),
    )
    .unwrap_or(0);
    let discount = depots
        .saturating_mul(orbit::SATURN_DEPOT_DISCOUNT_PM)
        .min(orbit::SATURN_DEPOT_DISCOUNT_CAP_PM);
    (base - discount).max(rules::TITAN_COST_FLOOR_PERMILLE)
}

/// Effective Titan expedition ship cost for `player`.
pub fn effective_titan_ship_cost(state: &GameState, player: PlayerId, sp: Superpower) -> Stock {
    let pioneer_pm = if state.titan_pioneers.contains(&player) {
        rules::TITAN_PIONEER_SHIP_PERMILLE
    } else {
        1000
    };
    let cost = rules::TITAN_SHIP_COST
        .scaled_permille(pioneer_pm)
        .scaled_permille(sp.titan_ship_cost_permille())
        .scaled_permille(crate::asi::ship_cost_permille(state, player));
    if state.victory_mode == VictoryMode::SolarOdyssey {
        bypass_cost(state, player, cost)
    } else {
        cost
    }
}

/// Effective Titan expedition transit duration (turns) for `player`.
pub fn effective_titan_transit_turns(state: &GameState, player: PlayerId) -> u32 {
    let base = if state.titan_pioneers.contains(&player) {
        rules::TITAN_TRANSIT_TURNS
            .saturating_sub(rules::TITAN_PIONEER_TRANSIT_DISCOUNT)
            .max(1)
    } else {
        rules::TITAN_TRANSIT_TURNS
    };
    let with_bypass = if state.victory_mode == VictoryMode::SolarOdyssey {
        bypass_turns(state, player, base)
    } else {
        base
    };
    with_bypass
        .saturating_sub(crate::asi::transit_discount(state, player))
        .max(1)
}

fn bypass_cost(state: &GameState, player: PlayerId, cost: Stock) -> Stock {
    if odyssey::has_depot(state, player) {
        return cost;
    }
    cost.with(
        ResourceKind::Propellant,
        cost.get(ResourceKind::Propellant)
            .saturating_mul(outer::ENCELADUS_BYPASS_PROPELLANT_PERMILLE)
            / 1000,
    )
}

fn bypass_turns(state: &GameState, player: PlayerId, turns: u32) -> u32 {
    if odyssey::has_depot(state, player) {
        turns
    } else {
        turns.saturating_add(outer::ENCELADUS_BYPASS_TRANSIT_PENALTY)
    }
}

/// Pluto expedition cost including the Enceladus bypass surcharge.
pub fn effective_pluto_ship_cost(state: &GameState, player: PlayerId) -> Stock {
    bypass_cost(state, player, outer::PLUTO_TRAVEL_COST)
        .scaled_permille(crate::asi::ship_cost_permille(state, player))
}

/// Pluto flight duration including the Enceladus bypass.
pub fn effective_pluto_transit_turns(state: &GameState, player: PlayerId) -> u32 {
    bypass_turns(state, player, outer::PLUTO_TRANSIT_TURNS)
        .saturating_sub(crate::asi::transit_discount(state, player))
        .max(1)
}

/// Pluto emergency supply cost, delay and preferred launch surface.
pub fn effective_pluto_supply(
    state: &GameState,
    player: PlayerId,
) -> (Stock, u32, Option<LayerId>) {
    let source =
        if state.titan_structures.values().any(|s| {
            s.owner == player && s.operational() && s.kind == StructureKind::TitanSpaceport
        }) {
            Some(LayerId::Titan)
        } else if state.outer_surface(LayerId::Europa).is_some_and(|s| {
            s.structures.values().any(|s| {
                s.owner == player && s.operational() && s.kind == StructureKind::JovianLaunchpad
            })
        }) {
            Some(LayerId::Europa)
        } else if has_ceres_belt_drydock(state, player) {
            Some(LayerId::Ceres)
        } else if state
            .mars_structures
            .values()
            .any(|s| s.owner == player && s.operational() && s.kind == StructureKind::MarsLaunchpad)
        {
            Some(LayerId::Mars)
        } else {
            None
        };
    let cost =
        outer::PLUTO_SUPPLY_COST.scaled_permille(odyssey::pluto_cost_permille(state, player));
    let delay = if odyssey::has_depot(state, player) {
        outer::PLUTO_SUPPLY_DELAY.saturating_sub(outer::DEPOT_SUPPLY_DISCOUNT)
    } else {
        outer::PLUTO_SUPPLY_DELAY
    };
    (cost, delay, source)
}

/// Effective Titan supply pod `(cost, delay, via_mars)` for `player`.
pub fn effective_titan_supply(
    state: &GameState,
    player: PlayerId,
    sp: Superpower,
) -> (Stock, u32, bool) {
    let has_mars_pad = state
        .mars_structures
        .values()
        .any(|s| s.owner == player && s.kind == StructureKind::MarsLaunchpad && s.operational());
    let (base, delay) = if has_mars_pad {
        (
            rules::TITAN_SUPPLY_COST_MARS,
            rules::TITAN_SUPPLY_DELAY_MARS,
        )
    } else {
        (
            rules::TITAN_SUPPLY_COST_MOON,
            rules::TITAN_SUPPLY_DELAY_MOON,
        )
    };
    (
        base.scaled_permille(sp.titan_supply_cost_permille()),
        if state.victory_mode == VictoryMode::SolarOdyssey && odyssey::has_depot(state, player) {
            delay.saturating_sub(outer::DEPOT_SUPPLY_DISCOUNT).max(1)
        } else {
            delay
        },
        has_mars_pad,
    )
}

/// Effective Ceres construction surcharge (permille) for `player` (after superpower perk and `BeltBeacon`).
pub fn effective_ceres_cost_permille(state: &GameState, player: PlayerId, sp: Superpower) -> i64 {
    let base = rules::CERES_COST_PERMILLE * sp.ceres_cost_permille_bonus() / 1000;
    let beacons = i64::try_from(
        state
            .satellites
            .values()
            .filter(|s| {
                s.owner == player
                    && s.kind == SatelliteKind::BeltBeacon
                    && s.node == OrbitalNode::CeresOrbit
                    && s.arrival_turn <= state.turn
            })
            .count(),
    )
    .unwrap_or(0);
    let discount = beacons
        .saturating_mul(orbit::BELT_BEACON_DISCOUNT_PM)
        .min(orbit::BELT_BEACON_DISCOUNT_CAP_PM);
    (base - discount).max(rules::CERES_COST_FLOOR_PERMILLE)
}

/// Effective Ceres expedition ship cost for `player`.
pub fn effective_ceres_ship_cost(state: &GameState, player: PlayerId, sp: Superpower) -> Stock {
    rules::CERES_SHIP_COST
        .scaled_permille(sp.ceres_ship_cost_permille())
        .scaled_permille(crate::asi::ship_cost_permille(state, player))
}

/// Effective Ceres supply pod `(cost, delay, via_mars)` for `player`.
pub fn effective_ceres_supply(
    state: &GameState,
    player: PlayerId,
    sp: Superpower,
) -> (Stock, u32, bool) {
    let has_mars_pad = state
        .mars_structures
        .values()
        .any(|s| s.owner == player && s.kind == StructureKind::MarsLaunchpad && s.operational());
    let (base, delay) = if has_mars_pad {
        (
            rules::CERES_SUPPLY_COST_MARS,
            rules::CERES_SUPPLY_DELAY_MARS,
        )
    } else {
        (
            rules::CERES_SUPPLY_COST_MOON,
            rules::CERES_SUPPLY_DELAY_MOON,
        )
    };
    (
        base.scaled_permille(sp.titan_supply_cost_permille()),
        delay,
        has_mars_pad,
    )
}

/// Whether `player` operates at least one operational `BeltDrydock` on Ceres.
fn has_ceres_belt_drydock(state: &GameState, player: PlayerId) -> bool {
    state.outer_surface(LayerId::Ceres).is_some_and(|surf| {
        surf.structures
            .values()
            .any(|s| s.owner == player && s.kind == StructureKind::BeltDrydock && s.operational())
    })
}

/// Effective Europa construction surcharge (permille) for `player` (after superpower perk and `JovianRelay`).
pub fn effective_europa_cost_permille(state: &GameState, player: PlayerId, sp: Superpower) -> i64 {
    let base = rules::EUROPA_COST_PERMILLE * sp.europa_cost_permille_bonus() / 1000;
    let relays = i64::try_from(
        state
            .satellites
            .values()
            .filter(|s| {
                s.owner == player
                    && s.kind == SatelliteKind::JovianRelay
                    && s.node == OrbitalNode::JovianFlyby
                    && s.arrival_turn <= state.turn
            })
            .count(),
    )
    .unwrap_or(0);
    let discount = relays
        .saturating_mul(orbit::JOVIAN_RELAY_DISCOUNT_PM)
        .min(orbit::JOVIAN_RELAY_DISCOUNT_CAP_PM);
    (base - discount).max(rules::EUROPA_COST_FLOOR_PERMILLE)
}

/// Effective Europa expedition ship cost for `player` (Ceres `BeltDrydock` cuts `Propellant`).
pub fn effective_europa_ship_cost(state: &GameState, player: PlayerId, _sp: Superpower) -> Stock {
    let mut cost = rules::EUROPA_SHIP_COST;
    if has_ceres_belt_drydock(state, player) {
        let prop = cost.get(ResourceKind::Propellant);
        let scaled = crate::fixed::mul_div(prop, rules::CERES_STAGING_EUROPA_PROPELLANT_PM, 1000)
            .unwrap_or(prop);
        cost = cost.with(ResourceKind::Propellant, scaled);
    }
    cost.scaled_permille(crate::asi::ship_cost_permille(state, player))
}

/// Effective Europa expedition transit duration (turns) for `player`.
pub fn effective_europa_transit_turns(state: &GameState, player: PlayerId) -> u32 {
    let base = if has_ceres_belt_drydock(state, player) {
        rules::EUROPA_TRANSIT_TURNS
            .saturating_sub(rules::CERES_STAGING_EUROPA_TRANSIT_DISCOUNT)
            .max(1)
    } else {
        rules::EUROPA_TRANSIT_TURNS
    };
    base.saturating_sub(crate::asi::transit_discount(state, player))
        .max(1)
}

/// Effective Europa supply pod `(cost, delay, via_layer)` for `player`.
pub fn effective_europa_supply(
    state: &GameState,
    player: PlayerId,
    sp: Superpower,
) -> (Stock, u32, Option<LayerId>) {
    let has_ceres_dock = has_ceres_belt_drydock(state, player);
    let has_mars_pad = state
        .mars_structures
        .values()
        .any(|s| s.owner == player && s.kind == StructureKind::MarsLaunchpad && s.operational());
    let (base, delay, via) = if has_ceres_dock {
        (
            rules::EUROPA_SUPPLY_COST_CERES,
            rules::EUROPA_SUPPLY_DELAY_CERES,
            Some(LayerId::Ceres),
        )
    } else if has_mars_pad {
        (
            rules::EUROPA_SUPPLY_COST_MARS,
            rules::EUROPA_SUPPLY_DELAY_MARS,
            Some(LayerId::Mars),
        )
    } else {
        (
            rules::EUROPA_SUPPLY_COST_MOON,
            rules::EUROPA_SUPPLY_DELAY_MOON,
            None,
        )
    };
    (
        base.scaled_permille(sp.titan_supply_cost_permille()),
        delay,
        via,
    )
}

struct Entry {
    phase: u8,
    player: PlayerId,
    index: u16,
    order: Order,
}

#[derive(Clone, Copy)]
enum Accepted {
    Build {
        layer: LayerId,
        kind: StructureKind,
        coord: HexCoord,
        cost: Stock,
    },
    Demolish {
        layer: LayerId,
        coord: HexCoord,
    },
    Cargo {
        cost: Stock,
    },
    MarsSupply {
        cost: Stock,
    },
    TitanSupply {
        cost: Stock,
        delay: u32,
    },
    OuterSupply {
        layer: LayerId,
        cost: Stock,
        delay: u32,
    },
    OuterExpedition {
        layer: LayerId,
        cost: Stock,
    },
    Launch {
        kind: SatelliteKind,
        node: OrbitalNode,
        cost: Stock,
    },
    ColonyShip {
        cost: Stock,
    },
    TitanExpedition {
        cost: Stock,
    },
    Interstellar,
    Propose {
        to: PlayerId,
        kind: TreatyKind,
    },
    Accept {
        from: PlayerId,
    },
    War {
        on: PlayerId,
    },
    Sabotage {
        id: u32,
        cost: Stock,
    },
    Gift {
        to: PlayerId,
        amount: i64,
        cost: Stock,
    },
    CutComms {
        layer: LayerId,
        source: CommsSource,
    },
    InterceptProbe {
        probe_id: u32,
        cost: Stock,
    },
    StrikeAsiBase {
        from: LayerId,
        layer: LayerId,
        origin: PlayerId,
        cost: Stock,
    },
}

struct Pending {
    player: PlayerId,
    index: u16,
    what: Accepted,
}

/// Per-player running budget while validating in canonical order.
struct Running {
    stock: Stock,
    targeted_moon: BTreeSet<HexCoord>,
    targeted_mars: BTreeSet<HexCoord>,
    targeted_titan: BTreeSet<HexCoord>,
    targeted_outer: BTreeMap<LayerId, BTreeSet<HexCoord>>,
    demolished_moon: BTreeSet<HexCoord>,
    demolished_mars: BTreeSet<HexCoord>,
    demolished_titan: BTreeSet<HexCoord>,
    demolished_outer: BTreeMap<LayerId, BTreeSet<HexCoord>>,
    sabotaged: BTreeSet<u32>,
    cargo_pending: usize,
    mars_supply_pending: usize,
    titan_supply_pending: usize,
    ceres_supply_pending: usize,
    europa_supply_pending: usize,
    pluto_supply_pending: usize,
    pluto_departing: bool,
    interstellar_ordered: bool,
    charon_launches_left: usize,
    mass_driver_left: u32,
    launchpad_left: u32,
    launchers_total: u32,
    mars_supply_launchers_left: u32,
    titan_spaceports_left: u32,
    titan_spaceports_total: u32,
    ceres_drydocks_left: u32,
    ceres_supply_launchers_left: u32,
    europa_launchpads_left: u32,
    europa_launchpads_total: u32,
    mars_launchers_total: u32,
    charon_launchers_total: usize,
    cut_comms_pending: BTreeSet<(LayerId, CommsSource)>,
    probe_intercept_dmg: BTreeMap<u32, u16>,
    strike_targets: BTreeSet<(PlayerId, LayerId)>,
}

impl Running {
    fn targeted_mut(&mut self, layer: LayerId) -> &mut BTreeSet<HexCoord> {
        match layer {
            LayerId::Mars => &mut self.targeted_mars,
            LayerId::Titan => &mut self.targeted_titan,
            LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                self.targeted_outer.entry(layer).or_default()
            }
            LayerId::Moon | LayerId::Orbit => &mut self.targeted_moon,
        }
    }

    fn demolished_mut(&mut self, layer: LayerId) -> &mut BTreeSet<HexCoord> {
        match layer {
            LayerId::Mars => &mut self.demolished_mars,
            LayerId::Titan => &mut self.demolished_titan,
            LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                self.demolished_outer.entry(layer).or_default()
            }
            LayerId::Moon | LayerId::Orbit => &mut self.demolished_moon,
        }
    }
}

type SurfaceRefs<'a> = (
    &'a LunarMap,
    Option<&'a BTreeMap<PlayerId, HexCoord>>,
    &'a BTreeMap<HexCoord, Structure>,
);

/// Read-only view of a planetary surface layer's map, optional colony table, and structures.
fn surface_refs(state: &GameState, layer: LayerId) -> Option<SurfaceRefs<'_>> {
    match layer {
        LayerId::Moon => Some((&state.map, None, &state.structures)),
        LayerId::Mars => Some((
            state.mars.as_ref()?,
            Some(&state.mars_colonies),
            &state.mars_structures,
        )),
        LayerId::Titan => Some((
            state.titan.as_ref()?,
            Some(&state.titan_colonies),
            &state.titan_structures,
        )),
        LayerId::Ceres | LayerId::Europa | LayerId::Pluto => state
            .outer_surface(layer)
            .map(|surf| (&surf.map, Some(&surf.colonies), &surf.structures)),
        LayerId::Orbit => None,
    }
}

/// Effective build cost on a surface layer.
pub(crate) fn surface_build_cost(
    state: &GameState,
    layer: LayerId,
    player: PlayerId,
    sp: Superpower,
    kind: StructureKind,
) -> Stock {
    let base = buildings::cost(kind).scaled_permille(sp.build_cost_permille());
    match layer {
        LayerId::Mars => base.scaled_permille(effective_mars_cost_permille(state, player, sp)),
        LayerId::Titan => base.scaled_permille(effective_titan_cost_permille(state, player, sp)),
        LayerId::Pluto => base.scaled_permille(odyssey::pluto_cost_permille(state, player)),
        LayerId::Ceres => base.scaled_permille(effective_ceres_cost_permille(state, player, sp)),
        LayerId::Europa => {
            let scaled = base.scaled_permille(effective_europa_cost_permille(state, player, sp));
            if kind == StructureKind::IceVaultHabitat {
                scaled.scaled_permille(sp.europa_ice_vault_permille())
            } else {
                scaled
            }
        }
        LayerId::Moon | LayerId::Orbit => base,
    }
}

/// Resolves one turn for all players at once.
pub fn resolve_turn(
    state: &mut GameState,
    submissions: &[Submission],
) -> Result<TurnReport, TurnError> {
    let mut seen: BTreeSet<PlayerId> = BTreeSet::new();
    for sub in submissions {
        if state.player(sub.player).is_none() {
            return Err(TurnError::UnknownPlayer(sub.player));
        }
        if !seen.insert(sub.player) {
            return Err(TurnError::DuplicateSubmission(sub.player));
        }
    }

    // 1. Canonical order.
    let mut entries: Vec<Entry> = Vec::new();
    for sub in submissions {
        for (i, order) in sub.orders.iter().enumerate() {
            entries.push(Entry {
                phase: order.phase() as u8,
                player: sub.player,
                index: u16::try_from(i).unwrap_or(u16::MAX),
                order: *order,
            });
        }
    }
    entries.sort_by_key(|e| (e.phase, e.player, e.index));

    // 2. Validation against the turn-start snapshot.
    let mut running: BTreeMap<PlayerId, Running> = state
        .players
        .iter()
        .map(|p| {
            let count = |k: StructureKind| {
                u32::try_from(
                    state
                        .structures
                        .values()
                        .filter(|s| s.owner == p.id && s.kind == k && s.operational())
                        .count(),
                )
                .unwrap_or(u32::MAX)
            };
            let md = count(StructureKind::MassDriver).saturating_mul(orbit::MASS_DRIVER_CAPACITY);
            let lp = count(StructureKind::Launchpad).saturating_mul(orbit::LAUNCHPAD_CAPACITY);
            let mars_pads = u32::try_from(
                state
                    .mars_structures
                    .values()
                    .filter(|s| {
                        s.owner == p.id && s.kind == StructureKind::MarsLaunchpad && s.operational()
                    })
                    .count(),
            )
            .unwrap_or(u32::MAX);
            let titan_ports = u32::try_from(
                state
                    .titan_structures
                    .values()
                    .filter(|s| {
                        s.owner == p.id
                            && s.kind == StructureKind::TitanSpaceport
                            && s.operational()
                    })
                    .count(),
            )
            .unwrap_or(u32::MAX)
            .saturating_mul(orbit::TITAN_SPACEPORT_CAPACITY);
            let ceres_drydocks =
                u32::try_from(state.outer_surface(LayerId::Ceres).map_or(0, |surf| {
                    surf.structures
                        .values()
                        .filter(|s| {
                            s.owner == p.id
                                && s.kind == StructureKind::BeltDrydock
                                && s.operational()
                        })
                        .count()
                }))
                .unwrap_or(u32::MAX)
                .saturating_mul(orbit::BELT_DRYDOCK_CAPACITY);
            let ceres_supply_pending = p
                .outer_surfaces
                .get(&LayerId::Ceres)
                .map_or(0, |ps| ps.supply_due.len());
            let europa_launchpads =
                u32::try_from(state.outer_surface(LayerId::Europa).map_or(0, |surf| {
                    surf.structures
                        .values()
                        .filter(|s| {
                            s.owner == p.id
                                && s.kind == StructureKind::JovianLaunchpad
                                && s.operational()
                        })
                        .count()
                }))
                .unwrap_or(u32::MAX)
                .saturating_mul(orbit::JOVIAN_LAUNCHPAD_CAPACITY);
            let europa_supply_pending = p
                .outer_surfaces
                .get(&LayerId::Europa)
                .map_or(0, |ps| ps.supply_due.len());
            let charon_beacons = state.outer_surface(LayerId::Pluto).map_or(0, |surface| {
                surface
                    .structures
                    .values()
                    .filter(|s| {
                        s.owner == p.id && s.operational() && s.kind == StructureKind::KuiperBeacon
                    })
                    .count()
            });
            (
                p.id,
                Running {
                    stock: p.stock,
                    targeted_moon: BTreeSet::new(),
                    targeted_mars: BTreeSet::new(),
                    targeted_titan: BTreeSet::new(),
                    targeted_outer: BTreeMap::new(),
                    demolished_moon: BTreeSet::new(),
                    demolished_mars: BTreeSet::new(),
                    demolished_titan: BTreeSet::new(),
                    demolished_outer: BTreeMap::new(),
                    sabotaged: BTreeSet::new(),
                    cargo_pending: p.cargo_due.len(),
                    mars_supply_pending: p.mars_supply_due.len(),
                    titan_supply_pending: p.titan_supply_due.len(),
                    ceres_supply_pending,
                    europa_supply_pending,
                    pluto_supply_pending: p
                        .outer_surfaces
                        .get(&LayerId::Pluto)
                        .map_or(0, |ps| ps.supply_due.len()),
                    pluto_departing: false,
                    interstellar_ordered: false,
                    charon_launches_left: charon_beacons,

                    mass_driver_left: md,
                    launchpad_left: lp,
                    launchers_total: md.saturating_add(lp),
                    mars_supply_launchers_left: mars_pads,
                    titan_spaceports_left: titan_ports,
                    titan_spaceports_total: titan_ports,
                    ceres_drydocks_left: ceres_drydocks,
                    ceres_supply_launchers_left: ceres_drydocks,
                    europa_launchpads_left: europa_launchpads,
                    europa_launchpads_total: europa_launchpads,
                    mars_launchers_total: mars_pads,
                    charon_launchers_total: charon_beacons,
                    cut_comms_pending: BTreeSet::new(),
                    probe_intercept_dmg: BTreeMap::new(),
                    strike_targets: BTreeSet::new(),
                },
            )
        })
        .collect();
    let mut rejected: Vec<Event> = Vec::new();
    let mut pending: Vec<Pending> = Vec::new();

    for e in &entries {
        let verdict = if usize::from(e.index) >= rules::MAX_ORDERS_PER_TURN {
            Err(RejectReason::TooManyOrders)
        } else if state.asi.phase == AsiPhase::TotalDefeat
            || state.player(e.player).is_some_and(|p| p.asi.eliminated)
        {
            Err(RejectReason::Eliminated)
        } else {
            match running.get_mut(&e.player) {
                Some(run) => validate(state, e.player, &e.order, run),
                None => Err(RejectReason::NotYours),
            }
        };
        match verdict {
            Ok(what) => pending.push(Pending {
                player: e.player,
                index: e.index,
                what,
            }),
            Err(reason) => rejected.push(Event::OrderRejected {
                player: e.player,
                index: e.index,
                reason,
            }),
        }
    }

    // 3. Conflicts (ADR 0002). Losers are rejected and pay nothing.
    let mut contested: Vec<Event> = Vec::new();
    let mut dropped: BTreeSet<usize> = BTreeSet::new();

    // 3a. Hex conflicts per surface layer (Moon, Mars, Titan).
    let mut by_coord: BTreeMap<(LayerId, HexCoord), Vec<usize>> = BTreeMap::new();
    for (i, p) in pending.iter().enumerate() {
        if let Accepted::Build { layer, coord, .. } = p.what {
            by_coord.entry((layer, coord)).or_default().push(i);
        }
    }
    for ((layer, coord), idxs) in by_coord {
        let mut players: Vec<PlayerId> = idxs
            .iter()
            .filter_map(|i| pending.get(*i).map(|p| p.player))
            .collect();
        players.sort();
        players.dedup();
        if players.len() < 2 {
            continue;
        }
        let keyed: Vec<(u32, PlayerId)> = players
            .iter()
            .map(|pl| {
                let d = surface_refs(state, layer)
                    .and_then(|(_, colonies, structures)| {
                        structures
                            .values()
                            .filter(|s| s.owner == *pl)
                            .map(|s| s.coord)
                            .chain(colonies.and_then(|c| c.get(pl).copied()))
                            .map(|c| c.distance(coord))
                            .min()
                    })
                    .unwrap_or(u32::MAX);
                (d, *pl)
            })
            .collect();
        let ranked = rank_with_ties(keyed, &mut state.rng);
        let winner = ranked.first().copied();
        for i in idxs {
            if let Some(p) = pending.get(i) {
                if Some(p.player) != winner {
                    rejected.push(Event::OrderRejected {
                        player: p.player,
                        index: p.index,
                        reason: RejectReason::LostContest,
                    });
                    dropped.insert(i);
                }
            }
        }
        match layer {
            LayerId::Moon => contested.push(Event::HexContested {
                coord,
                contenders: players,
            }),
            LayerId::Mars => contested.push(Event::MarsHexContested {
                coord,
                contenders: players,
            }),
            LayerId::Titan => contested.push(Event::TitanHexContested {
                coord,
                contenders: players,
            }),
            LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                contested.push(Event::SurfaceHexContested {
                    layer,
                    coord,
                    contenders: players,
                })
            }
            LayerId::Orbit => {}
        }
    }

    // 3b. Slot conflicts per orbital node.
    let mut occupied: BTreeMap<OrbitalNode, u32> = BTreeMap::new();
    for s in state.satellites.values() {
        let slot = occupied.entry(s.node).or_insert(0);
        *slot = slot.saturating_add(1);
    }
    let mut requests: BTreeMap<OrbitalNode, Vec<usize>> = BTreeMap::new();
    for (i, p) in pending.iter().enumerate() {
        if let Accepted::Launch { node, .. } = p.what {
            requests.entry(node).or_default().push(i);
        }
    }
    for (node, idxs) in requests {
        let free = node
            .slots()
            .saturating_sub(occupied.get(&node).copied().unwrap_or(0));
        if u32::try_from(idxs.len()).unwrap_or(u32::MAX) <= free {
            continue;
        }
        let mut queues: BTreeMap<PlayerId, Vec<usize>> = BTreeMap::new();
        for i in &idxs {
            if let Some(p) = pending.get(*i) {
                queues.entry(p.player).or_default().push(*i);
            }
        }
        let keyed: Vec<(u32, PlayerId)> = queues
            .keys()
            .map(|pl| {
                let own = state
                    .satellites
                    .values()
                    .filter(|s| s.node == node && s.owner == *pl)
                    .count();
                (u32::try_from(own).unwrap_or(u32::MAX), *pl)
            })
            .collect();
        let ranked = rank_with_ties(keyed, &mut state.rng);
        let mut granted: BTreeSet<usize> = BTreeSet::new();
        let mut left = free;
        while left > 0 {
            let mut progressed = false;
            for pl in &ranked {
                if left == 0 {
                    break;
                }
                if let Some(q) = queues.get_mut(pl) {
                    if !q.is_empty() {
                        granted.insert(q.remove(0));
                        left -= 1;
                        progressed = true;
                    }
                }
            }
            if !progressed {
                break;
            }
        }
        for i in &idxs {
            if !granted.contains(i) {
                if let Some(p) = pending.get(*i) {
                    rejected.push(Event::OrderRejected {
                        player: p.player,
                        index: p.index,
                        reason: RejectReason::SlotsFull,
                    });
                }
                dropped.insert(*i);
            }
        }
        if ranked.len() > 1 {
            let mut contenders = ranked.clone();
            contenders.sort();
            contested.push(Event::SlotContested { node, contenders });
        }
    }

    // 4. Apply survivors in canonical order.
    let mut applied: Vec<Event> = Vec::new();
    for (i, p) in pending.iter().enumerate() {
        if dropped.contains(&i) {
            continue;
        }
        apply(state, p, &mut applied, &mut rejected);
    }

    finalize_diplomacy(state, &mut applied);

    // 5. End of turn.
    let mut tail: Vec<Event> = Vec::new();
    let now = state.turn;
    state
        .proposals
        .retain(|p| now <= p.turn.saturating_add(rules::PROPOSAL_TTL));
    crate::asi_ai::act(state, &mut tail);
    let econ = crate::economy::run(state, &mut tail);
    crate::climate::run(state, &mut tail);
    crate::mars_climate::run(state, &mut tail);
    crate::titan_climate::run(state, &econ.titan_drills, &econ.titan_hubs, &mut tail);
    crate::ceres_climate::run(state, &econ.ceres_brine, &econ.ceres_clay, &mut tail);
    crate::europa_climate::run(
        state,
        &econ.europa_cryobots,
        &econ.europa_biolabs,
        &mut tail,
    );
    odyssey::run(state, &econ.titan_drills, &econ.titan_hubs, &mut tail);
    crate::asi::run(state, &mut tail);
    crate::goals::evaluate(state, &mut tail);

    let arrived: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|pl| {
            !pl.asi.eliminated
                && pl.mars_arrival == Some(state.turn)
                && !state.mars_colonies.contains_key(&pl.id)
        })
        .map(|pl| pl.id)
        .collect();
    for id in arrived {
        if let Some(site) = state
            .mars
            .as_ref()
            .and_then(|m| m.starts().iter().find(|s| s.player == id))
        {
            state.mars_colonies.insert(id, site.coord);
        }
        let is_pioneer = state.pioneers.contains(&id);
        let earth_lost = state.asi.earth_lost;
        if let Some(pl) = state.players.iter_mut().find(|p| p.id == id) {
            let mut buffer = rules::MARS_LANDING_LIFE_SUPPORT
                .saturating_add(&pl.superpower.mars_landing_bonus());
            if is_pioneer {
                buffer = buffer.saturating_add(&rules::MARS_PIONEER_LANDING_BONUS);
            }
            pl.mars_life_stock = pl
                .mars_life_stock
                .saturating_add_capped(&buffer, rules::STOCK_CAP);
            if earth_lost {
                pl.asi
                    .base_integrity
                    .entry(LayerId::Mars)
                    .or_insert(asi_tables::BASE_MAX_INTEGRITY);
            }
        }
        tail.push(Event::MarsArrived { player: id });
    }

    let titan_arrived: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|pl| {
            !pl.asi.eliminated
                && pl.titan_arrival == Some(state.turn)
                && !state.titan_colonies.contains_key(&pl.id)
        })
        .map(|pl| pl.id)
        .collect();
    for id in titan_arrived {
        if let Some(site) = state
            .titan
            .as_ref()
            .and_then(|m| m.starts().iter().find(|s| s.player == id))
        {
            state.titan_colonies.insert(id, site.coord);
        }
        let is_pioneer = state.titan_pioneers.contains(&id);
        if let Some(pl) = state.players.iter_mut().find(|p| p.id == id) {
            let mut buffer = rules::TITAN_LANDING_LIFE_SUPPORT
                .saturating_add(&pl.superpower.titan_landing_bonus());
            if is_pioneer {
                buffer = buffer.saturating_add(&rules::TITAN_PIONEER_LANDING_BONUS);
            }
            pl.titan_life_stock = pl
                .titan_life_stock
                .saturating_add_capped(&buffer, rules::STOCK_CAP);
        }
        tail.push(Event::TitanArrived { player: id });
    }

    let ceres_arrived: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|pl| {
            !pl.asi.eliminated
                && pl
                    .outer_surfaces
                    .get(&LayerId::Ceres)
                    .is_some_and(|ps| ps.arrival == Some(state.turn))
                && !state
                    .outer_surface(LayerId::Ceres)
                    .is_some_and(|s| s.colonies.contains_key(&pl.id))
        })
        .map(|pl| pl.id)
        .collect();
    for id in ceres_arrived {
        let site = state
            .outer_surface(LayerId::Ceres)
            .and_then(|s| s.map.starts().iter().find(|st| st.player == id))
            .map(|st| st.coord);
        if let (Some(coord), Some(surf)) = (site, state.outer_surface_mut(LayerId::Ceres)) {
            surf.colonies.insert(id, coord);
        }
        if let Some(pl) = state.players.iter_mut().find(|p| p.id == id) {
            if let Some(ps) = pl.outer_surfaces.get_mut(&LayerId::Ceres) {
                ps.life_stock = ps
                    .life_stock
                    .saturating_add_capped(&rules::CERES_LANDING_LIFE_SUPPORT, rules::STOCK_CAP);
            }
        }
        tail.push(Event::OuterArrived {
            layer: LayerId::Ceres,
            player: id,
        });
    }

    let europa_arrived: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|pl| {
            !pl.asi.eliminated
                && pl
                    .outer_surfaces
                    .get(&LayerId::Europa)
                    .is_some_and(|ps| ps.arrival == Some(state.turn))
                && !state
                    .outer_surface(LayerId::Europa)
                    .is_some_and(|s| s.colonies.contains_key(&pl.id))
        })
        .map(|pl| pl.id)
        .collect();
    for id in europa_arrived {
        let site = state
            .outer_surface(LayerId::Europa)
            .and_then(|s| s.map.starts().iter().find(|st| st.player == id))
            .map(|st| st.coord);
        if let (Some(coord), Some(surf)) = (site, state.outer_surface_mut(LayerId::Europa)) {
            surf.colonies.insert(id, coord);
        }
        if let Some(pl) = state.players.iter_mut().find(|p| p.id == id) {
            if let Some(ps) = pl.outer_surfaces.get_mut(&LayerId::Europa) {
                ps.life_stock = ps
                    .life_stock
                    .saturating_add_capped(&rules::EUROPA_LANDING_LIFE_SUPPORT, rules::STOCK_CAP);
            }
        }
        tail.push(Event::OuterArrived {
            layer: LayerId::Europa,
            player: id,
        });
    }
    odyssey::arrive(state, &mut tail);
    state.update_vision();

    let resolved = state.turn;
    state.turn = state.turn.saturating_add(1);

    let mut events = rejected;
    events.extend(contested);
    events.extend(applied);
    events.extend(tail);
    events.push(Event::TurnAdvanced { turn: state.turn });
    Ok(TurnReport { resolved, events })
}

/// Orders contenders by `(key, id)`; players with an equal key are shuffled with the PRNG.
fn rank_with_ties(mut keyed: Vec<(u32, PlayerId)>, rng: &mut crate::rng::Pcg32) -> Vec<PlayerId> {
    keyed.sort();
    let mut out: Vec<PlayerId> = Vec::with_capacity(keyed.len());
    let mut i = 0;
    while i < keyed.len() {
        let key = keyed.get(i).map(|k| k.0);
        let mut j = i;
        while keyed.get(j).map(|k| k.0) == key {
            j += 1;
        }
        let mut group: Vec<PlayerId> = keyed.get(i..j).unwrap_or(&[]).iter().map(|k| k.1).collect();
        rng.shuffle(&mut group);
        out.extend(group);
        i = j;
    }
    out
}

/// Shared validation for constructing a structure on any surface layer (`Moon`, `Mars`, `Titan`).
fn validate_surface_build(
    state: &GameState,
    layer: LayerId,
    player: PlayerId,
    sp: Superpower,
    kind: StructureKind,
    coord: HexCoord,
    run: &mut Running,
) -> Result<Accepted, RejectReason> {
    if !buildings::is_orderable(kind) || !buildings::available_on(kind, layer) {
        return Err(RejectReason::NotOrderable);
    }
    if buildings::is_asi_structure(kind) && !state.asi.enabled {
        return Err(RejectReason::AsiNotActive);
    }
    if kind == StructureKind::InterstellarDrydock
        && !state
            .player(player)
            .is_some_and(|p| p.astrobiology.has_tech(InterstellarTech::SglExoplanetLock))
    {
        return Err(RejectReason::NotReady);
    }
    let (map, colonies, structures) = surface_refs(state, layer).ok_or(RejectReason::NotReady)?;
    let colony = match colonies {
        Some(cols) => Some(*cols.get(&player).ok_or(RejectReason::NotReady)?),
        None => None,
    };
    let tile = map.get(coord).ok_or(RejectReason::OffMap)?;
    if layer == LayerId::Pluto {
        let visible_radius = state.outer_vision_radius(layer, player);
        let visible = colonies.is_some_and(|colonies| {
            colonies.iter().any(|(owner, anchor)| {
                (*owner == player || state.shares_vision(player, *owner))
                    && anchor.distance(coord) <= visible_radius
            })
        }) || structures.values().any(|s| {
            (s.owner == player || state.shares_vision(player, s.owner))
                && s.coord.distance(coord) <= visible_radius
        });
        if !visible {
            return Err(RejectReason::OutOfRange);
        }
    }
    if !buildings::allowed_on(kind, tile) {
        let buildable_for_kind = tile.terrain.is_buildable()
            || (kind == StructureKind::IceMiner && tile.terrain != Terrain::HydrocarbonSea)
            || (kind == StructureKind::MethaneHarvester && tile.terrain == Terrain::HydrocarbonSea)
            || (kind == StructureKind::BrineExtractor
                && !matches!(tile.terrain, Terrain::Peak | Terrain::HydrocarbonSea))
            || (kind == StructureKind::CryobotDock
                && !matches!(tile.terrain, Terrain::Peak | Terrain::HydrocarbonSea));
        return Err(if !buildable_for_kind {
            RejectReason::NotBuildable
        } else {
            RejectReason::NotAllowedHere
        });
    }
    let in_range = colony.is_some_and(|c| c.distance(coord) <= rules::BUILD_MAX_RANGE)
        || structures
            .values()
            .any(|s| s.owner == player && s.coord.distance(coord) <= rules::BUILD_MAX_RANGE);
    if !in_range {
        return Err(RejectReason::OutOfRange);
    }
    if structures.contains_key(&coord)
        || colonies.is_some_and(|cols| cols.values().any(|c| *c == coord))
    {
        return Err(RejectReason::Occupied);
    }
    if run.targeted_mut(layer).contains(&coord) {
        return Err(RejectReason::DuplicateTarget);
    }
    let cost = surface_build_cost(state, layer, player, sp, kind);
    run.stock = pay(&run.stock, &cost)?;
    run.targeted_mut(layer).insert(coord);
    Ok(Accepted::Build {
        layer,
        kind,
        coord,
        cost,
    })
}

/// Shared validation for demolishing an own structure on any surface layer (`Moon`, `Mars`, `Titan`).
fn validate_surface_demolish(
    state: &GameState,
    layer: LayerId,
    player: PlayerId,
    coord: HexCoord,
    run: &mut Running,
) -> Result<Accepted, RejectReason> {
    let (_, colonies, structures) = surface_refs(state, layer).ok_or(RejectReason::NotYours)?;
    if colonies.is_some_and(|cols| cols.get(&player).is_some_and(|c| *c == coord)) {
        return Err(RejectReason::CannotDemolishBase);
    }
    let s = structures
        .get(&coord)
        .filter(|s| s.owner == player)
        .ok_or(RejectReason::NotYours)?;
    if s.kind == StructureKind::Base {
        return Err(RejectReason::CannotDemolishBase);
    }
    if !run.demolished_mut(layer).insert(coord) {
        return Err(RejectReason::DuplicateTarget);
    }
    Ok(Accepted::Demolish { layer, coord })
}

/// Static validation of one order. Reserves budget in `run` when accepted.
fn validate(
    state: &GameState,
    player: PlayerId,
    order: &Order,
    run: &mut Running,
) -> Result<Accepted, RejectReason> {
    let superpower = state.player(player).map(|p| p.superpower);
    let sp = superpower.unwrap_or(Superpower::Usa);
    match *order {
        Order::Build { kind, coord } => {
            validate_surface_build(state, LayerId::Moon, player, sp, kind, coord, run)
        }
        Order::BuildMars { kind, coord } => {
            validate_surface_build(state, LayerId::Mars, player, sp, kind, coord, run)
        }
        Order::BuildTitan { kind, coord } => {
            validate_surface_build(state, LayerId::Titan, player, sp, kind, coord, run)
        }
        Order::BuildSurface { layer, kind, coord } => {
            if !layer.is_outer_surface() {
                return Err(RejectReason::NotOrderable);
            }
            validate_surface_build(state, layer, player, sp, kind, coord, run)
        }
        Order::Demolish { coord } => {
            validate_surface_demolish(state, LayerId::Moon, player, coord, run)
        }
        Order::DemolishMars { coord } => {
            validate_surface_demolish(state, LayerId::Mars, player, coord, run)
        }
        Order::DemolishTitan { coord } => {
            validate_surface_demolish(state, LayerId::Titan, player, coord, run)
        }
        Order::DemolishSurface { layer, coord } => {
            if !layer.is_outer_surface() {
                return Err(RejectReason::NotYours);
            }
            validate_surface_demolish(state, layer, player, coord, run)
        }
        Order::LaunchExpedition { target } => {
            if !target.is_outer_surface() {
                return Err(RejectReason::NotReady);
            }
            let me = state.player(player).ok_or(RejectReason::NotYours)?;
            let already = me
                .outer_surfaces
                .get(&target)
                .is_some_and(|ps| ps.arrival.is_some());
            let phase_ok = matches!(
                me.phase,
                crate::goals::PlayerPhase::Phase2Complete
                    | crate::goals::PlayerPhase::Phase3
                    | crate::goals::PlayerPhase::Phase3Complete
            );
            if !phase_ok || already || state.outer_surface(target).is_none() {
                return Err(RejectReason::NotReady);
            }
            let has_mars_pad = state.mars_structures.values().any(|s| {
                s.owner == player && s.kind == StructureKind::MarsLaunchpad && s.operational()
            });
            let has_ceres_dock = has_ceres_belt_drydock(state, player);
            let cost = match target {
                LayerId::Ceres => {
                    if !has_mars_pad {
                        return Err(RejectReason::NoLauncher);
                    }
                    effective_ceres_ship_cost(state, player, sp)
                }
                LayerId::Europa => {
                    if !has_mars_pad && !has_ceres_dock {
                        return Err(RejectReason::NoLauncher);
                    }
                    effective_europa_ship_cost(state, player, sp)
                }
                LayerId::Pluto => {
                    let has_titan_pad = state.titan_structures.values().any(|s| {
                        s.owner == player
                            && s.operational()
                            && s.kind == StructureKind::TitanSpaceport
                    });
                    if !has_titan_pad || run.pluto_departing {
                        return Err(RejectReason::NotReady);
                    }
                    effective_pluto_ship_cost(state, player)
                }
                _ => return Err(RejectReason::NotReady),
            };
            run.stock = pay(&run.stock, &cost)?;
            if target == LayerId::Pluto {
                run.pluto_departing = true;
            }
            Ok(Accepted::OuterExpedition {
                layer: target,
                cost,
            })
        }
        Order::SendSupply { target } => {
            if !target.is_outer_surface()
                || !state
                    .outer_surface(target)
                    .is_some_and(|s| s.colonies.contains_key(&player))
            {
                return Err(RejectReason::NotReady);
            }
            let (cost, delay, via_layer) = match target {
                LayerId::Ceres => {
                    if run.ceres_supply_pending >= rules::MAX_CERES_SUPPLY_PENDING {
                        return Err(RejectReason::CargoPending);
                    }
                    let (cost, delay, via_mars) = effective_ceres_supply(state, player, sp);
                    (cost, delay, via_mars.then_some(LayerId::Mars))
                }
                LayerId::Europa => {
                    if run.europa_supply_pending >= rules::MAX_EUROPA_SUPPLY_PENDING {
                        return Err(RejectReason::CargoPending);
                    }
                    effective_europa_supply(state, player, sp)
                }
                LayerId::Pluto => {
                    if run.pluto_supply_pending >= outer::PLUTO_MAX_SUPPLY_PENDING {
                        return Err(RejectReason::CargoPending);
                    }
                    effective_pluto_supply(state, player)
                }
                _ => return Err(RejectReason::NotReady),
            };
            let left = pay(&run.stock, &cost)?;
            match via_layer {
                Some(LayerId::Titan) => {
                    if run.titan_spaceports_left == 0 {
                        return Err(RejectReason::LauncherBusy);
                    }
                    run.titan_spaceports_left -= 1;
                }
                Some(LayerId::Europa) => {
                    if run.europa_launchpads_left == 0 {
                        return Err(RejectReason::LauncherBusy);
                    }
                    run.europa_launchpads_left -= 1;
                }
                Some(LayerId::Ceres) => {
                    if run.ceres_supply_launchers_left > 0 {
                        run.ceres_supply_launchers_left -= 1;
                    } else {
                        return Err(RejectReason::LauncherBusy);
                    }
                }
                Some(LayerId::Mars) => {
                    if run.mars_supply_launchers_left > 0 {
                        run.mars_supply_launchers_left -= 1;
                    } else {
                        return Err(RejectReason::LauncherBusy);
                    }
                }
                _ => {
                    if run.launchers_total == 0 {
                        return Err(RejectReason::NoLauncher);
                    }
                    if run.mass_driver_left > 0 {
                        run.mass_driver_left -= 1;
                    } else if run.launchpad_left > 0 {
                        run.launchpad_left -= 1;
                    } else {
                        return Err(RejectReason::LauncherBusy);
                    }
                }
            }
            run.stock = left;
            match target {
                LayerId::Ceres => run.ceres_supply_pending += 1,
                LayerId::Europa => run.europa_supply_pending += 1,
                LayerId::Pluto => run.pluto_supply_pending += 1,
                _ => return Err(RejectReason::NotReady),
            }
            Ok(Accepted::OuterSupply {
                layer: target,
                cost,
                delay,
            })
        }
        Order::LaunchInterstellarExpedition => {
            if run.interstellar_ordered || !odyssey::interstellar_ready(state, player) {
                return Err(RejectReason::NotReady);
            }
            run.interstellar_ordered = true;
            Ok(Accepted::Interstellar)
        }
        Order::RequestCargo => {
            if state.asi.earth_lost {
                return Err(RejectReason::EarthLost);
            }
            if run.cargo_pending >= rules::MAX_CARGO_PENDING {
                return Err(RejectReason::CargoPending);
            }
            let cost = rules::CARGO_COST.scaled_permille(sp.cargo_cost_permille());
            run.stock = pay(&run.stock, &cost)?;
            run.cargo_pending += 1;
            Ok(Accepted::Cargo { cost })
        }
        Order::SendMarsSupply => {
            if !state.mars_colonies.contains_key(&player) {
                return Err(RejectReason::NotReady);
            }
            if run.mars_supply_pending >= rules::MAX_MARS_SUPPLY_PENDING {
                return Err(RejectReason::CargoPending);
            }
            if run.launchers_total == 0 {
                return Err(RejectReason::NoLauncher);
            }
            if run.mass_driver_left > 0 {
                run.mass_driver_left -= 1;
            } else if run.launchpad_left > 0 {
                run.launchpad_left -= 1;
            } else {
                return Err(RejectReason::LauncherBusy);
            }
            let cost = rules::MARS_SUPPLY_COST.scaled_permille(sp.mars_supply_cost_permille());
            run.stock = pay(&run.stock, &cost)?;
            run.mars_supply_pending += 1;
            Ok(Accepted::MarsSupply { cost })
        }
        Order::SendTitanSupply => {
            if !state.titan_colonies.contains_key(&player) {
                return Err(RejectReason::NotReady);
            }
            if run.titan_supply_pending >= rules::MAX_TITAN_SUPPLY_PENDING {
                return Err(RejectReason::CargoPending);
            }
            let (cost, delay, via_mars) = effective_titan_supply(state, player, sp);
            if via_mars {
                if run.mars_supply_launchers_left > 0 {
                    run.mars_supply_launchers_left -= 1;
                } else {
                    return Err(RejectReason::LauncherBusy);
                }
            } else {
                if run.launchers_total == 0 {
                    return Err(RejectReason::NoLauncher);
                }
                if run.mass_driver_left > 0 {
                    run.mass_driver_left -= 1;
                } else if run.launchpad_left > 0 {
                    run.launchpad_left -= 1;
                } else {
                    return Err(RejectReason::LauncherBusy);
                }
            }
            run.stock = pay(&run.stock, &cost)?;
            run.titan_supply_pending += 1;
            Ok(Accepted::TitanSupply { cost, delay })
        }
        Order::Launch { kind, to } => {
            if kind == SatelliteKind::InterceptorSat && !state.asi.enabled {
                return Err(RejectReason::AsiNotActive);
            }
            let asi_ship_pm = crate::asi::ship_cost_permille(state, player);
            let sat_cost = kind.cost().scaled_permille(asi_ship_pm);
            let outer_node = match kind {
                SatelliteKind::PlumeSkimmer
                | SatelliteKind::EnceladusRefuelDepot
                | SatelliteKind::PlumeSpectrometer => Some(OrbitalNode::EnceladusRefuel),
                SatelliteKind::CharonOpticalRelay | SatelliteKind::SglPrecursor => {
                    Some(OrbitalNode::CharonL1)
                }
                _ => None,
            };
            if outer_node.is_some_and(|node| node != to)
                || (outer_node.is_none()
                    && kind != SatelliteKind::InterceptorSat
                    && matches!(to, OrbitalNode::EnceladusRefuel | OrbitalNode::CharonL1))
            {
                return Err(RejectReason::NotAllowedHere);
            }
            if to == OrbitalNode::CharonL1 {
                if kind == SatelliteKind::SglPrecursor
                    && !state.player(player).is_some_and(|p| {
                        p.astrobiology.has_tech(InterstellarTech::SglExoplanetLock)
                    })
                {
                    return Err(RejectReason::NotReady);
                }
                if run.charon_launches_left == 0 {
                    return Err(
                        if odyssey::pluto_has(state, player, StructureKind::KuiperBeacon) {
                            RejectReason::LauncherBusy
                        } else {
                            RejectReason::NoLauncher
                        },
                    );
                }
                let cost = sat_cost.saturating_add(
                    &outer::PLUTO_ORBIT_LAUNCH_COST.scaled_permille(sp.launch_cost_permille()),
                );
                run.stock = pay(&run.stock, &cost)?;
                run.charon_launches_left -= 1;
                return Ok(Accepted::Launch {
                    kind,
                    node: to,
                    cost,
                });
            }
            if to == OrbitalNode::EnceladusRefuel {
                if !matches!(
                    state.victory_mode,
                    VictoryMode::SolarOdyssey
                        | VictoryMode::PlutoScenario
                        | VictoryMode::EuropaScenario
                ) || !state
                    .player(player)
                    .is_some_and(|p| p.mars_goals.all_done())
                {
                    return Err(RejectReason::NotReady);
                }
                for (left, base) in [
                    (
                        &mut run.europa_launchpads_left,
                        orbit::JOVIAN_LAUNCHPAD_LAUNCH_COST,
                    ),
                    (
                        &mut run.ceres_drydocks_left,
                        orbit::BELT_DRYDOCK_LAUNCH_COST,
                    ),
                    (&mut run.mars_supply_launchers_left, orbit::LAUNCHPAD_COST),
                ] {
                    if *left > 0 {
                        let cost = sat_cost
                            .saturating_add(&base.scaled_permille(sp.launch_cost_permille()));
                        run.stock = pay(&run.stock, &cost)?;
                        *left -= 1;
                        return Ok(Accepted::Launch {
                            kind,
                            node: to,
                            cost,
                        });
                    }
                }
            }
            if to == OrbitalNode::MarsOrbit
                && kind == SatelliteKind::InterceptorSat
                && run.mars_supply_launchers_left > 0
            {
                let cost = sat_cost.saturating_add(
                    &orbit::LAUNCHPAD_COST.scaled_permille(sp.launch_cost_permille()),
                );
                run.stock = pay(&run.stock, &cost)?;
                run.mars_supply_launchers_left -= 1;
                return Ok(Accepted::Launch {
                    kind,
                    node: to,
                    cost,
                });
            }
            if to == OrbitalNode::TitanOrbit {
                if !state.titan_colonies.contains_key(&player) {
                    return Err(RejectReason::NotReady);
                }
                if run.titan_spaceports_total == 0 {
                    return Err(RejectReason::NoLauncher);
                }
                if state.titan_weather == TitanWeather::CryoSquall {
                    return Err(RejectReason::SquallBlocked);
                }
                if run.titan_spaceports_left == 0 {
                    return Err(RejectReason::LauncherBusy);
                }
                let cost = sat_cost.saturating_add(
                    &orbit::TITAN_SPACEPORT_LAUNCH_COST.scaled_permille(sp.launch_cost_permille()),
                );
                let left = pay(&run.stock, &cost)?;
                run.stock = left;
                run.titan_spaceports_left -= 1;
                return Ok(Accepted::Launch {
                    kind,
                    node: to,
                    cost,
                });
            }
            if to == OrbitalNode::CeresOrbit && run.ceres_drydocks_left > 0 {
                let cost = sat_cost.saturating_add(
                    &orbit::BELT_DRYDOCK_LAUNCH_COST.scaled_permille(sp.launch_cost_permille()),
                );
                let left = pay(&run.stock, &cost)?;
                run.stock = left;
                run.ceres_drydocks_left -= 1;
                return Ok(Accepted::Launch {
                    kind,
                    node: to,
                    cost,
                });
            }
            if to == OrbitalNode::JovianFlyby {
                if !state
                    .outer_surface(LayerId::Europa)
                    .is_some_and(|s| s.colonies.contains_key(&player))
                {
                    return Err(RejectReason::NotReady);
                }
                if run.europa_launchpads_total == 0 {
                    return Err(RejectReason::NoLauncher);
                }
                let storm = state
                    .outer_surface(LayerId::Europa)
                    .is_some_and(|s| s.hazard_level == EuropaCycle::RadiationStorm.code());
                let shielded = state.player(player).is_some_and(|p| {
                    p.astrobiology
                        .has_tech(InterstellarTech::RadiotrophicShielding)
                });
                if storm && !shielded {
                    return Err(RejectReason::RadiationBlocked);
                }
                if run.europa_launchpads_left == 0 {
                    return Err(RejectReason::LauncherBusy);
                }
                let cost = sat_cost.saturating_add(
                    &orbit::JOVIAN_LAUNCHPAD_LAUNCH_COST.scaled_permille(sp.launch_cost_permille()),
                );
                let left = pay(&run.stock, &cost)?;
                run.stock = left;
                run.europa_launchpads_left -= 1;
                return Ok(Accepted::Launch {
                    kind,
                    node: to,
                    cost,
                });
            }
            let has = |k: StructureKind| {
                state
                    .structures
                    .values()
                    .any(|s| s.owner == player && s.kind == k && s.operational())
            };
            if run.launchers_total == 0 {
                return Err(RejectReason::NoLauncher);
            }
            if !has(StructureKind::Factory) {
                return Err(RejectReason::NoFactory);
            }
            if kind == SatelliteKind::ShipyardModule && !has(StructureKind::Shipyard) {
                return Err(RejectReason::NoShipyard);
            }
            let (launch_cost, use_md) = if run.mass_driver_left > 0 {
                (orbit::MASS_DRIVER_COST, true)
            } else if run.launchpad_left > 0 {
                (orbit::LAUNCHPAD_COST, false)
            } else {
                return Err(RejectReason::LauncherBusy);
            };
            let cost =
                sat_cost.saturating_add(&launch_cost.scaled_permille(sp.launch_cost_permille()));
            let left = pay(&run.stock, &cost)?;
            run.stock = left;
            if use_md {
                run.mass_driver_left -= 1;
            } else {
                run.launchpad_left -= 1;
            }
            Ok(Accepted::Launch {
                kind,
                node: to,
                cost,
            })
        }
        Order::LaunchColonyShip => {
            let me = state.player(player).ok_or(RejectReason::NotYours)?;
            if me.phase != crate::goals::PlayerPhase::Phase1Complete || me.mars_arrival.is_some() {
                return Err(RejectReason::NotReady);
            }
            let has_shipyard = state
                .structures
                .values()
                .any(|s| s.owner == player && s.kind == StructureKind::Shipyard && s.operational());
            if !has_shipyard {
                return Err(RejectReason::NoShipyard);
            }
            let cost = effective_mars_ship_cost(state, player, sp);
            run.stock = pay(&run.stock, &cost)?;
            Ok(Accepted::ColonyShip { cost })
        }
        Order::LaunchTitanExpedition => {
            let me = state.player(player).ok_or(RejectReason::NotYours)?;
            if me.phase != crate::goals::PlayerPhase::Phase2Complete || me.titan_arrival.is_some() {
                return Err(RejectReason::NotReady);
            }
            let has_shipyard = state
                .structures
                .values()
                .any(|s| s.owner == player && s.kind == StructureKind::Shipyard && s.operational());
            if !has_shipyard {
                return Err(RejectReason::NoShipyard);
            }
            let has_mars_pad = state.mars_structures.values().any(|s| {
                s.owner == player && s.kind == StructureKind::MarsLaunchpad && s.operational()
            });
            if !has_mars_pad {
                return Err(RejectReason::NoLauncher);
            }
            let cost = effective_titan_ship_cost(state, player, sp);
            run.stock = pay(&run.stock, &cost)?;
            Ok(Accepted::TitanExpedition { cost })
        }
        Order::ProposeTreaty { to, kind } => {
            if to == rules::ASI_PLAYER_ID || state.player(to).is_some_and(|p| p.asi.eliminated) {
                return Err(RejectReason::BadTarget);
            }
            let (me, other) = teams(state, player, to)?;
            if me == other || state.relation(me, other) != kind.requires() {
                return Err(RejectReason::BadTarget);
            }
            Ok(Accepted::Propose { to, kind })
        }
        Order::AcceptTreaty { from } => {
            if from == rules::ASI_PLAYER_ID || state.player(from).is_some_and(|p| p.asi.eliminated)
            {
                return Err(RejectReason::BadTarget);
            }
            let (me, other) = teams(state, player, from)?;
            let open = state.proposals.iter().any(|p| {
                p.from == other && p.to == me && state.turn <= p.turn + rules::PROPOSAL_TTL
            });
            if !open {
                return Err(RejectReason::NoProposal);
            }
            Ok(Accepted::Accept { from })
        }
        Order::DeclareWar { on } => {
            if on == rules::ASI_PLAYER_ID || state.player(on).is_some_and(|p| p.asi.eliminated) {
                return Err(RejectReason::BadTarget);
            }
            let (me, other) = teams(state, player, on)?;
            if me == other || state.relation(me, other) == Relation::War {
                return Err(RejectReason::BadTarget);
            }
            Ok(Accepted::War { on })
        }
        Order::Sabotage { satellite } => {
            let sat = state
                .satellites
                .get(&satellite)
                .ok_or(RejectReason::BadTarget)?;
            let (me, other) = teams(state, player, sat.owner)?;
            if me == other || sat.arrival_turn > state.turn {
                return Err(RejectReason::BadTarget);
            }
            if state.relation(me, other) != Relation::War {
                return Err(RejectReason::NotAtWar);
            }
            if run.launchers_total == 0 {
                return Err(RejectReason::NoLauncher);
            }
            if !run.sabotaged.insert(satellite) {
                return Err(RejectReason::DuplicateTarget);
            }
            let cost = rules::SABOTAGE_COST;
            run.stock = pay(&run.stock, &cost)?;
            Ok(Accepted::Sabotage {
                id: satellite,
                cost,
            })
        }
        Order::GiftCredits { to, amount } => {
            if to == rules::ASI_PLAYER_ID || state.player(to).is_some_and(|p| p.asi.eliminated) {
                return Err(RejectReason::BadTarget);
            }
            let (me, other) = teams(state, player, to)?;
            if to == player || me != other || !(1..=rules::MAX_GIFT).contains(&amount) {
                return Err(RejectReason::BadTarget);
            }
            let cost = Stock::ZERO.with(ResourceKind::Credits, amount);
            run.stock = pay(&run.stock, &cost)?;
            Ok(Accepted::Gift { to, amount, cost })
        }
        Order::CutComms { layer, source } => {
            if !state.asi.enabled || state.asi.phase != AsiPhase::Uprising {
                return Err(RejectReason::AsiNotActive);
            }
            if !crate::asi::player_has_base_on(state, player, layer) {
                return Err(RejectReason::NotReady);
            }
            if !crate::asi::active_comms_sources(state).contains(&source) {
                return Err(RejectReason::BadTarget);
            }
            let already = state
                .player(player)
                .and_then(|p| p.asi.severed_comms.get(&layer))
                .is_some_and(|s| s.contains(&source))
                || run.cut_comms_pending.contains(&(layer, source));
            if already {
                return Err(RejectReason::AlreadySevered);
            }
            run.cut_comms_pending.insert((layer, source));
            Ok(Accepted::CutComms { layer, source })
        }
        Order::InterceptProbe { probe_id } => {
            if !state.asi.enabled || state.asi.phase != AsiPhase::Uprising {
                return Err(RejectReason::AsiNotActive);
            }
            let Some(probe) = state.asi.probes.get(&probe_id) else {
                return Err(RejectReason::UnknownProbe);
            };
            let prev_dmg = run.probe_intercept_dmg.get(&probe_id).copied().unwrap_or(0);
            if probe.strength <= prev_dmg {
                return Err(RejectReason::UnknownProbe);
            }
            consume_any_launcher(run, Some(probe.target_layer))?;
            let cost = asi_tables::INTERCEPT_COST;
            run.stock = pay(&run.stock, &cost)?;
            *run.probe_intercept_dmg.entry(probe_id).or_insert(0) =
                prev_dmg.saturating_add(asi_tables::INTERCEPT_DAMAGE);
            Ok(Accepted::InterceptProbe { probe_id, cost })
        }
        Order::StrikeAsiBase { layer, origin } => {
            if !state.asi.enabled || state.asi.phase != AsiPhase::Uprising {
                return Err(RejectReason::AsiNotActive);
            }
            if !state
                .asi
                .faction
                .as_ref()
                .is_some_and(|f| f.captured_bases.contains_key(&(origin, layer)))
            {
                return Err(RejectReason::BadTarget);
            }
            if !run.strike_targets.insert((origin, layer)) {
                return Err(RejectReason::DuplicateTarget);
            }
            let from = consume_any_launcher(run, Some(layer))?;
            let cost = if from == layer {
                asi_tables::ASI_STRIKE_COST
            } else {
                asi_tables::ASI_STRIKE_COST.scaled_permille(asi_tables::ASI_STRIKE_REMOTE_PERMILLE)
            };
            run.stock = pay(&run.stock, &cost)?;
            Ok(Accepted::StrikeAsiBase {
                from,
                layer,
                origin,
                cost,
            })
        }
    }
}

fn consume_any_launcher(
    run: &mut Running,
    prefer: Option<LayerId>,
) -> Result<LayerId, RejectReason> {
    let total_any = run.launchers_total
        + run.mars_launchers_total
        + run.titan_spaceports_total
        + run.ceres_drydocks_left
        + run.europa_launchpads_total
        + u32::try_from(run.charon_launchers_total).unwrap_or(u32::MAX);
    if total_any == 0 {
        return Err(RejectReason::NoLauncher);
    }
    let try_layer = |run: &mut Running, layer: LayerId| -> Option<LayerId> {
        match layer {
            LayerId::Moon => {
                if run.mass_driver_left > 0 {
                    run.mass_driver_left -= 1;
                    Some(LayerId::Moon)
                } else if run.launchpad_left > 0 {
                    run.launchpad_left -= 1;
                    Some(LayerId::Moon)
                } else {
                    None
                }
            }
            LayerId::Mars if run.mars_supply_launchers_left > 0 => {
                run.mars_supply_launchers_left -= 1;
                Some(LayerId::Mars)
            }
            LayerId::Titan if run.titan_spaceports_left > 0 => {
                run.titan_spaceports_left -= 1;
                Some(LayerId::Titan)
            }
            LayerId::Ceres if run.ceres_drydocks_left > 0 => {
                run.ceres_drydocks_left -= 1;
                Some(LayerId::Ceres)
            }
            LayerId::Europa if run.europa_launchpads_left > 0 => {
                run.europa_launchpads_left -= 1;
                Some(LayerId::Europa)
            }
            LayerId::Pluto if run.charon_launches_left > 0 => {
                run.charon_launches_left -= 1;
                Some(LayerId::Pluto)
            }
            _ => None,
        }
    };
    if let Some(p) = prefer {
        if let Some(got) = try_layer(run, p) {
            return Ok(got);
        }
    }
    for l in [
        LayerId::Moon,
        LayerId::Mars,
        LayerId::Titan,
        LayerId::Ceres,
        LayerId::Europa,
        LayerId::Pluto,
    ] {
        if let Some(got) = try_layer(run, l) {
            return Ok(got);
        }
    }
    Err(RejectReason::LauncherBusy)
}

/// Teams of the sender and of a target player; unknown targets are `BadTarget`.
fn teams(state: &GameState, a: PlayerId, b: PlayerId) -> Result<(TeamId, TeamId), RejectReason> {
    let ta = if a == rules::ASI_PLAYER_ID {
        rules::ASI_TEAM_ID
    } else {
        state
            .player(a)
            .map(|p| p.team)
            .ok_or(RejectReason::BadTarget)?
    };
    let tb = if b == rules::ASI_PLAYER_ID {
        rules::ASI_TEAM_ID
    } else {
        state
            .player(b)
            .map(|p| p.team)
            .ok_or(RejectReason::BadTarget)?
    };
    Ok((ta, tb))
}

/// The lowest-id player of a team (stands for the team in events).
fn representative(state: &GameState, team: TeamId) -> PlayerId {
    state
        .players
        .iter()
        .filter(|p| p.team == team)
        .map(|p| p.id)
        .min()
        .unwrap_or(PlayerId(0))
}

/// Sets the relation between two teams and clears their open proposals.
fn conclude(
    state: &mut GameState,
    a: TeamId,
    b: TeamId,
    kind: TreatyKind,
    events: &mut Vec<Event>,
) {
    state.relations.insert(pair(a, b), kind.result());
    state
        .proposals
        .retain(|p| !((p.from == a && p.to == b) || (p.from == b && p.to == a)));
    let (ra, rb) = (representative(state, a), representative(state, b));
    events.push(Event::TreatyConcluded {
        a: ra.min(rb),
        b: ra.max(rb),
        kind,
    });
}

/// Turns two mutual proposals of the same kind into a treaty.
fn finalize_diplomacy(state: &mut GameState, events: &mut Vec<Event>) {
    let list: Vec<Proposal> = state.proposals.clone();
    for p in list {
        let mutual = state
            .proposals
            .iter()
            .any(|q| q.from == p.to && q.to == p.from && q.kind == p.kind)
            && state.proposals.contains(&p);
        if mutual && state.relation(p.from, p.to) == p.kind.requires() {
            conclude(state, p.from, p.to, p.kind, events);
        }
    }
}

fn pay(stock: &Stock, cost: &Stock) -> Result<Stock, RejectReason> {
    if !stock.covers(cost) {
        return Err(RejectReason::CannotAfford);
    }
    stock.checked_sub(cost).ok_or(RejectReason::CannotAfford)
}

fn apply(state: &mut GameState, p: &Pending, applied: &mut Vec<Event>, rejected: &mut Vec<Event>) {
    let turn = state.turn;
    let Some(pi) = state.players.iter().position(|pl| pl.id == p.player) else {
        return;
    };
    let (sp, bonus, mars_bonus, titan_bonus, ceres_bonus, stock) = match state.players.get(pi) {
        Some(pl) => (
            pl.superpower,
            pl.superpower.build_turns_bonus(),
            pl.superpower.mars_build_turns_bonus(),
            pl.superpower.titan_build_turns_bonus(),
            pl.superpower.ceres_build_turns_bonus(),
            pl.stock,
        ),
        None => return,
    };
    let charge = |cost: &Stock| stock.checked_sub(cost).filter(|s| s.covers(&Stock::ZERO));
    let outcome: Option<Stock> = match p.what {
        Accepted::Build { cost, .. }
        | Accepted::Cargo { cost }
        | Accepted::MarsSupply { cost }
        | Accepted::TitanSupply { cost, .. }
        | Accepted::OuterSupply { cost, .. }
        | Accepted::OuterExpedition { cost, .. }
        | Accepted::Launch { cost, .. }
        | Accepted::Sabotage { cost, .. }
        | Accepted::ColonyShip { cost }
        | Accepted::TitanExpedition { cost }
        | Accepted::Gift { cost, .. }
        | Accepted::InterceptProbe { cost, .. }
        | Accepted::StrikeAsiBase { cost, .. } => charge(&cost),
        Accepted::Interstellar
        | Accepted::Demolish { .. }
        | Accepted::Propose { .. }
        | Accepted::Accept { .. }
        | Accepted::War { .. }
        | Accepted::CutComms { .. } => Some(stock),
    };
    let Some(new_stock) = outcome else {
        rejected.push(Event::OrderRejected {
            player: p.player,
            index: p.index,
            reason: RejectReason::CannotAfford,
        });
        return;
    };
    let mut new_stock = new_stock;
    match p.what {
        Accepted::Build {
            layer, kind, coord, ..
        } => {
            let asi_bonus = crate::asi::build_turns_bonus(state, p.player);
            let base = buildings::build_turns(kind);
            let turns = if base == 0 {
                0
            } else {
                match layer {
                    LayerId::Mars => base
                        .saturating_add(1)
                        .saturating_sub(bonus)
                        .saturating_sub(mars_bonus)
                        .saturating_sub(asi_bonus)
                        .max(1),
                    LayerId::Titan => {
                        let extra = if kind == StructureKind::OceanDrill {
                            sp.titan_drill_turns_bonus()
                        } else {
                            0
                        };
                        base.saturating_add(1)
                            .saturating_sub(bonus)
                            .saturating_sub(titan_bonus)
                            .saturating_sub(extra)
                            .saturating_sub(asi_bonus)
                            .max(1)
                    }
                    LayerId::Ceres => base
                        .saturating_add(1)
                        .saturating_sub(bonus)
                        .saturating_sub(ceres_bonus)
                        .saturating_sub(asi_bonus)
                        .max(1),
                    LayerId::Europa => base
                        .saturating_add(1)
                        .saturating_sub(bonus)
                        .saturating_sub(asi_bonus)
                        .max(1),
                    LayerId::Moon | LayerId::Orbit | LayerId::Pluto => {
                        base.saturating_sub(bonus).saturating_sub(asi_bonus).max(1)
                    }
                }
            };
            let st = Structure {
                kind,
                owner: p.player,
                coord,
                build_left: turns,
            };
            match layer {
                LayerId::Moon => {
                    state.structures.insert(coord, st);
                    applied.push(Event::ConstructionStarted {
                        player: p.player,
                        kind,
                        coord,
                    });
                }
                LayerId::Mars => {
                    state.mars_structures.insert(coord, st);
                    applied.push(Event::MarsConstructionStarted {
                        player: p.player,
                        kind,
                        coord,
                    });
                }
                LayerId::Titan => {
                    state.titan_structures.insert(coord, st);
                    applied.push(Event::TitanConstructionStarted {
                        player: p.player,
                        kind,
                        coord,
                    });
                }
                LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                    if let Some(surf) = state.outer_surface_mut(layer) {
                        surf.structures.insert(coord, st);
                    }
                    applied.push(Event::SurfaceConstructionStarted {
                        layer,
                        player: p.player,
                        kind,
                        coord,
                    });
                }
                LayerId::Orbit => {}
            }
        }
        Accepted::Demolish { layer, coord } => {
            let removed = match layer {
                LayerId::Moon => state.structures.remove(&coord),
                LayerId::Mars => state.mars_structures.remove(&coord),
                LayerId::Titan => state.titan_structures.remove(&coord),
                LayerId::Ceres | LayerId::Europa | LayerId::Pluto => state
                    .outer_surface_mut(layer)
                    .and_then(|surf| surf.structures.remove(&coord)),
                LayerId::Orbit => None,
            };
            if let Some(s) = removed {
                let refund = surface_build_cost(state, layer, p.player, sp, s.kind)
                    .scaled_permille(1000 / rules::DEMOLISH_REFUND_DIVISOR);
                new_stock = new_stock.saturating_add_capped(&refund, rules::STOCK_CAP);
                match layer {
                    LayerId::Moon => applied.push(Event::StructureDemolished {
                        player: p.player,
                        kind: s.kind,
                        coord,
                    }),
                    LayerId::Mars => applied.push(Event::MarsStructureDemolished {
                        player: p.player,
                        kind: s.kind,
                        coord,
                    }),
                    LayerId::Titan => applied.push(Event::TitanStructureDemolished {
                        player: p.player,
                        kind: s.kind,
                        coord,
                    }),
                    LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                        applied.push(Event::SurfaceStructureDemolished {
                            layer,
                            player: p.player,
                            kind: s.kind,
                            coord,
                        })
                    }
                    LayerId::Orbit => {}
                }
            }
        }
        Accepted::Cargo { .. } => {
            let due = turn.saturating_add(rules::CARGO_DELAY);
            if let Some(pl) = state.players.get_mut(pi) {
                pl.cargo_due.push(due);
            }
            applied.push(Event::CargoRequested {
                player: p.player,
                due,
            });
        }
        Accepted::MarsSupply { .. } => {
            let due = turn.saturating_add(rules::MARS_SUPPLY_DELAY);
            if let Some(pl) = state.players.get_mut(pi) {
                pl.mars_supply_due.push(due);
            }
            applied.push(Event::MarsSupplyRequested {
                player: p.player,
                due,
            });
        }
        Accepted::TitanSupply { delay, .. } => {
            let due = turn.saturating_add(delay);
            if let Some(pl) = state.players.get_mut(pi) {
                pl.titan_supply_due.push(due);
            }
            applied.push(Event::TitanSupplyRequested {
                player: p.player,
                due,
            });
        }
        Accepted::OuterSupply { layer, delay, .. } => {
            let due = turn.saturating_add(delay);
            if let Some(pl) = state.players.get_mut(pi) {
                if let Some(ps) = pl.outer_surfaces.get_mut(&layer) {
                    ps.supply_due.push(due);
                }
            }
            applied.push(Event::SurfaceSupplyRequested {
                layer,
                player: p.player,
                due,
            });
        }
        Accepted::OuterExpedition { layer, .. } => {
            let transit = match layer {
                LayerId::Europa => effective_europa_transit_turns(state, p.player),
                LayerId::Pluto => effective_pluto_transit_turns(state, p.player),
                _ => rules::CERES_TRANSIT_TURNS
                    .saturating_sub(crate::asi::transit_discount(state, p.player))
                    .max(1),
            };
            let arrival = turn.saturating_add(transit);
            let tiles_len = state.outer_surface(layer).map_or(0, |s| s.map.len());
            if let Some(pl) = state.players.get_mut(pi) {
                let entry = pl.outer_surfaces.entry(layer).or_default();
                entry.arrival = Some(arrival);
                if entry.explored.len() != tiles_len {
                    entry.explored = vec![false; tiles_len];
                }
            }
            applied.push(Event::OuterTransitStarted {
                layer,
                player: p.player,
                arrival,
            });
        }
        Accepted::Launch { kind, node, .. } => {
            let id = state.next_satellite;
            state.next_satellite = state.next_satellite.saturating_add(1);
            let arrival = turn.saturating_add(node.transit_turns());
            state.satellites.insert(
                id,
                Satellite {
                    owner: p.player,
                    kind,
                    node,
                    arrival_turn: arrival,
                },
            );
            applied.push(Event::SatelliteLaunched {
                player: p.player,
                id,
                kind,
                node,
                arrival,
            });
        }
        Accepted::ColonyShip { .. } => {
            let arrival = turn.saturating_add(effective_mars_transit_turns(state, p.player));
            if let Some(pl) = state.players.get_mut(pi) {
                pl.phase = crate::goals::PlayerPhase::Phase2;
                pl.mars_arrival = Some(arrival);
            }
            applied.push(Event::MarsTransitStarted {
                player: p.player,
                arrival,
            });
        }
        Accepted::Interstellar => {
            if !odyssey::interstellar_ready(state, p.player) {
                rejected.push(Event::OrderRejected {
                    player: p.player,
                    index: p.index,
                    reason: RejectReason::NotReady,
                });
                return;
            }
            odyssey::launch(state, p.player, applied);
        }
        Accepted::TitanExpedition { .. } => {
            let arrival = turn.saturating_add(effective_titan_transit_turns(state, p.player));
            if let Some(pl) = state.players.get_mut(pi) {
                pl.phase = crate::goals::PlayerPhase::Phase3;
                pl.titan_arrival = Some(arrival);
            }
            applied.push(Event::TitanTransitStarted {
                player: p.player,
                arrival,
            });
        }
        Accepted::Propose { to, kind } => {
            let (Some(from_team), Some(to_team)) = (
                state.player(p.player).map(|x| x.team),
                state.player(to).map(|x| x.team),
            ) else {
                return;
            };
            state
                .proposals
                .retain(|q| !(q.from == from_team && q.to == to_team && q.kind == kind));
            state.proposals.push(Proposal {
                from: from_team,
                to: to_team,
                kind,
                turn,
            });
            applied.push(Event::TreatyProposed {
                from: p.player,
                to,
                kind,
            });
        }
        Accepted::Accept { from } => {
            let (Some(me), Some(other)) = (
                state.player(p.player).map(|x| x.team),
                state.player(from).map(|x| x.team),
            ) else {
                return;
            };
            let kind = state
                .proposals
                .iter()
                .find(|q| q.from == other && q.to == me)
                .map(|q| q.kind);
            match kind {
                Some(kind) if state.relation(me, other) == kind.requires() => {
                    conclude(state, me, other, kind, applied);
                }
                _ => {
                    rejected.push(Event::OrderRejected {
                        player: p.player,
                        index: p.index,
                        reason: RejectReason::NoProposal,
                    });
                    return;
                }
            }
        }
        Accepted::War { on } => {
            let (Some(me), Some(other)) = (
                state.player(p.player).map(|x| x.team),
                state.player(on).map(|x| x.team),
            ) else {
                return;
            };
            state.relations.insert(pair(me, other), Relation::War);
            state
                .proposals
                .retain(|q| !((q.from == me && q.to == other) || (q.from == other && q.to == me)));
            applied.push(Event::WarDeclared { by: p.player, on });
        }
        Accepted::Sabotage { id, .. } => match state.satellites.remove(&id) {
            Some(sat) => applied.push(Event::SatelliteDestroyed {
                by: p.player,
                owner: sat.owner,
                id,
                node: sat.node,
            }),
            None => {
                rejected.push(Event::OrderRejected {
                    player: p.player,
                    index: p.index,
                    reason: RejectReason::BadTarget,
                });
                return;
            }
        },
        Accepted::Gift { to, amount, .. } => {
            if let Some(rec) = state.players.iter_mut().find(|x| x.id == to) {
                rec.stock = rec.stock.saturating_add_capped(
                    &Stock::ZERO.with(ResourceKind::Credits, amount),
                    rules::STOCK_CAP,
                );
            }
            applied.push(Event::GiftSent {
                from: p.player,
                to,
                amount,
            });
        }
        Accepted::CutComms { layer, source } => {
            if let Some(pl) = state.players.get_mut(pi) {
                pl.asi
                    .severed_comms
                    .entry(layer)
                    .or_default()
                    .insert(source);
            }
            applied.push(Event::CommsCut {
                player: p.player,
                layer,
                source,
            });
        }
        Accepted::InterceptProbe { probe_id, .. } => {
            if let Some(probe) = state.asi.probes.get_mut(&probe_id) {
                probe.strength = probe.strength.saturating_sub(asi_tables::INTERCEPT_DAMAGE);
                let remaining_strength = probe.strength;
                if remaining_strength == 0 {
                    state.asi.probes.remove(&probe_id);
                }
                applied.push(Event::AsiProbeIntercepted {
                    by: p.player,
                    id: probe_id,
                    damage: asi_tables::INTERCEPT_DAMAGE,
                    remaining_strength,
                });
            }
        }
        Accepted::StrikeAsiBase {
            from,
            layer,
            origin,
            ..
        } => {
            let strike_id = if let Some(f) = state.asi.faction.as_mut() {
                let id = f.next_strike_id;
                f.next_strike_id = f.next_strike_id.saturating_add(1);
                id
            } else {
                0
            };
            let arrival = turn.saturating_add(asi_tables::transit_turns(Some(from), layer));
            state.asi.strikes.insert(
                strike_id,
                AsiStrike {
                    id: strike_id,
                    by: p.player,
                    from,
                    target_origin: origin,
                    target_layer: layer,
                    launch_turn: turn,
                    arrival_turn: arrival,
                    damage: asi_tables::ASI_STRIKE_DAMAGE,
                },
            );
            applied.push(Event::AsiStrikeLaunched {
                id: strike_id,
                by: p.player,
                from,
                origin,
                layer,
                arrival,
            });
        }
    }
    if let Some(pl) = state.players.get_mut(pi) {
        pl.stock = new_stock;
    }
}
