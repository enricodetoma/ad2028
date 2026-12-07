//! AI opponents for A.D. 2028.
//!
//! The AI sees exactly what a human seat sees (a [`PlayerView`]) and returns ordinary [`Order`]s.
//! It never touches `GameState`. Its randomness comes from a PRNG seeded from `(params.seed, viewer, turn)`,
//! so the same view and params always give the same orders (reproducible runs).
//!
//! Strategy, in priority order each turn:
//! 1. diplomacy (accept open treaties when cooperative);
//! 2. emergency Earth cargo / emergency Mars supply pod when life support is about to run dry;
//! 3. Mars (colony ship launch, storm-resilient power, local life support, and the 3 Mars goals);
//! 4. orbital launches (Shipyard modules, L1 Solar Shades, MarsOrbit mirrors/comms in Phase 2);
//! 5. lunar buildings (life-support deficits first, then Phase 1 build order + He-3 for Mars Reactors).
//!    The hard preset plays the Phase 1 economy rush instead (`AiParams::phase1_rush`): outposts and mines
//!    first while living off the starting life-support stock, industry after the opening.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod selfplay;

use std::collections::BTreeSet;

use ad2028_core::data::asi as asi_tables;
use ad2028_core::data::buildings;
use ad2028_core::data::climate as climate_tables;
use ad2028_core::data::orbit::{self, OrbitalNode, SatelliteKind};
use ad2028_core::data::rules;
use ad2028_core::data::titan_climate as titan_tables;
use ad2028_core::goals::PlayerPhase;
use ad2028_core::{
    AsiPhase, CeresGoalId, CeresHazard, DustLevel, EuropaCycle, EuropaGoalId, HexCoord,
    InterstellarTech, LayerId, Light, Order, Pcg32, PlayerView, ResourceKind as R, Stock,
    StructureKind as K, TitanGoalId, TitanWeather, VictoryMode,
};

/// Tunables of the AI. They change decision quality only, never rules, costs or vision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiParams {
    /// Mixed into the per-turn PRNG.
    pub seed: u64,
    /// Turns at the start of the game during which the AI submits no orders.
    pub opening_delay: u32,
    /// Chance (permille) to do nothing on a turn.
    pub idle_permille: u32,
    /// Maximum construction orders per turn on each layer.
    pub max_builds: usize,
    /// Extra shade satellites beyond the estimated need.
    pub shade_margin: i64,
    /// Whether the AI may order emergency Earth cargo / Mars supply pods.
    pub emergency_cargo: bool,
    /// Turns of foresight when sizing the shade fleet.
    pub shade_lookahead: u32,
    /// Extra regolith mines beyond the standard build order (a stronger economy).
    pub mine_bonus: i32,
    /// Whether the AI accepts treaty proposals made to its team (it never declares war).
    pub accepts_treaties: bool,
    /// Phase 1 economy rush (the route found by the RL balance probe, `docs/balance/superpowers.md`):
    /// live off the starting life-support stock while expanding with outposts, mines and habitats,
    /// and only then build industry, the Mass Driver and the Shipyard.
    pub phase1_rush: bool,
}

impl AiParams {
    /// Slow, forgetful opponent.
    pub const fn easy(seed: u64) -> AiParams {
        AiParams {
            seed,
            opening_delay: 10,
            idle_permille: 250,
            max_builds: 1,
            shade_margin: 0,
            emergency_cargo: true,
            shade_lookahead: 6,
            mine_bonus: -1,
            accepts_treaties: false,
            phase1_rush: false,
        }
    }

    /// Solid opponent.
    pub const fn normal(seed: u64) -> AiParams {
        AiParams {
            seed,
            opening_delay: 0,
            idle_permille: 50,
            max_builds: 2,
            shade_margin: 1,
            emergency_cargo: true,
            shade_lookahead: 8,
            mine_bonus: 0,
            accepts_treaties: true,
            phase1_rush: false,
        }
    }

    /// Efficient opponent.
    pub const fn hard(seed: u64) -> AiParams {
        AiParams {
            seed,
            opening_delay: 0,
            idle_permille: 0,
            max_builds: 3,
            shade_margin: 2,
            emergency_cargo: true,
            shade_lookahead: 16,
            mine_bonus: 3,
            accepts_treaties: true,
            phase1_rush: true,
        }
    }
}

/// Non-life-support lunar build order: `(kind, how many in total)`.
const BUILD_ORDER: &[(K, usize)] = &[
    (K::RegolithMine, 2),
    (K::Habitat, 1),
    (K::RegolithMine, 3),
    (K::Factory, 1),
    (K::Habitat, 2),
    (K::Launchpad, 1),
    (K::Electrolyzer, 2),
    (K::RegolithMine, 4),
    (K::MassDriver, 1),
    (K::Habitat, 3),
    (K::Shipyard, 1),
    (K::Habitat, 4),
];

/// Build order with `AiParams::phase1_rush`: mines first (Minerals are the first bottleneck), then habitats
/// (Credits are the next one), industry after.
/// Life support is not listed: it is added when a resource would run dry (see `RUSH_LIFE_HORIZON`).
const RUSH_ORDER: &[(K, usize)] = &[
    (K::RegolithMine, 4),
    (K::RegolithMine, 6),
    (K::Habitat, 2),
    (K::RegolithMine, 8),
    (K::Habitat, 4),
    (K::Factory, 1),
    (K::Launchpad, 1),
    (K::Habitat, 6),
    (K::Electrolyzer, 2),
    (K::RegolithMine, 10),
    (K::MassDriver, 1),
    (K::Shipyard, 1),
];
/// Outposts the rush founds early (minerals without upkeep, and reach for more deposits).
const RUSH_OUTPOSTS: usize = 8;
/// In the rush opening, a life-support deficit is fixed only once stock would run dry within this many turns.
const RUSH_LIFE_HORIZON: i64 = 12;
/// Longest rush opening (economy only: no industry, life support only before it runs dry).
const RUSH_OPENING_TURNS: u32 = 32;
/// Mines and habitats that end the rush opening early.
const RUSH_OPENING_MINES: usize = 8;
const RUSH_OPENING_HABITATS: usize = 4;
/// Extra lunar construction orders per turn during the rush.
const RUSH_EXTRA_BUILDS: usize = 2;

/// Credits kept in hand when founding exploration outposts.
const EXPLORE_RESERVE: i64 = 80;
/// Upper bound on lunar outposts.
const MAX_OUTPOSTS: usize = 10;
/// Upper bound on Mars outposts.
const MAX_MARS_OUTPOSTS: usize = 6;
/// Upper bound on Titan outposts.
const MAX_TITAN_OUTPOSTS: usize = 8;
/// Upper bound on Ceres outposts.
const MAX_CERES_OUTPOSTS: usize = 8;

/// Minimum projected net per turn the AI wants on each life-support resource.
const LIFE_MARGIN: i64 = 2;
/// Turns of deficit a surface stock must cover before a consumer is placed without a new producer.
const STOCK_COVER_TURNS: i64 = 60;

/// Whether a build that pushes a life-support net negative may go ahead anyway: its producer has no
/// reachable site (waiting would stall the goals for good) and the stock covers the deficit for
/// `STOCK_COVER_TURNS`.
fn life_deficit_covered(producer: Placed, stock: &Stock, after: &Stock, worst: R) -> bool {
    producer == Placed::Blocked && stock.get(worst) + after.get(worst) * STOCK_COVER_TURNS >= 0
}

struct Plan<'a> {
    view: &'a PlayerView,
    budget: Stock,
    /// Own lunar structure kinds including those under construction, with their coordinates.
    own: Vec<(K, HexCoord, bool)>,
    occupied: BTreeSet<HexCoord>,
    /// Lunar hexes ordered this turn: they do not extend build range until the order is accepted.
    /// Only honoured with `phase1_rush` (`strict_range`), so the easy/normal baselines stay as recorded.
    planned: BTreeSet<HexCoord>,
    strict_range: bool,
    base: HexCoord,
    orders: Vec<Order>,
    builds: usize,
    lunar_launches_used: usize,
    mars_launches_used: usize,
}

impl<'a> Plan<'a> {
    fn new(view: &'a PlayerView) -> Plan<'a> {
        let own: Vec<(K, HexCoord, bool)> = view
            .structures
            .iter()
            .filter(|s| s.owner == view.viewer)
            .map(|s| (s.kind, s.coord, s.operational()))
            .collect();
        let base = own
            .iter()
            .find(|(k, _, _)| *k == K::Base)
            .map_or(HexCoord::ORIGIN, |(_, c, _)| *c);
        Plan {
            view,
            budget: view.own.stock,
            own,
            occupied: view.structures.iter().map(|s| s.coord).collect(),
            planned: BTreeSet::new(),
            strict_range: false,
            base,
            orders: Vec::new(),
            builds: 0,
            lunar_launches_used: 0,
            mars_launches_used: 0,
        }
    }

    /// Lunar construction cost for this player (superpower perks apply).
    fn cost_of(&self, kind: K) -> Stock {
        buildings::cost(kind).scaled_permille(self.view.own.superpower.build_cost_permille())
    }

    /// Mars construction cost for this player (includes Mars surcharge & `MarsComms`).
    fn mars_cost_of(&self, kind: K) -> Stock {
        buildings::cost(kind)
            .scaled_permille(self.view.own.superpower.build_cost_permille())
            .scaled_permille(self.view.own.mars_cost_permille)
    }

    /// Titan construction cost for this player (includes Titan surcharge & `SaturnDepot`).
    fn titan_cost_of(&self, kind: K) -> Stock {
        buildings::cost(kind)
            .scaled_permille(self.view.own.superpower.build_cost_permille())
            .scaled_permille(self.view.own.titan_cost_permille)
    }

    /// Ceres construction cost for this player (includes Ceres surcharge & `BeltBeacon`).
    fn ceres_cost_of(&self, kind: K) -> Stock {
        let ceres_pm = self
            .view
            .own
            .outer_own
            .get(&LayerId::Ceres)
            .map_or(rules::CERES_COST_PERMILLE, |o| o.cost_permille);
        buildings::cost(kind)
            .scaled_permille(self.view.own.superpower.build_cost_permille())
            .scaled_permille(ceres_pm)
    }

    /// Europa construction cost for this player (includes Europa surcharge, `JovianRelay`, and `IceVaultHabitat` perk).
    fn europa_cost_of(&self, kind: K) -> Stock {
        let europa_pm = self
            .view
            .own
            .outer_own
            .get(&LayerId::Europa)
            .map_or(rules::EUROPA_COST_PERMILLE, |o| o.cost_permille);
        let scaled = buildings::cost(kind)
            .scaled_permille(self.view.own.superpower.build_cost_permille())
            .scaled_permille(europa_pm);
        if kind == K::IceVaultHabitat {
            scaled.scaled_permille(self.view.own.superpower.europa_ice_vault_permille())
        } else {
            scaled
        }
    }

    fn count(&self, kind: K) -> usize {
        self.own.iter().filter(|(k, _, _)| *k == kind).count()
    }

    fn operational(&self, kind: K) -> usize {
        self.own
            .iter()
            .filter(|(k, _, op)| *k == kind && *op)
            .count()
    }

    fn affordable(&self, cost: &Stock) -> bool {
        self.budget.covers(cost)
    }

    fn spend(&mut self, cost: &Stock) {
        if let Some(left) = self.budget.checked_sub(cost) {
            self.budget = left;
        }
    }

    /// Net per-turn balance of the lunar life-support resources once everything owned works.
    fn projected_net(&self) -> Stock {
        let mut net = Stock::ZERO;
        for (kind, coord, _) in &self.own {
            let mut out = buildings::output(*kind);
            if *kind == K::SolarArray {
                let t = self
                    .view
                    .tile_at(*coord)
                    .map_or(1000, buildings::solar_permille);
                out = out.scaled_permille(t * self.view.own.superpower.solar_permille() / 1000);
            }
            net = net.saturating_add(&out);
            net = net.saturating_add(&buildings::upkeep(*kind).scaled_permille(-1000));
        }
        for (_, s) in self
            .view
            .satellites
            .iter()
            .filter(|(_, s)| s.owner == self.view.viewer)
        {
            net = net.saturating_add(&s.kind.upkeep().scaled_permille(-1000));
        }
        net
    }

    /// Hexes within build range of an own lunar structure, free, and valid for `kind`.
    fn candidates(&self, kind: K) -> Vec<HexCoord> {
        let mut seen = BTreeSet::new();
        for (_, c, _) in self
            .own
            .iter()
            .filter(|(_, c, _)| !self.strict_range || !self.planned.contains(c))
        {
            for h in c.spiral(rules::BUILD_MAX_RANGE) {
                if self.occupied.contains(&h) {
                    continue;
                }
                if self
                    .view
                    .tile_at(h)
                    .is_some_and(|t| buildings::allowed_on(kind, t))
                {
                    seen.insert(h);
                }
            }
        }
        seen.into_iter().collect()
    }

    /// Best lunar hex for `kind`.
    fn best_site(&self, kind: K) -> Option<HexCoord> {
        let key = |c: &HexCoord| {
            let tile = self.view.tile_at(*c);
            let rich = tile.is_some_and(|t| t.deposit.is_some() || t.light == Light::EternalLight);
            let lit = tile.is_some_and(|t| t.light == Light::EternalLight);
            let waste = match kind {
                K::SolarArray => i32::from(!lit),
                K::IceMiner | K::RegolithMine | K::He3Extractor => 0,
                _ => i32::from(rich),
            };
            (waste, c.distance(self.base), *c)
        };
        self.candidates(kind).into_iter().min_by_key(key)
    }

    /// Tries to place `kind` on the Moon; if no site is in range, extends with an outpost.
    fn place(&mut self, kind: K) -> Placed {
        let cost = self.cost_of(kind);
        if !self.affordable(&cost) {
            return Placed::Wait;
        }
        if let Some(c) = self.best_site(kind) {
            self.commit_build(kind, c, &cost);
            return Placed::Yes;
        }
        self.extend_towards(kind);
        Placed::Blocked
    }

    fn commit_build(&mut self, kind: K, c: HexCoord, cost: &Stock) {
        self.spend(cost);
        self.occupied.insert(c);
        self.planned.insert(c);
        self.own.push((kind, c, false));
        self.orders.push(Order::Build { kind, coord: c });
        self.builds += 1;
    }

    fn extend_towards(&mut self, kind: K) {
        let cost = self.cost_of(K::Outpost);
        let reserve = cost.saturating_add(&Stock::ZERO.with(R::Credits, EXPLORE_RESERVE));
        if !self.affordable(&reserve) || self.count(K::Outpost) >= MAX_OUTPOSTS {
            return;
        }
        if self.own.iter().any(|(k, _, op)| *k == K::Outpost && !*op) {
            return;
        }
        let all = self.view.coords();
        let mut targets: Vec<HexCoord> = all
            .iter()
            .copied()
            .filter(|c| !self.occupied.contains(c))
            .filter(|c| {
                self.view
                    .tile_at(*c)
                    .is_some_and(|t| buildings::allowed_on(kind, t))
            })
            .collect();
        if targets.is_empty() {
            targets = all
                .iter()
                .copied()
                .filter(|c| self.view.tile_at(*c).is_none())
                .collect();
        }
        let own_dist = |t: &HexCoord| {
            self.own
                .iter()
                .map(|(_, c, _)| c.distance(*t))
                .min()
                .unwrap_or(u32::MAX)
        };
        let Some(target) = targets.into_iter().min_by_key(|t| (own_dist(t), *t)) else {
            return;
        };
        let now = own_dist(&target);
        let step = self
            .candidates(K::Outpost)
            .into_iter()
            .filter(|c| *c != target && c.distance(target) < now)
            .min_by_key(|c| (c.distance(target), *c));
        if let Some(c) = step {
            self.commit_build(K::Outpost, c, &cost);
        }
    }
}

/// Outcome of trying to fulfil one plan entry.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Placed {
    Yes,
    Wait,
    Blocked,
}

/// Which lunar producer fixes the deficit of a life-support resource.
fn producer_for(resource: R) -> K {
    match resource {
        R::Energy => K::SolarArray,
        R::Water => K::IceMiner,
        R::Oxygen => K::Electrolyzer,
        _ => K::Greenhouse,
    }
}

/// Decides one turn of orders for the viewer of `view`.
pub fn decide(view: &PlayerView, params: &AiParams) -> Vec<Order> {
    if view.own.asi.eliminated || view.asi.phase == AsiPhase::TotalDefeat {
        return Vec::new();
    }
    if view.turn <= params.opening_delay && view.asi.phase != AsiPhase::Uprising {
        return Vec::new();
    }
    let mut rng = Pcg32::new(
        params.seed ^ (u64::from(view.turn) << 8) ^ u64::from(view.viewer.0),
        0x4149,
    );
    if view.asi.phase != AsiPhase::Uprising && rng.chance(params.idle_permille, 1000) {
        return Vec::new();
    }
    let mut plan = Plan::new(view);
    plan.strict_range = params.phase1_rush;

    if view.asi.enabled {
        asi_crisis_orders(&mut plan, params);
    }
    if view.victory_mode == VictoryMode::PlutoScenario {
        pluto(&mut plan, params);
        return plan.orders;
    }
    diplomacy(&mut plan, params);
    emergency_cargo(&mut plan, params);
    pluto(&mut plan, params);
    enceladus(&mut plan);
    titan(&mut plan, params);
    europa(&mut plan, params);
    ceres(&mut plan, params);
    mars(&mut plan, params);
    launches(&mut plan, params);
    builds(&mut plan, params);
    plan.orders
}

/// Cooperative personality: say yes to every open proposal made to our team.
fn diplomacy(plan: &mut Plan<'_>, params: &AiParams) {
    if !params.accepts_treaties {
        return;
    }
    for p in plan
        .view
        .proposals
        .iter()
        .filter(|p| p.to == plan.view.team)
    {
        if let Some(from) = plan.view.rivals.iter().find(|r| r.team == p.from) {
            plan.orders.push(Order::AcceptTreaty { from: from.id });
        }
    }
}

fn emergency_cargo(plan: &mut Plan<'_>, params: &AiParams) {
    if !params.emergency_cargo || plan.view.asi.earth_lost {
        return;
    }
    if plan.view.own.cargo_due.is_empty() {
        let low = rules::LIFE_SUPPORT.iter().any(|k| {
            let net = plan.view.own.last_net.get(*k);
            net < 0 && plan.view.own.stock.get(*k) + net * 6 < 0
        });
        let cost =
            rules::CARGO_COST.scaled_permille(plan.view.own.superpower.cargo_cost_permille());
        if low && plan.affordable(&cost.saturating_add(&Stock::ZERO.with(R::Credits, 100))) {
            plan.spend(&cost);
            plan.orders.push(Order::RequestCargo);
        }
    }
}

fn launches(plan: &mut Plan<'_>, params: &AiParams) {
    let md = plan.operational(K::MassDriver) * orbit::MASS_DRIVER_CAPACITY as usize;
    let lp = plan.operational(K::Launchpad) * orbit::LAUNCHPAD_CAPACITY as usize;
    let mut capacity = (md + lp).saturating_sub(plan.lunar_launches_used);
    if capacity == 0 || plan.operational(K::Factory) == 0 {
        return;
    }
    let me = plan.view.viewer;
    let mine = |kind: SatelliteKind, nodes: &[OrbitalNode]| {
        plan.view
            .satellites
            .iter()
            .filter(|(_, s)| s.owner == me && s.kind == kind && nodes.contains(&s.node))
            .count()
    };
    let mut modules = mine(
        SatelliteKind::ShipyardModule,
        &[OrbitalNode::LunarOrbit, OrbitalNode::L2],
    );
    let mut shades = mine(SatelliteKind::SolarShade, &[OrbitalNode::L1]);
    let mut comms = mine(SatelliteKind::MarsComms, &[OrbitalNode::MarsOrbit]);
    let mut mirrors = mine(SatelliteKind::OrbitalMirror, &[OrbitalNode::MarsOrbit]);

    let players = plan.view.rivals.len() + 1;
    let horizon = plan.view.turn.saturating_add(params.shade_lookahead);
    let quota = ad2028_core::climate::quota(horizon, players);
    let wanted = if plan.view.victory_mode == VictoryMode::EuropaScenario {
        0
    } else {
        usize::try_from(
            (quota + orbit::SHADE_PER_SATELLITE - 1) / orbit::SHADE_PER_SATELLITE
                + params.shade_margin,
        )
        .unwrap_or(0)
    };
    let infrastructure_ready = plan.operational(K::MassDriver) > 0
        || plan.view.anomaly * 4 >= climate_tables::THRESHOLDS[0] * 3;
    let launch_extra = |plan: &Plan<'_>, mass_driver: bool| {
        let base = if mass_driver {
            orbit::MASS_DRIVER_COST
        } else {
            orbit::LAUNCHPAD_COST
        };
        base.scaled_permille(plan.view.own.superpower.launch_cost_permille())
    };
    let energy_reserve = Stock::ZERO.with(R::Energy, 25);
    let in_mars_race = plan.view.mars.is_some()
        && !matches!(
            plan.view.victory_mode,
            VictoryMode::CeresScenario | VictoryMode::EuropaScenario
        );

    while capacity > 0 {
        let use_md = md > 0 && capacity > lp;
        let extra = launch_extra(plan, use_md);
        let (kind, node) = if plan.operational(K::Shipyard) > 0
            && modules < orbit::SHIPYARD_MODULES_REQUIRED as usize
        {
            (SatelliteKind::ShipyardModule, OrbitalNode::LunarOrbit)
        } else if infrastructure_ready && shades < wanted {
            (SatelliteKind::SolarShade, OrbitalNode::L1)
        } else if in_mars_race
            && params.max_builds >= 2
            && comms < 1
            && plan.budget.get(R::Minerals) > 260
        {
            (SatelliteKind::MarsComms, OrbitalNode::MarsOrbit)
        } else if in_mars_race
            && params.max_builds >= 3
            && mirrors < 1
            && plan.budget.get(R::Minerals) > 320
        {
            (SatelliteKind::OrbitalMirror, OrbitalNode::MarsOrbit)
        } else {
            break;
        };
        let taken = plan
            .view
            .satellites
            .iter()
            .filter(|(_, s)| s.node == node)
            .count()
            + plan
                .orders
                .iter()
                .filter(|o| matches!(o, Order::Launch { to, .. } if *to == node))
                .count();
        if u32::try_from(taken).unwrap_or(u32::MAX) >= node.slots() {
            break;
        }
        let cost = kind.cost().saturating_add(&extra);
        if !plan.affordable(&cost.saturating_add(&energy_reserve)) {
            break;
        }
        plan.spend(&cost);
        plan.orders.push(Order::Launch { kind, to: node });
        capacity -= 1;
        match kind {
            SatelliteKind::ShipyardModule => modules += 1,
            SatelliteKind::SolarShade => shades += 1,
            SatelliteKind::MarsComms => comms += 1,
            SatelliteKind::OrbitalMirror => mirrors += 1,
            SatelliteKind::RelayPower
            | SatelliteKind::RadarOrbiter
            | SatelliteKind::SaturnDepot
            | SatelliteKind::DawnSurveyor
            | SatelliteKind::BeltBeacon
            | SatelliteKind::ClipperProbe
            | SatelliteKind::JovianRelay
            | SatelliteKind::PlumeSkimmer
            | SatelliteKind::EnceladusRefuelDepot
            | SatelliteKind::PlumeSpectrometer
            | SatelliteKind::CharonOpticalRelay
            | SatelliteKind::SglPrecursor
            | SatelliteKind::InterceptorSat => {}
        }
    }

    launch_titan_orbit(plan, params, &energy_reserve);
    launch_ceres_orbit(plan, params, &energy_reserve);
    launch_jovian_flyby(plan, params, &energy_reserve);
}

fn launch_ceres_orbit(plan: &mut Plan<'_>, params: &AiParams, energy_reserve: &Stock) {
    let Some(ceres) = plan.view.outer_surfaces.get(&LayerId::Ceres) else {
        return;
    };
    let me = plan.view.viewer;
    let drydocks = ceres
        .structures
        .iter()
        .filter(|s| s.owner == me && s.kind == K::BeltDrydock && s.operational())
        .count();
    let mut cap = drydocks * orbit::BELT_DRYDOCK_CAPACITY as usize;
    if cap == 0 {
        return;
    }
    let mine = |kind: SatelliteKind| {
        plan.view
            .satellites
            .iter()
            .filter(|(_, s)| s.owner == me && s.kind == kind && s.node == OrbitalNode::CeresOrbit)
            .count()
            + plan
                .orders
                .iter()
                .filter(|o| {
                    matches!(
                        o,
                        Order::Launch {
                            kind: k,
                            to: OrbitalNode::CeresOrbit
                        } if *k == kind
                    )
                })
                .count()
    };
    let mut dawns = mine(SatelliteKind::DawnSurveyor);
    let mut beacons = mine(SatelliteKind::BeltBeacon);
    let beacon_target = if params.max_builds >= 3 {
        2
    } else if params.max_builds >= 2 {
        1
    } else {
        0
    };
    let extra = orbit::BELT_DRYDOCK_LAUNCH_COST
        .scaled_permille(plan.view.own.superpower.launch_cost_permille());
    let cost_guard = Stock::ZERO.with(R::Minerals, 110).with(R::Credits, 100);
    while cap > 0 {
        let kind = if dawns < 1 {
            SatelliteKind::DawnSurveyor
        } else if beacons < beacon_target {
            SatelliteKind::BeltBeacon
        } else {
            break;
        };
        let taken = plan
            .view
            .satellites
            .iter()
            .filter(|(_, s)| s.node == OrbitalNode::CeresOrbit)
            .count()
            + plan
                .orders
                .iter()
                .filter(|o| {
                    matches!(
                        o,
                        Order::Launch {
                            to: OrbitalNode::CeresOrbit,
                            ..
                        }
                    )
                })
                .count();
        if u32::try_from(taken).unwrap_or(u32::MAX) >= OrbitalNode::CeresOrbit.slots() {
            break;
        }
        let cost = kind.cost().saturating_add(&extra);
        let need = if dawns == 0 {
            cost.saturating_add(energy_reserve)
        } else {
            cost.saturating_add(energy_reserve)
                .saturating_add(&cost_guard)
        };
        if !plan.affordable(&need) {
            break;
        }
        plan.spend(&cost);
        plan.orders.push(Order::Launch {
            kind,
            to: OrbitalNode::CeresOrbit,
        });
        cap -= 1;
        match kind {
            SatelliteKind::DawnSurveyor => dawns += 1,
            SatelliteKind::BeltBeacon => beacons += 1,
            _ => {}
        }
    }
}

fn launch_jovian_flyby(plan: &mut Plan<'_>, params: &AiParams, energy_reserve: &Stock) {
    let Some(europa) = plan.view.outer_surfaces.get(&LayerId::Europa) else {
        return;
    };
    let shielded = plan
        .view
        .own
        .astrobiology
        .has_tech(InterstellarTech::RadiotrophicShielding);
    if europa.hazard_level == EuropaCycle::RadiationStorm.code() && !shielded {
        return;
    }
    let me = plan.view.viewer;
    let pads = europa
        .structures
        .iter()
        .filter(|s| s.owner == me && s.kind == K::JovianLaunchpad && s.operational())
        .count();
    let mut cap = pads * orbit::JOVIAN_LAUNCHPAD_CAPACITY as usize;
    if cap == 0 {
        return;
    }
    let mine = |kind: SatelliteKind| {
        plan.view
            .satellites
            .iter()
            .filter(|(_, s)| s.owner == me && s.kind == kind && s.node == OrbitalNode::JovianFlyby)
            .count()
            + plan
                .orders
                .iter()
                .filter(|o| {
                    matches!(
                        o,
                        Order::Launch {
                            kind: k,
                            to: OrbitalNode::JovianFlyby
                        } if *k == kind
                    )
                })
                .count()
    };
    let mut clippers = mine(SatelliteKind::ClipperProbe);
    let mut relays = mine(SatelliteKind::JovianRelay);
    let clipper_target = if params.max_builds >= 2 { 2 } else { 1 };
    let relay_target = 1usize;
    let extra = orbit::JOVIAN_LAUNCHPAD_LAUNCH_COST
        .scaled_permille(plan.view.own.superpower.launch_cost_permille());
    // Every seat needs one Clipper at the flyby for the infrastructure goal, and the slots are fewer
    // than five seats' full fleets. Extra craft leave one slot free per rival that has none yet, or
    // the last seat to build a launchpad finds the flyby full and can never finish.
    let rivals_without_clipper = plan
        .view
        .rivals
        .iter()
        .filter(|r| {
            !plan.view.satellites.iter().any(|(_, s)| {
                s.owner == r.id
                    && s.kind == SatelliteKind::ClipperProbe
                    && s.node == OrbitalNode::JovianFlyby
            })
        })
        .count();

    while cap > 0 {
        let first_clipper = clippers == 0;
        let kind = if clippers < clipper_target {
            SatelliteKind::ClipperProbe
        } else if relays < relay_target {
            SatelliteKind::JovianRelay
        } else {
            break;
        };
        let taken = plan
            .view
            .satellites
            .iter()
            .filter(|(_, s)| s.node == OrbitalNode::JovianFlyby)
            .count()
            + plan
                .orders
                .iter()
                .filter(|o| {
                    matches!(
                        o,
                        Order::Launch {
                            to: OrbitalNode::JovianFlyby,
                            ..
                        }
                    )
                })
                .count();
        let reserved = if first_clipper {
            0
        } else {
            rivals_without_clipper
        };
        if u32::try_from(taken.saturating_add(reserved)).unwrap_or(u32::MAX)
            >= OrbitalNode::JovianFlyby.slots()
        {
            break;
        }
        let cost = kind.cost().saturating_add(&extra);
        // The launch itself burns no Energy. The first Clipper skips the reserve: in the Europa
        // scenario the lunar Energy stock often runs dry, and waiting would stall the goal for good.
        let reserve = if first_clipper {
            Stock::ZERO
        } else {
            *energy_reserve
        };
        if !plan.affordable(&cost.saturating_add(&reserve)) {
            break;
        }
        plan.spend(&cost);
        plan.orders.push(Order::Launch {
            kind,
            to: OrbitalNode::JovianFlyby,
        });
        cap -= 1;
        match kind {
            SatelliteKind::ClipperProbe => clippers += 1,
            SatelliteKind::JovianRelay => relays += 1,
            _ => {}
        }
    }
}

fn launch_titan_orbit(plan: &mut Plan<'_>, params: &AiParams, energy_reserve: &Stock) {
    let Some(titan) = plan.view.titan.as_ref() else {
        return;
    };
    if titan.weather == TitanWeather::CryoSquall {
        return;
    }
    let me = plan.view.viewer;
    let ports = titan
        .structures
        .iter()
        .filter(|s| s.owner == me && s.kind == K::TitanSpaceport && s.operational())
        .count();
    let mut cap = ports * orbit::TITAN_SPACEPORT_CAPACITY as usize;
    if cap == 0 {
        return;
    }
    let mine = |kind: SatelliteKind| {
        plan.view
            .satellites
            .iter()
            .filter(|(_, s)| s.owner == me && s.kind == kind && s.node == OrbitalNode::TitanOrbit)
            .count()
    };
    let mut radars = mine(SatelliteKind::RadarOrbiter);
    let mut depots = mine(SatelliteKind::SaturnDepot);
    let depot_target = if params.max_builds >= 3 {
        2
    } else if params.max_builds >= 2 {
        1
    } else {
        0
    };
    let extra = orbit::TITAN_SPACEPORT_LAUNCH_COST
        .scaled_permille(plan.view.own.superpower.launch_cost_permille());

    let cost_guard = Stock::ZERO.with(R::Minerals, 140).with(R::Credits, 120);
    while cap > 0 {
        let kind = if radars < 1 {
            SatelliteKind::RadarOrbiter
        } else if depots < depot_target {
            SatelliteKind::SaturnDepot
        } else {
            break;
        };
        let taken = plan
            .view
            .satellites
            .iter()
            .filter(|(_, s)| s.node == OrbitalNode::TitanOrbit)
            .count()
            + plan
                .orders
                .iter()
                .filter(|o| {
                    matches!(
                        o,
                        Order::Launch {
                            to: OrbitalNode::TitanOrbit,
                            ..
                        }
                    )
                })
                .count();
        if u32::try_from(taken).unwrap_or(u32::MAX) >= OrbitalNode::TitanOrbit.slots() {
            break;
        }
        let cost = kind.cost().saturating_add(&extra);
        let need = if radars == 0 {
            cost.saturating_add(energy_reserve)
        } else {
            cost.saturating_add(energy_reserve)
                .saturating_add(&cost_guard)
        };
        if !plan.affordable(&need) {
            break;
        }
        plan.spend(&cost);
        plan.orders.push(Order::Launch {
            kind,
            to: OrbitalNode::TitanOrbit,
        });
        cap -= 1;
        match kind {
            SatelliteKind::RadarOrbiter => radars += 1,
            SatelliteKind::SaturnDepot => depots += 1,
            _ => {}
        }
    }
}

/// Phase 3 Titan strategy: launch the Titan expedition, maintain isolated cryogenic life support,
/// extract Hydrocarbons before building consumers, and pursue all 3 Titan victory goals.
fn titan(plan: &mut Plan<'_>, params: &AiParams) {
    let view = plan.view;
    let me = view.viewer;

    // 1. Launch expedition ship from cislunar Shipyard + operational MarsLaunchpad.
    let has_mars_pad = view.mars.as_ref().is_some_and(|m| {
        m.structures
            .iter()
            .any(|s| s.owner == me && s.kind == K::MarsLaunchpad && s.operational())
    });
    if matches!(
        view.victory_mode,
        VictoryMode::GrandCampaign | VictoryMode::TitanScenario | VictoryMode::SolarOdyssey
    ) && view.own.phase == PlayerPhase::Phase2Complete
        && view.own.titan_arrival.is_none()
        && plan.operational(K::Shipyard) > 0
        && has_mars_pad
        && (view.victory_mode != VictoryMode::SolarOdyssey || !wait_for_enceladus(plan))
        && plan.affordable(&view.own.titan_ship_cost)
    {
        plan.spend(&view.own.titan_ship_cost);
        plan.orders.push(Order::LaunchTitanExpedition);
        return;
    }

    let Some(titan) = view.titan.as_ref() else {
        return;
    };
    let Some(colony) = titan
        .colonies
        .iter()
        .find(|(p, _)| *p == me)
        .map(|(_, c)| *c)
    else {
        return;
    };

    // 2. Emergency Titan supply pod if Titan life support is running low.
    let lunar_launchers = plan.operational(K::MassDriver) + plan.operational(K::Launchpad);
    let can_supply = has_mars_pad || lunar_launchers > 0;
    if params.emergency_cargo
        && view.own.titan_supply_due.is_empty()
        && can_supply
        && !view.own.titan_goals.is_done(TitanGoalId::CryoFoothold)
    {
        let horizon = i64::from(view.own.titan_supply_delay.saturating_add(4));
        let titan_low = rules::LIFE_SUPPORT.iter().any(|k| {
            let net = view.own.titan_last_net.get(*k);
            net < 0 && view.own.titan_life_stock.get(*k) + net * horizon < 0
        });
        let supply_cost = view.own.titan_supply_cost;
        if titan_low
            && plan.affordable(&supply_cost.saturating_add(&Stock::ZERO.with(R::Credits, 60)))
        {
            plan.spend(&supply_cost);
            plan.orders.push(Order::SendTitanSupply);
        }
    }

    let mut taken: BTreeSet<HexCoord> = titan
        .structures
        .iter()
        .map(|s| s.coord)
        .chain(titan.colonies.iter().map(|(_, c)| *c))
        .collect();
    let mut own: Vec<(K, HexCoord, bool)> = titan
        .structures
        .iter()
        .filter(|s| s.owner == me)
        .map(|s| (s.kind, s.coord, s.operational()))
        .collect();

    let titan_count = |own: &[(K, HexCoord, bool)], k: K| -> usize {
        own.iter().filter(|(kind, _, _)| *kind == k).count()
    };

    // Normal/hard account for MethaneRain heating spikes; Turbine wind runs at conservative baseline.
    let heating_pm = if params.max_builds >= 2 {
        titan_tables::TITAN_HEATING_PERMILLE[1]
    } else {
        titan_tables::TITAN_HEATING_PERMILLE[0]
    };
    let turbine_pm = titan_tables::TITAN_TURBINE_PERMILLE[0]
        * view.own.superpower.titan_turbine_permille()
        / 1000;
    let harvester_pm = titan_tables::TITAN_HARVESTER_PERMILLE[0]
        * view.own.superpower.titan_hydrocarbon_permille()
        / 1000;

    let mars_he3 = view.mars.as_ref().map_or(0, |m| {
        m.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::Reactor && s.operational())
            .count() as i64
            * rules::REACTOR_HE3_UPKEEP
    });
    let projected_titan_net = |own: &[(K, HexCoord, bool)]| -> Stock {
        let mut up_col = rules::TITAN_COLONY_UPKEEP;
        let col_heat = up_col.get(R::Energy) * heating_pm / 1000;
        up_col = up_col.with(R::Energy, col_heat);
        let mut net = rules::TITAN_COLONY_OUTPUT.saturating_add(&up_col.scaled_permille(-1000));
        let mut he3_left = view.own.stock.get(R::Helium3).saturating_sub(mars_he3);
        for (kind, _, _) in own {
            if *kind == K::Reactor {
                if he3_left < rules::REACTOR_HE3_UPKEEP {
                    continue;
                }
                he3_left -= rules::REACTOR_HE3_UPKEEP;
            }
            let mut out = buildings::output(*kind);
            match *kind {
                K::CryoTurbine => out = out.scaled_permille(turbine_pm),
                K::MethaneHarvester => out = out.scaled_permille(harvester_pm),
                K::TholinRefinery => {
                    out = out.scaled_permille(view.own.superpower.titan_tholin_permille());
                }
                K::AeroHub | K::OceanDrill => {
                    out = out.scaled_permille(view.own.superpower.titan_science_permille());
                }
                _ => {}
            }
            net = net.saturating_add(&out);
            let mut up = buildings::upkeep(*kind);
            if matches!(*kind, K::Habitat | K::AeroHub | K::OceanDrill) {
                up = up.with(R::Energy, up.get(R::Energy) * heating_pm / 1000);
            }
            net = net.saturating_add(&up.scaled_permille(-1000));
        }
        net
    };

    let candidates =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, kind: K| -> Vec<HexCoord> {
            let mut seen = BTreeSet::new();
            for anchor in std::iter::once(colony).chain(own.iter().map(|(_, c, _)| *c)) {
                for h in anchor.spiral(rules::BUILD_MAX_RANGE) {
                    if taken.contains(&h) {
                        continue;
                    }
                    if titan
                        .tile_at(h)
                        .is_some_and(|t| buildings::allowed_on(kind, t))
                    {
                        seen.insert(h);
                    }
                }
            }
            seen.into_iter().collect()
        };

    let best_titan_site =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, kind: K| -> Option<HexCoord> {
            candidates(own, taken, kind).into_iter().min_by_key(|c| {
                let tile = titan.tile_at(*c);
                let rich = tile.is_some_and(|t| t.deposit.is_some());
                let waste = match kind {
                    K::IceMiner
                    | K::RegolithMine
                    | K::MethaneHarvester
                    | K::TholinRefinery
                    | K::OceanDrill => 0,
                    _ => i32::from(rich),
                };
                (waste, c.distance(colony), *c)
            })
        };

    let mut placed = 0usize;
    let max_titan_builds = params.max_builds;
    let try_place_titan = |plan: &mut Plan<'_>,
                           own: &mut Vec<(K, HexCoord, bool)>,
                           taken: &mut BTreeSet<HexCoord>,
                           placed: &mut usize,
                           kind: K|
     -> Placed {
        let cost = plan.titan_cost_of(kind);
        if !plan.affordable(&cost) {
            return Placed::Wait;
        }
        if let Some(site) = best_titan_site(own, taken, kind) {
            plan.spend(&cost);
            taken.insert(site);
            own.push((kind, site, false));
            plan.orders.push(Order::BuildTitan { kind, coord: site });
            *placed += 1;
            return Placed::Yes;
        }
        // Extend towards a known deposit or unexplored frontier with an Outpost.
        let out_cost = plan.titan_cost_of(K::Outpost);
        let reserve = out_cost.saturating_add(&Stock::ZERO.with(R::Credits, EXPLORE_RESERVE));
        let outpost_cnt = own.iter().filter(|(k, _, _)| *k == K::Outpost).count();
        let outpost_pending = own.iter().any(|(k, _, op)| *k == K::Outpost && !*op);
        if plan.affordable(&reserve) && outpost_cnt < MAX_TITAN_OUTPOSTS && !outpost_pending {
            let all = titan.coords();
            let mut targets: Vec<HexCoord> = all
                .iter()
                .copied()
                .filter(|c| !taken.contains(c))
                .filter(|c| {
                    titan
                        .tile_at(*c)
                        .is_some_and(|t| buildings::allowed_on(kind, t))
                })
                .collect();
            if targets.is_empty() {
                targets = all
                    .iter()
                    .copied()
                    .filter(|c| titan.tile_at(*c).is_none())
                    .collect();
            }
            let own_dist = |t: &HexCoord| {
                std::iter::once(colony)
                    .chain(own.iter().map(|(_, c, _)| *c))
                    .map(|c| c.distance(*t))
                    .min()
                    .unwrap_or(u32::MAX)
            };
            if let Some(target) = targets.into_iter().min_by_key(|t| (own_dist(t), *t)) {
                let now = own_dist(&target);
                if let Some(step) = candidates(own, taken, K::Outpost)
                    .into_iter()
                    .filter(|c| c.distance(target) < now)
                    .min_by_key(|c| (c.distance(target), *c))
                {
                    plan.spend(&out_cost);
                    taken.insert(step);
                    own.push((K::Outpost, step, false));
                    plan.orders.push(Order::BuildTitan {
                        kind: K::Outpost,
                        coord: step,
                    });
                    *placed += 1;
                }
            }
        }
        Placed::Blocked
    };

    let titan_producer_for = |r: R| -> K {
        match r {
            R::Energy => K::CryoTurbine,
            R::Water => K::IceMiner,
            R::Oxygen => K::Electrolyzer,
            R::Hydrocarbons => K::MethaneHarvester,
            _ => K::Greenhouse,
        }
    };

    // 3. Fix projected Titan life-support or Hydrocarbon deficits first.
    let mut guard = 0;
    while placed < max_titan_builds && guard < 6 {
        guard += 1;
        let net = projected_titan_net(&own);
        let worst = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| net.get(*k) < LIFE_MARGIN)
            .or_else(|| (net.get(R::Hydrocarbons) < 0).then_some(R::Hydrocarbons));
        let Some(worst) = worst else {
            break;
        };
        let kind = titan_producer_for(worst);
        if own.iter().filter(|(_, _, op)| !*op).count() >= 4 {
            break;
        }
        match try_place_titan(plan, &mut own, &mut taken, &mut placed, kind) {
            Placed::Yes => {}
            Placed::Wait => return,
            Placed::Blocked => {
                if kind == K::CryoTurbine
                    && try_place_titan(plan, &mut own, &mut taken, &mut placed, K::RtgArray)
                        == Placed::Yes
                {
                    continue;
                }
                break;
            }
        }
    }

    // 4. Phase 3 goal-driven Titan build order: start export + ocean science promptly, then scale.
    let mut titan_order: Vec<(K, usize)> = vec![
        (K::MethaneHarvester, 1),
        (K::CryoTurbine, 1),
        (K::IceMiner, 1),
        (K::Electrolyzer, 1),
        (K::Greenhouse, 1),
        (K::Habitat, 1),
        (K::TholinRefinery, 1),
        (K::TitanSpaceport, 1),
        (K::OceanDrill, 1),
        (K::AeroHub, 1),
    ];
    if params.max_builds >= 2 {
        titan_order.push((K::MethaneHarvester, 2));
        titan_order.push((K::OceanDrill, 2));
        titan_order.push((K::TitanSpaceport, 2));
    }
    if params.max_builds >= 3 {
        titan_order.push((K::AeroHub, 2));
        titan_order.push((K::OceanDrill, 3));
    }

    for (kind, target) in titan_order {
        if placed >= max_titan_builds {
            return;
        }
        if titan_count(&own, kind) >= target {
            continue;
        }
        // Keep Titan life support & Hydrocarbons net non-negative before placing consumers.
        let net_before = projected_titan_net(&own);
        let after = net_before
            .saturating_add(&buildings::output(kind))
            .saturating_add(&buildings::upkeep(kind).scaled_permille(-1000));
        // A consumer that would push Hydrocarbons negative waits for a new harvester, unless the stock
        // covers the deficit for a long while or no harvester site is reachable (then waiting would stall
        // the goal for good, e.g. the OceanDrill with every methane lake in range taken).
        let hc_net = after.get(R::Hydrocarbons);
        if buildings::upkeep(kind).get(R::Hydrocarbons) > 0
            && hc_net < 0
            && plan.budget.get(R::Hydrocarbons) + hc_net * STOCK_COVER_TURNS < 0
            && try_place_titan(plan, &mut own, &mut taken, &mut placed, K::MethaneHarvester)
                != Placed::Blocked
        {
            return;
        }
        if let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| after.get(*k) < 0)
        {
            let fix = titan_producer_for(worst);
            let mut res = try_place_titan(plan, &mut own, &mut taken, &mut placed, fix);
            if res == Placed::Blocked && worst == R::Energy && fix != K::RtgArray {
                res = try_place_titan(plan, &mut own, &mut taken, &mut placed, K::RtgArray);
            }
            if !life_deficit_covered(res, &view.own.titan_life_stock, &after, worst)
                || placed >= max_titan_builds
            {
                return;
            }
        }
        match try_place_titan(plan, &mut own, &mut taken, &mut placed, kind) {
            Placed::Wait => return,
            Placed::Blocked | Placed::Yes => {}
        }
    }
}

/// Upper bound on Europa outposts.
const MAX_EUROPA_OUTPOSTS: usize = 3;

/// Waiting costs fewer turns than bypassing an incoming depot.
fn wait_for_enceladus(plan: &Plan<'_>) -> bool {
    use ad2028_core::data::odyssey::ENCELADUS_BYPASS_TRANSIT_PENALTY;
    if plan.view.own.enceladus_has_depot {
        return false;
    }
    plan.view.satellites.iter().any(|(_, sat)| {
        sat.owner == plan.view.viewer
            && sat.kind == SatelliteKind::EnceladusRefuelDepot
            && sat.arrival_turn.saturating_sub(plan.view.turn) <= ENCELADUS_BYPASS_TRANSIT_PENALTY
    }) || plan.orders.iter().any(|order| {
        matches!(
            order,
            Order::Launch {
                kind: SatelliteKind::EnceladusRefuelDepot,
                ..
            }
        )
    })
}

fn enceladus(plan: &mut Plan<'_>) {
    if plan.view.victory_mode != VictoryMode::SolarOdyssey || !plan.view.own.mars_goals.all_done() {
        return;
    }
    let view = plan.view;
    let has_mars_pad = view.mars.as_ref().is_some_and(|mars| {
        mars.structures
            .iter()
            .any(|s| s.owner == view.viewer && s.operational() && s.kind == K::MarsLaunchpad)
    });
    if !has_mars_pad {
        return;
    }
    let node = OrbitalNode::EnceladusRefuel;
    let craft = [
        SatelliteKind::EnceladusRefuelDepot,
        SatelliteKind::PlumeSpectrometer,
        SatelliteKind::PlumeSkimmer,
    ];
    for kind in craft {
        if view
            .satellites
            .iter()
            .any(|(_, s)| s.kind == kind && s.owner == view.viewer)
        {
            continue;
        }
        let cost = kind.cost().saturating_add(
            &orbit::LAUNCHPAD_COST.scaled_permille(view.own.superpower.launch_cost_permille()),
        );
        if view
            .satellites
            .iter()
            .filter(|(_, s)| s.node == node)
            .count()
            < node.slots() as usize
            && plan.affordable(&cost)
        {
            plan.spend(&cost);
            plan.orders.push(Order::Launch { kind, to: node });
        }
        break;
    }
}

fn pluto(plan: &mut Plan<'_>, params: &AiParams) {
    use ad2028_core::data::odyssey as data;
    use ad2028_core::DepositKind;
    let view = plan.view;
    let id = view.viewer;
    let layer = LayerId::Pluto;
    let Some(surface) = view.outer_surfaces.get(&layer) else {
        if view.victory_mode == VictoryMode::SolarOdyssey
            && !wait_for_enceladus(plan)
            && !view.own.outer_own.contains_key(&layer)
            && view.titan.as_ref().is_some_and(|titan| {
                titan
                    .structures
                    .iter()
                    .any(|s| s.owner == id && s.kind == K::TitanSpaceport && s.operational())
            })
        {
            let cost = view.own.pluto_ship_cost;
            if plan.affordable(&cost) {
                plan.spend(&cost);
                plan.orders.push(Order::LaunchExpedition { target: layer });
            }
        }
        return;
    };
    let Some(own) = view.own.outer_own.get(&layer) else {
        return;
    };
    let Some((_, colony)) = surface.colonies.iter().find(|(owner, _)| *owner == id) else {
        return;
    };
    if own.goal_done[2].is_some() {
        return;
    }
    let operational = |kind| {
        surface
            .structures
            .iter()
            .any(|s| s.owner == id && s.kind == kind && s.operational())
    };
    let in_orbit = |kind| {
        view.satellites
            .iter()
            .any(|(_, s)| s.owner == id && s.kind == kind)
    };
    let telescope_arrived = view.satellites.iter().any(|(_, s)| {
        s.owner == id && s.kind == SatelliteKind::SglPrecursor && s.arrival_turn <= view.turn
    });
    if own.goal_done[..2].iter().all(Option::is_some)
        && operational(K::InterstellarDrydock)
        && telescope_arrived
    {
        plan.orders.push(Order::LaunchInterstellarExpedition);
        return;
    }
    let mut occupied: BTreeSet<_> = surface
        .structures
        .iter()
        .map(|s| s.coord)
        .chain(surface.colonies.iter().map(|(_, coord)| *coord))
        .collect();
    let mut priorities = vec![
        (K::CryoCalderaTap, 1),
        (K::Electrolyzer, 1),
        (K::Greenhouse, 1),
        (K::RtgArray, 2),
        (K::IceMiner, 1),
        (K::GlacierExtractor, 1),
        (K::TholinRefinery, 1),
        (K::KuiperBeacon, 1),
    ];
    if own.goal_done[1].is_some() {
        priorities.insert(0, (K::InterstellarDrydock, 1));
    }
    for (kind, target) in priorities {
        if plan.builds >= params.max_builds {
            break;
        }
        let structures = &surface.structures;
        if structures
            .iter()
            .filter(|s| s.owner == id && s.kind == kind)
            .count()
            >= target
        {
            continue;
        }
        let cost = plan.cost_of(kind).scaled_permille(own.cost_permille);
        if !plan.affordable(&cost) {
            continue;
        }
        let reserve_deposits = matches!(
            kind,
            K::Electrolyzer
                | K::Greenhouse
                | K::RtgArray
                | K::KuiperBeacon
                | K::InterstellarDrydock
        );
        let anchors: Vec<_> = std::iter::once(*colony)
            .chain(structures.iter().filter(|s| s.owner == id).map(|s| s.coord))
            .collect();
        let site = surface
            .coords()
            .into_iter()
            .filter(|coord| !occupied.contains(coord) && surface.is_visible(*coord))
            .filter(|coord| {
                anchors
                    .iter()
                    .any(|anchor| anchor.distance(*coord) <= rules::BUILD_MAX_RANGE)
            })
            .filter_map(|coord| {
                surface
                    .tile_at(coord)
                    .filter(|tile| buildings::allowed_on(kind, tile))
                    .map(|tile| (coord, tile))
            })
            .min_by_key(|(coord, tile)| {
                let critical = tile.deposit.is_some_and(|deposit| {
                    matches!(
                        deposit.kind,
                        DepositKind::WaterIce
                            | DepositKind::CryoCaldera
                            | DepositKind::NitrogenIce
                            | DepositKind::DeepTholin
                    )
                });
                (
                    reserve_deposits && critical,
                    reserve_deposits && tile.deposit.is_some(),
                    colony.distance(*coord),
                    *coord,
                )
            })
            .map(|(coord, _)| coord);
        if let Some(coord) = site {
            occupied.insert(coord);
            plan.spend(&cost);
            plan.builds += 1;
            plan.orders.push(Order::BuildSurface { layer, kind, coord });
        }
    }
    let craft = if own.goal_done[1].is_some() {
        SatelliteKind::SglPrecursor
    } else {
        SatelliteKind::CharonOpticalRelay
    };
    if operational(K::KuiperBeacon) && !in_orbit(craft) {
        let node = OrbitalNode::CharonL1;
        let cost = craft.cost().saturating_add(
            &data::PLUTO_ORBIT_LAUNCH_COST
                .scaled_permille(view.own.superpower.launch_cost_permille()),
        );
        if view
            .satellites
            .iter()
            .filter(|(_, s)| s.node == node)
            .count()
            < node.slots() as usize
            && plan.affordable(&cost)
        {
            plan.spend(&cost);
            plan.orders.push(Order::Launch {
                kind: craft,
                to: node,
            });
        }
    }
    let needs_supply = rules::LIFE_SUPPORT.into_iter().any(|k| {
        own.last_net.get(k) < 0
            && own.life_stock.get(k) + own.last_net.get(k) * i64::from(own.supply_delay + 2) < 0
    });
    if params.emergency_cargo
        && needs_supply
        && own.supply_due.is_empty()
        && plan.affordable(&own.supply_cost)
    {
        plan.spend(&own.supply_cost);
        plan.orders.push(Order::SendSupply { target: layer });
    }
}

/// Europa strategy: stage from Ceres `BeltDrydock` in `SolarOdyssey`, shield life support against
/// `RadiationStorm`, tap `LineaeCrack` & `PlumeVent` deposits, and unlock Astrobiology Pillar 2.
fn europa(plan: &mut Plan<'_>, params: &AiParams) {
    let view = plan.view;
    let me = view.viewer;
    let europa_own = view.own.outer_own.get(&LayerId::Europa);

    // 1. Launch expedition to Europa in Solar Odyssey once Phase 2 and Ceres stepping stone are ready.
    let has_mars_pad = view.mars.as_ref().is_some_and(|m| {
        m.structures
            .iter()
            .any(|s| s.owner == me && s.kind == K::MarsLaunchpad && s.operational())
    });
    let has_ceres_dock = view.outer_surfaces.get(&LayerId::Ceres).is_some_and(|s| {
        s.structures
            .iter()
            .any(|st| st.owner == me && st.kind == K::BeltDrydock && st.operational())
    });
    let phase_ok = matches!(
        view.own.phase,
        PlayerPhase::Phase2Complete | PlayerPhase::Phase3 | PlayerPhase::Phase3Complete
    );
    if view.victory_mode == VictoryMode::SolarOdyssey
        && phase_ok
        && europa_own.map_or(true, |o| o.arrival.is_none())
        && has_ceres_dock
    {
        let ship_cost = europa_own.map_or(rules::EUROPA_SHIP_COST, |o| o.ship_cost);
        if plan.affordable(&ship_cost) {
            plan.spend(&ship_cost);
            plan.orders.push(Order::LaunchExpedition {
                target: LayerId::Europa,
            });
            return;
        }
    }

    let Some(europa) = view.outer_surfaces.get(&LayerId::Europa) else {
        return;
    };
    let Some(europa_own) = europa_own else {
        return;
    };
    let Some(colony) = europa
        .colonies
        .iter()
        .find(|(p, _)| *p == me)
        .map(|(_, c)| *c)
    else {
        return;
    };

    // 2. Emergency Europa supply pod if local life support runs low before foothold completes.
    let lunar_launchers = plan.operational(K::MassDriver) + plan.operational(K::Launchpad);
    let can_supply = has_ceres_dock || has_mars_pad || lunar_launchers > 0;
    if params.emergency_cargo
        && europa_own.supply_due.is_empty()
        && can_supply
        && europa_own
            .goal_done
            .get(EuropaGoalId::ShieldedSubIceColony as usize)
            .map_or(true, Option::is_none)
    {
        let horizon = i64::from(europa_own.supply_delay.saturating_add(4));
        let europa_low = rules::LIFE_SUPPORT.iter().any(|k| {
            let net = europa_own.last_net.get(*k);
            net < 0 && europa_own.life_stock.get(*k) + net * horizon < 0
        });
        let supply_cost = europa_own.supply_cost;
        if europa_low
            && plan.affordable(&supply_cost.saturating_add(&Stock::ZERO.with(R::Credits, 60)))
        {
            plan.spend(&supply_cost);
            plan.orders.push(Order::SendSupply {
                target: LayerId::Europa,
            });
        }
    }

    let mut taken: BTreeSet<HexCoord> = europa
        .structures
        .iter()
        .map(|s| s.coord)
        .chain(europa.colonies.iter().map(|(_, c)| *c))
        .collect();
    let mut own: Vec<(K, HexCoord, bool)> = europa
        .structures
        .iter()
        .filter(|s| s.owner == me)
        .map(|s| (s.kind, s.coord, s.operational()))
        .collect();

    let europa_count = |own: &[(K, HexCoord, bool)], k: K| -> usize {
        own.iter().filter(|(kind, _, _)| *kind == k).count()
    };

    let has_relay = view.satellites.iter().any(|(_, s)| {
        s.owner == me
            && s.kind == SatelliteKind::JovianRelay
            && s.node == OrbitalNode::JovianFlyby
            && s.arrival_turn <= view.turn
    });
    let has_radiotrophic = view
        .own
        .astrobiology
        .has_tech(InterstellarTech::RadiotrophicShielding);
    let upkeep_pm = if params.max_builds >= 2 {
        EuropaCycle::RadiationStorm.upkeep_permille(has_relay, has_radiotrophic)
    } else {
        EuropaCycle::QuietTide.upkeep_permille(has_relay, has_radiotrophic)
    };
    let has_bio_regen = view
        .own
        .astrobiology
        .has_tech(InterstellarTech::BioRegenEcology);
    let scale_bio = |raw: Stock| -> Stock {
        if has_bio_regen {
            raw.with(
                R::Food,
                raw.get(R::Food) * rules::BIO_REGEN_UPKEEP_PERMILLE / 1000,
            )
            .with(
                R::Water,
                raw.get(R::Water) * rules::BIO_REGEN_UPKEEP_PERMILLE / 1000,
            )
        } else {
            raw
        }
    };
    let reserved_he3 = view.mars.as_ref().map_or(0, |m| {
        m.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::Reactor && s.operational())
            .count() as i64
            * rules::REACTOR_HE3_UPKEEP
    }) + view.titan.as_ref().map_or(0, |t| {
        t.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::Reactor && s.operational())
            .count() as i64
            * rules::REACTOR_HE3_UPKEEP
    }) + view.outer_surfaces.get(&LayerId::Ceres).map_or(0, |c| {
        c.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::Reactor && s.operational())
            .count() as i64
            * rules::REACTOR_HE3_UPKEEP
    });

    let projected_europa_net = |own: &[(K, HexCoord, bool)]| -> Stock {
        let up_col = scale_bio(rules::EUROPA_COLONY_UPKEEP);
        let up_col = up_col.with(R::Energy, up_col.get(R::Energy) * upkeep_pm / 1000);
        let mut net = rules::EUROPA_COLONY_OUTPUT.saturating_add(&up_col.scaled_permille(-1000));
        let mut he3_left = view.own.stock.get(R::Helium3).saturating_sub(reserved_he3);
        for (kind, _, _) in own {
            if *kind == K::Reactor {
                if he3_left < rules::REACTOR_HE3_UPKEEP {
                    continue;
                }
                he3_left -= rules::REACTOR_HE3_UPKEEP;
            }
            let mut out = buildings::output(*kind);
            if *kind == K::RadiolysisCollector {
                out = out.scaled_permille(view.own.superpower.europa_radiolysis_permille());
            }
            net = net.saturating_add(&out);
            let up_raw = scale_bio(buildings::upkeep(*kind));
            let up = if *kind == K::IceVaultHabitat {
                up_raw
            } else {
                up_raw.with(R::Energy, up_raw.get(R::Energy) * upkeep_pm / 1000)
            };
            net = net.saturating_add(&up.scaled_permille(-1000));
        }
        net
    };

    let candidates =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, kind: K| -> Vec<HexCoord> {
            let mut seen = BTreeSet::new();
            for anchor in std::iter::once(colony).chain(own.iter().map(|(_, c, _)| *c)) {
                for h in anchor.spiral(rules::BUILD_MAX_RANGE) {
                    if taken.contains(&h) {
                        continue;
                    }
                    if europa
                        .tile_at(h)
                        .is_some_and(|t| buildings::allowed_on(kind, t))
                    {
                        seen.insert(h);
                    }
                }
            }
            seen.into_iter().collect()
        };

    let best_europa_site =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, kind: K| -> Option<HexCoord> {
            candidates(own, taken, kind).into_iter().min_by_key(|c| {
                let tile = europa.tile_at(*c);
                let rich = tile.is_some_and(|t| t.deposit.is_some());
                let waste = match kind {
                    K::IceMiner | K::RegolithMine | K::TidalHarness | K::CryobotDock => 0,
                    _ => i32::from(rich),
                };
                (waste, c.distance(colony), *c)
            })
        };

    let mut placed = 0usize;
    let max_europa_builds = params.max_builds;
    let try_place_europa = |plan: &mut Plan<'_>,
                            own: &mut Vec<(K, HexCoord, bool)>,
                            taken: &mut BTreeSet<HexCoord>,
                            placed: &mut usize,
                            kind: K|
     -> Placed {
        let cost = plan.europa_cost_of(kind);
        if !plan.affordable(&cost) {
            return Placed::Wait;
        }
        if let Some(site) = best_europa_site(own, taken, kind) {
            plan.spend(&cost);
            taken.insert(site);
            own.push((kind, site, false));
            plan.orders.push(Order::BuildSurface {
                layer: LayerId::Europa,
                kind,
                coord: site,
            });
            *placed += 1;
            return Placed::Yes;
        }
        let out_cost = plan.europa_cost_of(K::Outpost);
        let reserve = out_cost.saturating_add(&Stock::ZERO.with(R::Credits, EXPLORE_RESERVE));
        let outpost_cnt = own.iter().filter(|(k, _, _)| *k == K::Outpost).count();
        let outpost_pending = own.iter().any(|(k, _, op)| *k == K::Outpost && !*op);
        if plan.affordable(&reserve) && outpost_cnt < MAX_EUROPA_OUTPOSTS && !outpost_pending {
            let all = europa.coords();
            let mut targets: Vec<HexCoord> = all
                .iter()
                .copied()
                .filter(|c| !taken.contains(c))
                .filter(|c| {
                    europa
                        .tile_at(*c)
                        .is_some_and(|t| buildings::allowed_on(kind, t))
                })
                .collect();
            if targets.is_empty() {
                targets = all
                    .iter()
                    .copied()
                    .filter(|c| europa.tile_at(*c).is_none())
                    .collect();
            }
            let own_dist = |t: &HexCoord| {
                std::iter::once(colony)
                    .chain(own.iter().map(|(_, c, _)| *c))
                    .map(|c| c.distance(*t))
                    .min()
                    .unwrap_or(u32::MAX)
            };
            if let Some(target) = targets.into_iter().min_by_key(|t| (own_dist(t), *t)) {
                let now = own_dist(&target);
                if let Some(step) = candidates(own, taken, K::Outpost)
                    .into_iter()
                    .filter(|c| c.distance(target) < now)
                    .min_by_key(|c| (c.distance(target), *c))
                {
                    plan.spend(&out_cost);
                    taken.insert(step);
                    own.push((K::Outpost, step, false));
                    plan.orders.push(Order::BuildSurface {
                        layer: LayerId::Europa,
                        kind: K::Outpost,
                        coord: step,
                    });
                    *placed += 1;
                }
            }
        }
        Placed::Blocked
    };

    let europa_producer_for =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, r: R| -> K {
            match r {
                R::Energy => {
                    if !candidates(own, taken, K::TidalHarness).is_empty() {
                        K::TidalHarness
                    } else {
                        K::RtgArray
                    }
                }
                R::Water => {
                    if !candidates(own, taken, K::IceMiner).is_empty() {
                        K::IceMiner
                    } else {
                        K::CryobotDock
                    }
                }
                R::Oxygen => K::RadiolysisCollector,
                _ => K::Greenhouse,
            }
        };

    // 3. Fix projected Europa life-support deficits first.
    let mut guard = 0;
    while placed < max_europa_builds && guard < 6 {
        guard += 1;
        let net = projected_europa_net(&own);
        let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| net.get(*k) < LIFE_MARGIN)
        else {
            break;
        };
        let kind = europa_producer_for(&own, &taken, worst);
        if own.iter().filter(|(_, _, op)| !*op).count() >= 4 {
            break;
        }
        match try_place_europa(plan, &mut own, &mut taken, &mut placed, kind) {
            Placed::Yes => {}
            Placed::Wait => return,
            Placed::Blocked => {
                if kind == K::TidalHarness
                    && try_place_europa(plan, &mut own, &mut taken, &mut placed, K::RtgArray)
                        == Placed::Yes
                {
                    continue;
                }
                if kind == K::IceMiner
                    && try_place_europa(plan, &mut own, &mut taken, &mut placed, K::CryobotDock)
                        == Placed::Yes
                {
                    continue;
                }
                break;
            }
        }
    }

    // 4. Europa goal-driven build order: TidalHarness + Radiolysis + IceVault + Cryobot/AstroBioLab + Pad.
    let mut europa_order: Vec<(K, usize)> = vec![
        (K::TidalHarness, 1),
        (K::RadiolysisCollector, 1),
        (K::IceMiner, 1),
        (K::Greenhouse, 1),
        (K::IceVaultHabitat, 1),
        (K::RtgArray, 1),
        (K::JovianLaunchpad, 1),
        (K::CryobotDock, 1),
        (K::AstroBioLab, 1),
        (K::RegolithMine, 1),
    ];
    if params.max_builds >= 2 {
        europa_order.push((K::RtgArray, 2));
        europa_order.push((K::CryobotDock, 2));
        europa_order.push((K::AstroBioLab, 2));
        europa_order.push((K::JovianLaunchpad, 2));
    }
    if params.max_builds >= 3 {
        europa_order.push((K::AstroBioLab, 3));
    }

    for (kind, target) in europa_order {
        if placed >= max_europa_builds {
            return;
        }
        if europa_count(&own, kind) >= target {
            continue;
        }
        let after = projected_europa_net(&own)
            .saturating_add(&buildings::output(kind))
            .saturating_add(&scale_bio(buildings::upkeep(kind)).scaled_permille(-1000));
        if let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| after.get(*k) < 0)
        {
            let fix = europa_producer_for(&own, &taken, worst);
            let mut res = try_place_europa(plan, &mut own, &mut taken, &mut placed, fix);
            if res == Placed::Blocked && worst == R::Energy && fix != K::RtgArray {
                res = try_place_europa(plan, &mut own, &mut taken, &mut placed, K::RtgArray);
            }
            if !life_deficit_covered(res, &europa_own.life_stock, &after, worst)
                || placed >= max_europa_builds
            {
                return;
            }
        }
        match try_place_europa(plan, &mut own, &mut taken, &mut placed, kind) {
            Placed::Wait => return,
            Placed::Blocked | Placed::Yes => {}
        }
    }
}

/// Ceres strategy: launch expedition (in `SolarOdyssey`), maintain isolated Main Belt life support,
/// tap `BrineFacula` & `OrganicClay` deposits, and pursue all 3 Ceres goals + Astrobiology Pillar 1.
fn ceres(plan: &mut Plan<'_>, params: &AiParams) {
    let view = plan.view;
    if view.victory_mode == VictoryMode::EuropaScenario {
        return;
    }
    let me = view.viewer;
    let ceres_own = view.own.outer_own.get(&LayerId::Ceres);

    // 1. Launch expedition to Ceres in Solar Odyssey once Mars foothold/Phase 2 is complete.
    let has_mars_pad = view.mars.as_ref().is_some_and(|m| {
        m.structures
            .iter()
            .any(|s| s.owner == me && s.kind == K::MarsLaunchpad && s.operational())
    });
    if view.victory_mode == VictoryMode::SolarOdyssey
        && view.own.phase == PlayerPhase::Phase2Complete
        && ceres_own.map_or(true, |o| o.arrival.is_none())
        && has_mars_pad
    {
        let ship_cost = ceres_own.map_or_else(
            || rules::CERES_SHIP_COST.scaled_permille(view.own.superpower.launch_cost_permille()),
            |o| o.ship_cost,
        );
        if plan.affordable(&ship_cost) {
            plan.spend(&ship_cost);
            plan.orders.push(Order::LaunchExpedition {
                target: LayerId::Ceres,
            });
            return;
        }
    }

    let Some(ceres) = view.outer_surfaces.get(&LayerId::Ceres) else {
        return;
    };
    let Some(ceres_own) = ceres_own else {
        return;
    };
    let Some(colony) = ceres
        .colonies
        .iter()
        .find(|(p, _)| *p == me)
        .map(|(_, c)| *c)
    else {
        return;
    };

    // 2. Emergency Ceres supply pod if Ceres life support is running low before foothold completes.
    let lunar_launchers = plan.operational(K::MassDriver) + plan.operational(K::Launchpad);
    let can_supply = has_mars_pad || lunar_launchers > 0;
    if params.emergency_cargo
        && ceres_own.supply_due.is_empty()
        && can_supply
        && ceres_own
            .goal_done
            .get(CeresGoalId::CeresFoothold as usize)
            .map_or(true, Option::is_none)
    {
        let horizon = i64::from(ceres_own.supply_delay.saturating_add(4));
        let ceres_low = rules::LIFE_SUPPORT.iter().any(|k| {
            let net = ceres_own.last_net.get(*k);
            net < 0 && ceres_own.life_stock.get(*k) + net * horizon < 0
        });
        let supply_cost = ceres_own.supply_cost;
        if ceres_low
            && plan.affordable(&supply_cost.saturating_add(&Stock::ZERO.with(R::Credits, 60)))
        {
            plan.spend(&supply_cost);
            plan.orders.push(Order::SendSupply {
                target: LayerId::Ceres,
            });
        }
    }

    let mut taken: BTreeSet<HexCoord> = ceres
        .structures
        .iter()
        .map(|s| s.coord)
        .chain(ceres.colonies.iter().map(|(_, c)| *c))
        .collect();
    let mut own: Vec<(K, HexCoord, bool)> = ceres
        .structures
        .iter()
        .filter(|s| s.owner == me)
        .map(|s| (s.kind, s.coord, s.operational()))
        .collect();

    let ceres_count = |own: &[(K, HexCoord, bool)], k: K| -> usize {
        own.iter().filter(|(kind, _, _)| *kind == k).count()
    };

    let has_beacon = view.satellites.iter().any(|(_, s)| {
        s.owner == me
            && s.kind == SatelliteKind::BeltBeacon
            && s.node == OrbitalNode::CeresOrbit
            && s.arrival_turn <= view.turn
    });
    let upkeep_pm = if params.max_builds >= 2 {
        CeresHazard::BeltDebrisShower.upkeep_permille(has_beacon)
    } else {
        CeresHazard::Calm.upkeep_permille(has_beacon)
    };
    let has_bio_regen = view
        .own
        .astrobiology
        .has_tech(InterstellarTech::BioRegenEcology);
    let scale_bio = |raw: Stock| -> Stock {
        if has_bio_regen {
            raw.with(
                R::Food,
                raw.get(R::Food) * rules::BIO_REGEN_UPKEEP_PERMILLE / 1000,
            )
            .with(
                R::Water,
                raw.get(R::Water) * rules::BIO_REGEN_UPKEEP_PERMILLE / 1000,
            )
        } else {
            raw
        }
    };
    let reserved_he3 = view.mars.as_ref().map_or(0, |m| {
        m.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::Reactor && s.operational())
            .count() as i64
            * rules::REACTOR_HE3_UPKEEP
    }) + view.titan.as_ref().map_or(0, |t| {
        t.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::Reactor && s.operational())
            .count() as i64
            * rules::REACTOR_HE3_UPKEEP
    });

    let projected_ceres_net = |own: &[(K, HexCoord, bool)]| -> Stock {
        let up_col = scale_bio(rules::CERES_COLONY_UPKEEP);
        let up_col = up_col.with(R::Energy, up_col.get(R::Energy) * upkeep_pm / 1000);
        let mut net = rules::CERES_COLONY_OUTPUT.saturating_add(&up_col.scaled_permille(-1000));
        let mut he3_left = view.own.stock.get(R::Helium3).saturating_sub(reserved_he3);
        for (kind, _, _) in own {
            if *kind == K::Reactor {
                if he3_left < rules::REACTOR_HE3_UPKEEP {
                    continue;
                }
                he3_left -= rules::REACTOR_HE3_UPKEEP;
            }
            let mut out = buildings::output(*kind);
            match *kind {
                K::SolarArray => {
                    out = out.scaled_permille(200 * view.own.superpower.solar_permille() / 1000);
                }
                K::SolarConcentrator => {
                    out = out.scaled_permille(view.own.superpower.solar_permille());
                }
                _ => {}
            }
            net = net.saturating_add(&out);
            let up_raw = scale_bio(buildings::upkeep(*kind));
            let up = up_raw.with(R::Energy, up_raw.get(R::Energy) * upkeep_pm / 1000);
            net = net.saturating_add(&up.scaled_permille(-1000));
        }
        net
    };

    let candidates =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, kind: K| -> Vec<HexCoord> {
            let mut seen = BTreeSet::new();
            for anchor in std::iter::once(colony).chain(own.iter().map(|(_, c, _)| *c)) {
                for h in anchor.spiral(rules::BUILD_MAX_RANGE) {
                    if taken.contains(&h) {
                        continue;
                    }
                    if ceres
                        .tile_at(h)
                        .is_some_and(|t| buildings::allowed_on(kind, t))
                    {
                        seen.insert(h);
                    }
                }
            }
            seen.into_iter().collect()
        };

    let best_ceres_site =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, kind: K| -> Option<HexCoord> {
            candidates(own, taken, kind).into_iter().min_by_key(|c| {
                let tile = ceres.tile_at(*c);
                let rich = tile.is_some_and(|t| t.deposit.is_some());
                let waste = match kind {
                    K::IceMiner | K::RegolithMine | K::BrineExtractor | K::OrganicClayLab => 0,
                    _ => i32::from(rich),
                };
                (waste, c.distance(colony), *c)
            })
        };

    let mut placed = 0usize;
    let max_ceres_builds = params.max_builds;
    let try_place_ceres = |plan: &mut Plan<'_>,
                           own: &mut Vec<(K, HexCoord, bool)>,
                           taken: &mut BTreeSet<HexCoord>,
                           placed: &mut usize,
                           kind: K|
     -> Placed {
        let cost = plan.ceres_cost_of(kind);
        if !plan.affordable(&cost) {
            return Placed::Wait;
        }
        if let Some(site) = best_ceres_site(own, taken, kind) {
            plan.spend(&cost);
            taken.insert(site);
            own.push((kind, site, false));
            plan.orders.push(Order::BuildSurface {
                layer: LayerId::Ceres,
                kind,
                coord: site,
            });
            *placed += 1;
            return Placed::Yes;
        }
        // Extend towards a known deposit or unexplored frontier with an Outpost.
        let out_cost = plan.ceres_cost_of(K::Outpost);
        let reserve = out_cost.saturating_add(&Stock::ZERO.with(R::Credits, EXPLORE_RESERVE));
        let outpost_cnt = own.iter().filter(|(k, _, _)| *k == K::Outpost).count();
        let outpost_pending = own.iter().any(|(k, _, op)| *k == K::Outpost && !*op);
        if plan.affordable(&reserve) && outpost_cnt < MAX_CERES_OUTPOSTS && !outpost_pending {
            let all = ceres.coords();
            let mut targets: Vec<HexCoord> = all
                .iter()
                .copied()
                .filter(|c| !taken.contains(c))
                .filter(|c| {
                    ceres
                        .tile_at(*c)
                        .is_some_and(|t| buildings::allowed_on(kind, t))
                })
                .collect();
            if targets.is_empty() {
                targets = all
                    .iter()
                    .copied()
                    .filter(|c| ceres.tile_at(*c).is_none())
                    .collect();
            }
            let own_dist = |t: &HexCoord| {
                std::iter::once(colony)
                    .chain(own.iter().map(|(_, c, _)| *c))
                    .map(|c| c.distance(*t))
                    .min()
                    .unwrap_or(u32::MAX)
            };
            if let Some(target) = targets.into_iter().min_by_key(|t| (own_dist(t), *t)) {
                let now = own_dist(&target);
                if let Some(step) = candidates(own, taken, K::Outpost)
                    .into_iter()
                    .filter(|c| c.distance(target) < now)
                    .min_by_key(|c| (c.distance(target), *c))
                {
                    plan.spend(&out_cost);
                    taken.insert(step);
                    own.push((K::Outpost, step, false));
                    plan.orders.push(Order::BuildSurface {
                        layer: LayerId::Ceres,
                        kind: K::Outpost,
                        coord: step,
                    });
                    *placed += 1;
                }
            }
        }
        Placed::Blocked
    };

    let ceres_producer_for = |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, r: R| -> K {
        match r {
            R::Energy => K::SolarConcentrator,
            R::Water => {
                if !candidates(own, taken, K::BrineExtractor).is_empty() {
                    K::BrineExtractor
                } else {
                    K::IceMiner
                }
            }
            R::Oxygen => K::Electrolyzer,
            _ => K::Greenhouse,
        }
    };

    // 3. Fix projected Ceres life-support deficits first.
    let mut guard = 0;
    while placed < max_ceres_builds && guard < 6 {
        guard += 1;
        let net = projected_ceres_net(&own);
        let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| net.get(*k) < LIFE_MARGIN)
        else {
            break;
        };
        let kind = ceres_producer_for(&own, &taken, worst);
        if own.iter().filter(|(_, _, op)| !*op).count() >= 4 {
            break;
        }
        match try_place_ceres(plan, &mut own, &mut taken, &mut placed, kind) {
            Placed::Yes => {}
            Placed::Wait => return,
            Placed::Blocked => {
                if kind == K::BrineExtractor
                    && try_place_ceres(plan, &mut own, &mut taken, &mut placed, K::IceMiner)
                        == Placed::Yes
                {
                    continue;
                }
                if kind == K::SolarConcentrator
                    && try_place_ceres(plan, &mut own, &mut taken, &mut placed, K::RtgArray)
                        == Placed::Yes
                {
                    continue;
                }
                break;
            }
        }
    }

    // 4. Ceres goal-driven build order: establish brine + clay + drydock + footholds promptly.
    let mut ceres_order: Vec<(K, usize)> = vec![
        (K::SolarConcentrator, 1),
        (K::BrineExtractor, 1),
        (K::IceMiner, 1),
        (K::Electrolyzer, 1),
        (K::Greenhouse, 1),
        (K::Habitat, 1),
        (K::SolarConcentrator, 2),
        (K::OrganicClayLab, 1),
        (K::BeltDrydock, 1),
        (K::RegolithMine, 1),
    ];
    if params.max_builds >= 2 {
        ceres_order.push((K::RtgArray, 1));
        ceres_order.push((K::BrineExtractor, 2));
        ceres_order.push((K::OrganicClayLab, 2));
        ceres_order.push((K::BeltDrydock, 2));
    }
    if params.max_builds >= 3 {
        ceres_order.push((K::OrganicClayLab, 3));
    }

    for (kind, target) in ceres_order {
        if placed >= max_ceres_builds {
            return;
        }
        if ceres_count(&own, kind) >= target {
            continue;
        }
        let after = projected_ceres_net(&own)
            .saturating_add(&buildings::output(kind))
            .saturating_add(&scale_bio(buildings::upkeep(kind)).scaled_permille(-1000));
        if let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| after.get(*k) < 0)
        {
            let fix = ceres_producer_for(&own, &taken, worst);
            let mut res = try_place_ceres(plan, &mut own, &mut taken, &mut placed, fix);
            if res == Placed::Blocked && worst == R::Energy && fix != K::RtgArray {
                res = try_place_ceres(plan, &mut own, &mut taken, &mut placed, K::RtgArray);
            }
            if !life_deficit_covered(res, &ceres_own.life_stock, &after, worst)
                || placed >= max_ceres_builds
            {
                return;
            }
        }
        match try_place_ceres(plan, &mut own, &mut taken, &mut placed, kind) {
            Placed::Wait => return,
            Placed::Blocked | Placed::Yes => {}
        }
    }
}

/// Phase 2 Mars strategy: launch colony ship (for Pioneers AND catch-up!), survive dust storms,
/// build local life support, and pursue all 3 Phase 2 goals.
fn mars(plan: &mut Plan<'_>, params: &AiParams) {
    let view = plan.view;
    if matches!(
        view.victory_mode,
        VictoryMode::CeresScenario | VictoryMode::EuropaScenario
    ) {
        return;
    }
    let me = view.viewer;

    // 1. Launch colony ship for any Phase1Complete seat (catch-up unlocked).
    if view.own.phase == PlayerPhase::Phase1Complete
        && view.own.mars_arrival.is_none()
        && plan.operational(K::Shipyard) > 0
        && plan.affordable(&view.own.mars_ship_cost)
    {
        plan.spend(&view.own.mars_ship_cost);
        plan.orders.push(Order::LaunchColonyShip);
        return;
    }

    let Some(mars) = view.mars.as_ref() else {
        return;
    };
    let Some(colony) = mars
        .colonies
        .iter()
        .find(|(p, _)| *p == me)
        .map(|(_, c)| *c)
    else {
        return;
    };

    // 2. Emergency Mars supply pod if Mars life support is running dry and lunar launchers exist.
    let launchers = plan.operational(K::MassDriver) + plan.operational(K::Launchpad);
    if params.emergency_cargo
        && view.own.mars_supply_due.is_empty()
        && launchers > 0
        && !view
            .own
            .mars_goals
            .is_done(ad2028_core::MarsGoalId::Foothold)
    {
        let mars_low = rules::LIFE_SUPPORT.iter().any(|k| {
            let net = view.own.mars_last_net.get(*k);
            net < 0 && view.own.mars_life_stock.get(*k) + net * 5 < 0
        });
        let supply_cost = rules::MARS_SUPPLY_COST
            .scaled_permille(view.own.superpower.mars_supply_cost_permille());
        if mars_low
            && plan.affordable(&supply_cost.saturating_add(&Stock::ZERO.with(R::Credits, 60)))
        {
            plan.spend(&supply_cost);
            plan.orders.push(Order::SendMarsSupply);
        }
    }

    let mut taken: BTreeSet<HexCoord> = mars
        .structures
        .iter()
        .map(|s| s.coord)
        .chain(mars.colonies.iter().map(|(_, c)| *c))
        .collect();
    let mut own: Vec<(K, HexCoord, bool)> = mars
        .structures
        .iter()
        .filter(|s| s.owner == me)
        .map(|s| (s.kind, s.coord, s.operational()))
        .collect();

    let mars_count = |own: &[(K, HexCoord, bool)], k: K| -> usize {
        own.iter().filter(|(kind, _, _)| *kind == k).count()
    };

    // Projected Mars life-support balance; normal/hard plan solar output conservatively for dust storms.
    let solar_estimate_pm = if params.max_builds >= 2 {
        DustLevel::Regional.solar_permille()
    } else {
        DustLevel::Clear.solar_permille()
    };
    let projected_mars_net = |own: &[(K, HexCoord, bool)]| -> Stock {
        let mut net = rules::MARS_COLONY_OUTPUT
            .saturating_add(&rules::MARS_COLONY_UPKEEP.scaled_permille(-1000));
        let mut he3_budget = view.own.stock.get(R::Helium3);
        for (kind, _, _) in own {
            if *kind == K::Reactor {
                if he3_budget < rules::REACTOR_HE3_UPKEEP {
                    continue;
                }
                he3_budget -= rules::REACTOR_HE3_UPKEEP;
            }
            let mut out = buildings::output(*kind);
            if *kind == K::SolarArray {
                out = out.scaled_permille(
                    view.own.superpower.solar_permille() * solar_estimate_pm / 1000,
                );
            } else if *kind == K::MoxiePlant {
                out = out.scaled_permille(view.own.superpower.mars_atmo_permille());
            } else if matches!(*kind, K::GeothermalPlant | K::Reactor | K::SabatierPlant) {
                out = out.scaled_permille(view.own.superpower.mars_propellant_permille());
            }
            net = net.saturating_add(&out);
            net = net.saturating_add(&buildings::upkeep(*kind).scaled_permille(-1000));
        }
        net
    };

    let candidates =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, kind: K| -> Vec<HexCoord> {
            let mut seen = BTreeSet::new();
            for anchor in std::iter::once(colony).chain(own.iter().map(|(_, c, _)| *c)) {
                for h in anchor.spiral(rules::BUILD_MAX_RANGE) {
                    if taken.contains(&h) {
                        continue;
                    }
                    if mars
                        .tile_at(h)
                        .is_some_and(|t| buildings::allowed_on(kind, t))
                    {
                        seen.insert(h);
                    }
                }
            }
            seen.into_iter().collect()
        };

    let best_mars_site =
        |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, kind: K| -> Option<HexCoord> {
            candidates(own, taken, kind).into_iter().min_by_key(|c| {
                let tile = mars.tile_at(*c);
                let rich = tile.is_some_and(|t| t.deposit.is_some());
                let waste = match kind {
                    K::IceMiner | K::RegolithMine | K::GeothermalPlant => 0,
                    _ => i32::from(rich),
                };
                (waste, c.distance(colony), *c)
            })
        };

    let mut placed = 0usize;
    let max_mars_builds = params.max_builds;
    let try_place_mars = |plan: &mut Plan<'_>,
                          own: &mut Vec<(K, HexCoord, bool)>,
                          taken: &mut BTreeSet<HexCoord>,
                          placed: &mut usize,
                          kind: K|
     -> Placed {
        let cost = plan.mars_cost_of(kind);
        if !plan.affordable(&cost) {
            return Placed::Wait;
        }
        if let Some(site) = best_mars_site(own, taken, kind) {
            plan.spend(&cost);
            taken.insert(site);
            own.push((kind, site, false));
            plan.orders.push(Order::BuildMars { kind, coord: site });
            *placed += 1;
            return Placed::Yes;
        }
        // Extend towards a known deposit (or unseen Mars hex) with an Outpost.
        let out_cost = plan.mars_cost_of(K::Outpost);
        let reserve = out_cost.saturating_add(&Stock::ZERO.with(R::Credits, EXPLORE_RESERVE));
        let outpost_cnt = own.iter().filter(|(k, _, _)| *k == K::Outpost).count();
        let outpost_pending = own.iter().any(|(k, _, op)| *k == K::Outpost && !*op);
        if plan.affordable(&reserve) && outpost_cnt < MAX_MARS_OUTPOSTS && !outpost_pending {
            let all = mars.coords();
            let mut targets: Vec<HexCoord> = all
                .iter()
                .copied()
                .filter(|c| !taken.contains(c))
                .filter(|c| {
                    mars.tile_at(*c)
                        .is_some_and(|t| buildings::allowed_on(kind, t))
                })
                .collect();
            if targets.is_empty() {
                targets = all
                    .iter()
                    .copied()
                    .filter(|c| mars.tile_at(*c).is_none())
                    .collect();
            }
            let own_dist = |t: &HexCoord| {
                std::iter::once(colony)
                    .chain(own.iter().map(|(_, c, _)| *c))
                    .map(|c| c.distance(*t))
                    .min()
                    .unwrap_or(u32::MAX)
            };
            if let Some(target) = targets.into_iter().min_by_key(|t| (own_dist(t), *t)) {
                let now = own_dist(&target);
                if let Some(step) = candidates(own, taken, K::Outpost)
                    .into_iter()
                    .filter(|c| c.distance(target) < now)
                    .min_by_key(|c| (c.distance(target), *c))
                {
                    plan.spend(&out_cost);
                    taken.insert(step);
                    own.push((K::Outpost, step, false));
                    plan.orders.push(Order::BuildMars {
                        kind: K::Outpost,
                        coord: step,
                    });
                    *placed += 1;
                }
            }
        }
        Placed::Blocked
    };

    let mars_producer_for = |own: &[(K, HexCoord, bool)], taken: &BTreeSet<HexCoord>, r: R| -> K {
        match r {
            R::Energy => {
                if params.max_builds >= 2 && !candidates(own, taken, K::GeothermalPlant).is_empty()
                {
                    K::GeothermalPlant
                } else if params.max_builds >= 2 && view.own.stock.get(R::Helium3) >= 6 {
                    K::Reactor
                } else {
                    K::SolarArray
                }
            }
            R::Water => K::IceMiner,
            R::Oxygen => K::MoxiePlant,
            _ => K::Greenhouse,
        }
    };

    // 3. Fix projected Mars life-support deficits first.
    let mut guard = 0;
    while placed < max_mars_builds && guard < 6 {
        guard += 1;
        let net = projected_mars_net(&own);
        let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| net.get(*k) < LIFE_MARGIN)
        else {
            break;
        };
        let kind = mars_producer_for(&own, &taken, worst);
        if own.iter().filter(|(_, _, op)| !*op).count() >= 4 {
            break;
        }
        match try_place_mars(plan, &mut own, &mut taken, &mut placed, kind) {
            Placed::Yes => {}
            Placed::Wait => return,
            Placed::Blocked => {
                if kind == K::IceMiner || kind == K::GeothermalPlant {
                    if worst == R::Energy
                        && try_place_mars(plan, &mut own, &mut taken, &mut placed, K::SolarArray)
                            == Placed::Yes
                    {
                        continue;
                    }
                    break;
                }
                break;
            }
        }
    }

    // 4. Phase 2 goal-driven Mars build order.
    let atmo_target = if params.max_builds >= 2 { 2 } else { 1 };
    let pad_target = if params.max_builds >= 3 { 2 } else { 1 };
    let mut mars_order: Vec<(K, usize)> = vec![
        (K::RegolithMine, 1),
        (K::MoxiePlant, 1),
        (K::IceMiner, 1),
        (K::Greenhouse, 1),
        (K::Habitat, 1),
    ];
    if params.max_builds >= 2 {
        mars_order.push((K::GeothermalPlant, 1));
    }
    if params.max_builds >= 2 && view.own.stock.get(R::Helium3) >= 6 {
        mars_order.push((K::Reactor, 1));
    }
    mars_order.push((K::SabatierPlant, 1));
    mars_order.push((K::MarsLaunchpad, pad_target));
    mars_order.push((K::AtmoProcessor, atmo_target));
    if params.max_builds >= 2 {
        mars_order.push((K::RegolithMine, 2));
    }

    for (kind, target) in mars_order {
        if placed >= max_mars_builds {
            return;
        }
        if mars_count(&own, kind) >= target {
            continue;
        }
        // Keep Mars life-support positive before placing consumers.
        let after = projected_mars_net(&own)
            .saturating_add(&buildings::output(kind))
            .saturating_add(&buildings::upkeep(kind).scaled_permille(-1000));
        if let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| after.get(*k) < 0)
        {
            let fix = mars_producer_for(&own, &taken, worst);
            let mut res = try_place_mars(plan, &mut own, &mut taken, &mut placed, fix);
            if res == Placed::Blocked && worst == R::Energy && fix != K::SolarArray {
                res = try_place_mars(plan, &mut own, &mut taken, &mut placed, K::SolarArray);
            }
            if !life_deficit_covered(res, &view.own.mars_life_stock, &after, worst)
                || placed >= max_mars_builds
            {
                return;
            }
        }
        match try_place_mars(plan, &mut own, &mut taken, &mut placed, kind) {
            Placed::Wait => return,
            Placed::Blocked | Placed::Yes => {}
        }
    }
}

fn builds(plan: &mut Plan<'_>, params: &AiParams) {
    if plan.view.victory_mode == VictoryMode::EuropaScenario {
        return;
    }
    let rush = params.phase1_rush;
    // The opening lasts until the economy target is met (`RUSH_OPENING_MINES` mines and
    // `RUSH_OPENING_HABITATS` habitats) or `RUSH_OPENING_TURNS` have passed. Afterwards life support
    // is kept positive again (which also starts the closed-loop goal) and industry may be built.
    // It never ends on affordability, so extra starting resources grow the economy instead.
    let economy_ready = plan.count(K::RegolithMine) >= RUSH_OPENING_MINES
        && plan.count(K::Habitat) >= RUSH_OPENING_HABITATS;
    let opening = rush && plan.view.turn < RUSH_OPENING_TURNS && !economy_ready;
    let max_builds = if rush {
        params.max_builds + RUSH_EXTRA_BUILDS
    } else {
        params.max_builds
    };
    // A resource needs a producer when its projected net is below the margin (or, with the rush,
    // when the stock would run dry within `RUSH_LIFE_HORIZON` turns).
    let stock = plan.view.own.stock;
    let short = |net: &Stock, k: R, margin: i64| {
        if opening {
            stock.get(k) + net.get(k) * RUSH_LIFE_HORIZON < 0
        } else {
            net.get(k) < margin
        }
    };
    // 1. Fix the worst projected lunar life-support deficit first.
    let mut guard = 0;
    while plan.builds < max_builds && guard < 8 {
        guard += 1;
        let net = plan.projected_net();
        let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| short(&net, *k, LIFE_MARGIN))
        else {
            break;
        };
        let kind = producer_for(worst);
        if plan.own.iter().filter(|(_, _, op)| !*op).count() >= 4 {
            break;
        }
        match plan.place(kind) {
            Placed::Yes => {}
            Placed::Wait => return,
            Placed::Blocked => break,
        }
    }
    // 2. Rush: when no mineral deposit is in range, found an outpost towards one (one a turn).
    if opening
        && plan.count(K::Outpost) < RUSH_OUTPOSTS
        && plan.best_site(K::RegolithMine).is_none()
    {
        plan.extend_towards(K::RegolithMine);
    }
    // 2b. In ASI-enabled games, build 1 ComputeCore once basic mines and energy are up.
    if plan.view.asi.enabled
        && plan.view.asi.phase != AsiPhase::Uprising
        && plan.view.own.asi.discovered_turn.is_none()
        && plan.builds < max_builds
        && (params.max_builds >= 2 || plan.view.victory_mode == VictoryMode::AsiCrisis)
        && plan.count(K::RegolithMine) >= 2
        && plan.count(K::ComputeCore) < 1
    {
        let net = plan.projected_net();
        let upkeep = buildings::upkeep(K::ComputeCore);
        if net.get(R::Energy) >= upkeep.get(R::Energy) && net.get(R::Water) >= upkeep.get(R::Water)
        {
            plan.place(K::ComputeCore);
        }
    }
    // 3. Lunar goal-driven build order (plus 1 He-3 extractor once Shipyard is built).
    let order = if rush { RUSH_ORDER } else { BUILD_ORDER };
    for (kind, target) in order {
        if plan.builds >= max_builds {
            return;
        }
        let target = if *kind == K::RegolithMine && !rush {
            usize::try_from(
                (i64::try_from(*target).unwrap_or(0) + i64::from(params.mine_bonus)).max(1),
            )
            .unwrap_or(1)
        } else {
            *target
        };
        if plan.count(*kind) >= target {
            continue;
        }
        if opening
            && matches!(
                kind,
                K::Factory | K::Launchpad | K::MassDriver | K::Shipyard
            )
        {
            continue;
        }
        let after = plan
            .projected_net()
            .saturating_add(&buildings::output(*kind))
            .saturating_add(&buildings::upkeep(*kind).scaled_permille(-1000));
        if let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| short(&after, *k, 0))
        {
            plan.place(producer_for(worst));
            return;
        }
        match plan.place(*kind) {
            Placed::Wait => return,
            // Rush: a mine with no deposit in range waits while an outpost is reaching for one,
            // rather than letting later (pricier) entries spend the Minerals.
            Placed::Blocked
                if rush
                    && *kind == K::RegolithMine
                    && plan.own.iter().any(|(k, _, op)| *k == K::Outpost && !*op) =>
            {
                return
            }
            Placed::Blocked => continue,
            Placed::Yes => {
                let net = plan.projected_net();
                if rules::LIFE_SUPPORT.iter().any(|k| short(&net, *k, 0)) {
                    return;
                }
            }
        }
    }
    if plan.builds < max_builds
        && params.max_builds >= 2
        && plan.count(K::Shipyard) >= 1
        && plan.count(K::He3Extractor) < 1
    {
        let net = plan.projected_net();
        if net.get(R::Energy) >= buildings::upkeep(K::He3Extractor).get(R::Energy) {
            plan.place(K::He3Extractor);
        }
    }
}

/// ASI crisis response: immediate comms quarantine (`CutComms`), probe interception,
/// passive point-defense/interceptor buildup, and offensive counter-strikes against captured bases.
fn asi_crisis_orders(plan: &mut Plan<'_>, params: &AiParams) {
    let view = plan.view;
    if view.asi.phase != AsiPhase::Uprising {
        return;
    }
    let me = view.viewer;

    // 1. Highest priority: sever every open compromised link on surviving bases.
    for (layer, sources) in &view.own.asi.open_compromised {
        for source in sources {
            plan.orders.push(Order::CutComms {
                layer: *layer,
                source: *source,
            });
        }
    }

    // Compute per-layer operational launcher capacity remaining this turn.
    let mut moon_left = plan.operational(K::MassDriver) * orbit::MASS_DRIVER_CAPACITY as usize
        + plan.operational(K::Launchpad) * orbit::LAUNCHPAD_CAPACITY as usize;
    let mut mars_left = view.mars.as_ref().map_or(0, |m| {
        m.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::MarsLaunchpad && s.operational())
            .count()
    });
    let mut titan_left = view.titan.as_ref().map_or(0, |t| {
        t.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::TitanSpaceport && s.operational())
            .count()
            * orbit::TITAN_SPACEPORT_CAPACITY as usize
    });
    let mut ceres_left = view.outer_surfaces.get(&LayerId::Ceres).map_or(0, |c| {
        c.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::BeltDrydock && s.operational())
            .count()
            * orbit::BELT_DRYDOCK_CAPACITY as usize
    });
    let mut europa_left = view.outer_surfaces.get(&LayerId::Europa).map_or(0, |e| {
        e.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::JovianLaunchpad && s.operational())
            .count()
            * orbit::JOVIAN_LAUNCHPAD_CAPACITY as usize
    });
    let mut pluto_left = view.outer_surfaces.get(&LayerId::Pluto).map_or(0, |p| {
        p.structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::KuiperBeacon && s.operational())
            .count()
    });

    let peek_launcher = |prefer: LayerId,
                         moon_l: usize,
                         mars_l: usize,
                         titan_l: usize,
                         ceres_l: usize,
                         europa_l: usize,
                         pluto_l: usize|
     -> Option<LayerId> {
        let has = |l: LayerId| match l {
            LayerId::Moon => moon_l > 0,
            LayerId::Mars => mars_l > 0,
            LayerId::Titan => titan_l > 0,
            LayerId::Ceres => ceres_l > 0,
            LayerId::Europa => europa_l > 0,
            LayerId::Pluto => pluto_l > 0,
            LayerId::Orbit => false,
        };
        if has(prefer) {
            return Some(prefer);
        }
        [
            LayerId::Moon,
            LayerId::Mars,
            LayerId::Titan,
            LayerId::Ceres,
            LayerId::Europa,
            LayerId::Pluto,
        ]
        .into_iter()
        .find(|&l| has(l))
    };

    let consume_launcher = |from: LayerId,
                            plan: &mut Plan<'_>,
                            moon_l: &mut usize,
                            mars_l: &mut usize,
                            titan_l: &mut usize,
                            ceres_l: &mut usize,
                            europa_l: &mut usize,
                            pluto_l: &mut usize| {
        match from {
            LayerId::Moon if *moon_l > 0 => {
                *moon_l -= 1;
                plan.lunar_launches_used += 1;
            }
            LayerId::Mars if *mars_l > 0 => {
                *mars_l -= 1;
                plan.mars_launches_used += 1;
            }
            LayerId::Titan if *titan_l > 0 => *titan_l -= 1,
            LayerId::Ceres if *ceres_l > 0 => *ceres_l -= 1,
            LayerId::Europa if *europa_l > 0 => *europa_l -= 1,
            LayerId::Pluto if *pluto_l > 0 => *pluto_l -= 1,
            _ => {}
        }
    };

    let passive_defense_on = |layer: LayerId| -> u16 {
        let pd_count = match layer {
            LayerId::Moon => plan.operational(K::PointDefense),
            LayerId::Mars => view.mars.as_ref().map_or(0, |m| {
                m.structures
                    .iter()
                    .filter(|s| s.owner == me && s.kind == K::PointDefense && s.operational())
                    .count()
            }),
            LayerId::Titan => view.titan.as_ref().map_or(0, |t| {
                t.structures
                    .iter()
                    .filter(|s| s.owner == me && s.kind == K::PointDefense && s.operational())
                    .count()
            }),
            _ => view.outer_surfaces.get(&layer).map_or(0, |o| {
                o.structures
                    .iter()
                    .filter(|s| s.owner == me && s.kind == K::PointDefense && s.operational())
                    .count()
            }),
        };
        let node = match layer {
            LayerId::Moon | LayerId::Orbit => OrbitalNode::LunarOrbit,
            LayerId::Mars => OrbitalNode::MarsOrbit,
            LayerId::Titan => OrbitalNode::TitanOrbit,
            LayerId::Ceres => OrbitalNode::CeresOrbit,
            LayerId::Europa => OrbitalNode::JovianFlyby,
            LayerId::Pluto => OrbitalNode::CharonL1,
        };
        let sat_count = view
            .satellites
            .iter()
            .filter(|(_, s)| {
                s.kind == SatelliteKind::InterceptorSat && s.node == node && s.owner == me
            })
            .count();
        let pd_dmg = u16::try_from(pd_count)
            .unwrap_or(u16::MAX)
            .saturating_mul(asi_tables::POINT_DEFENSE_DAMAGE);
        let sat_dmg = u16::try_from(sat_count)
            .unwrap_or(u16::MAX)
            .saturating_mul(asi_tables::INTERCEPTOR_SAT_DAMAGE);
        pd_dmg.saturating_add(sat_dmg)
    };

    // 2. Intercept incoming ASI probes targeting surviving own bases.
    let mut threats: Vec<_> = view
        .asi
        .probes
        .iter()
        .filter(|p| {
            p.target_player == me
                && view.own.asi.base_integrity.contains_key(&p.target_layer)
                && p.strength > passive_defense_on(p.target_layer)
        })
        .collect();
    threats.sort_by_key(|p| (p.arrival_turn, std::cmp::Reverse(p.strength), p.id));

    let energy_keep = Stock::ZERO.with(R::Energy, 15);
    for probe in threats {
        let Some(from) = peek_launcher(
            probe.target_layer,
            moon_left,
            mars_left,
            titan_left,
            ceres_left,
            europa_left,
            pluto_left,
        ) else {
            break;
        };
        if !plan.affordable(&asi_tables::INTERCEPT_COST.saturating_add(&energy_keep)) {
            break;
        }
        plan.spend(&asi_tables::INTERCEPT_COST);
        plan.orders
            .push(Order::InterceptProbe { probe_id: probe.id });
        consume_launcher(
            from,
            plan,
            &mut moon_left,
            &mut mars_left,
            &mut titan_left,
            &mut ceres_left,
            &mut europa_left,
            &mut pluto_left,
        );
    }

    // 3. Build up to 2 PointDefense on Moon (and up to 1 on Mars) and deploy InterceptorSats.
    if view.own.asi.base_integrity.contains_key(&LayerId::Moon)
        && plan.count(K::PointDefense) < 2
        && plan.builds < params.max_builds.max(1)
    {
        let net = plan.projected_net();
        if net.get(R::Energy) >= buildings::upkeep(K::PointDefense).get(R::Energy) + LIFE_MARGIN {
            plan.place(K::PointDefense);
        }
    }
    if let Some(mars) = view.mars.as_ref() {
        let has_mars_colony = mars.colonies.iter().any(|(p, _)| *p == me);
        let mars_pd = mars
            .structures
            .iter()
            .filter(|s| s.owner == me && s.kind == K::PointDefense)
            .count();
        if has_mars_colony && mars_pd < 2 {
            let cost = plan.mars_cost_of(K::PointDefense);
            if plan.affordable(&cost) {
                let mut taken: BTreeSet<HexCoord> = mars
                    .structures
                    .iter()
                    .map(|s| s.coord)
                    .chain(mars.colonies.iter().map(|(_, c)| *c))
                    .collect();
                let anchors: Vec<HexCoord> = mars
                    .structures
                    .iter()
                    .filter(|s| s.owner == me)
                    .map(|s| s.coord)
                    .chain(
                        mars.colonies
                            .iter()
                            .filter(|(p, _)| *p == me)
                            .map(|(_, c)| *c),
                    )
                    .collect();
                let mut site: Option<HexCoord> = None;
                for a in &anchors {
                    for c in a.spiral(rules::BUILD_MAX_RANGE) {
                        if taken.contains(&c) {
                            continue;
                        }
                        let ok = mars
                            .tile_at(c)
                            .is_some_and(|t| buildings::allowed_on(K::PointDefense, t));
                        if ok && !site.is_some_and(|best| c >= best) {
                            site = Some(c);
                        }
                    }
                }
                if let Some(coord) = site {
                    taken.insert(coord);
                    plan.spend(&cost);
                    plan.orders.push(Order::BuildMars {
                        kind: K::PointDefense,
                        coord,
                    });
                }
            }
        }
    }

    // Launch an InterceptorSat at LunarOrbit / MarsOrbit if under-defended.
    let sat_launch_check = |plan: &mut Plan<'_>,
                            node: OrbitalNode,
                            moon_l: &mut usize,
                            mars_l: &mut usize| {
        let existing = view
            .satellites
            .iter()
            .filter(|(_, s)| {
                s.owner == me && s.kind == SatelliteKind::InterceptorSat && s.node == node
            })
            .count();
        let wanted = if params.max_builds >= 2 { 2 } else { 1 };
        if existing >= wanted {
            return;
        }
        let taken = view
            .satellites
            .iter()
            .filter(|(_, s)| s.node == node)
            .count()
            + plan
                .orders
                .iter()
                .filter(|o| matches!(o, Order::Launch { to, .. } if *to == node))
                .count();
        if u32::try_from(taken).unwrap_or(u32::MAX) >= node.slots() {
            return;
        }
        if node == OrbitalNode::MarsOrbit && *mars_l > 0 {
            let cost = SatelliteKind::InterceptorSat.cost().saturating_add(
                &orbit::LAUNCHPAD_COST.scaled_permille(view.own.superpower.launch_cost_permille()),
            );
            if plan.affordable(&cost.saturating_add(&energy_keep)) {
                plan.spend(&cost);
                plan.orders.push(Order::Launch {
                    kind: SatelliteKind::InterceptorSat,
                    to: node,
                });
                *mars_l -= 1;
                plan.mars_launches_used += 1;
            }
        } else if *moon_l > 0 && plan.operational(K::Factory) > 0 {
            let md_avail = plan.operational(K::MassDriver) * orbit::MASS_DRIVER_CAPACITY as usize;
            let use_md = md_avail > plan.lunar_launches_used;
            let extra = if use_md {
                orbit::MASS_DRIVER_COST
            } else {
                orbit::LAUNCHPAD_COST
            }
            .scaled_permille(view.own.superpower.launch_cost_permille());
            let cost = SatelliteKind::InterceptorSat.cost().saturating_add(&extra);
            if plan.affordable(&cost.saturating_add(&energy_keep)) {
                plan.spend(&cost);
                plan.orders.push(Order::Launch {
                    kind: SatelliteKind::InterceptorSat,
                    to: node,
                });
                *moon_l -= 1;
                plan.lunar_launches_used += 1;
            }
        }
    };
    if view.own.asi.base_integrity.contains_key(&LayerId::Moon) {
        sat_launch_check(
            plan,
            OrbitalNode::LunarOrbit,
            &mut moon_left,
            &mut mars_left,
        );
    }
    if view.own.asi.base_integrity.contains_key(&LayerId::Mars) {
        sat_launch_check(plan, OrbitalNode::MarsOrbit, &mut moon_left, &mut mars_left);
    }

    // 4. Offensive purge / reclaim strikes against ASI captured bases when spare launcher & resources exist.
    if !view.asi.captured_bases.is_empty() {
        let mut targets: Vec<_> = view.asi.captured_bases.iter().collect();
        targets.sort_by_key(|b| {
            let no_base_here = !view.own.asi.base_integrity.contains_key(&b.layer);
            let same_layer_launcher = peek_launcher(
                b.layer,
                moon_left,
                mars_left,
                titan_left,
                ceres_left,
                europa_left,
                pluto_left,
            ) == Some(b.layer);
            (
                !no_base_here,
                b.integrity,
                !same_layer_launcher,
                b.layer.code(),
                b.origin,
            )
        });
        if let Some(target) = targets.first() {
            if let Some(from) = peek_launcher(
                target.layer,
                moon_left,
                mars_left,
                titan_left,
                ceres_left,
                europa_left,
                pluto_left,
            ) {
                let cost = if from == target.layer {
                    asi_tables::ASI_STRIKE_COST
                } else {
                    asi_tables::ASI_STRIKE_COST
                        .scaled_permille(asi_tables::ASI_STRIKE_REMOTE_PERMILLE)
                };
                if plan.affordable(&cost.saturating_add(&energy_keep)) {
                    plan.spend(&cost);
                    plan.orders.push(Order::StrikeAsiBase {
                        layer: target.layer,
                        origin: target.origin,
                    });
                    consume_launcher(
                        from,
                        plan,
                        &mut moon_left,
                        &mut mars_left,
                        &mut titan_left,
                        &mut ceres_left,
                        &mut europa_left,
                        &mut pluto_left,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ad2028_core::{AsiBaseState, AsiProbe, CommsSource, GameSetup, GameState, PlayerId};

    #[test]
    fn ai_cuts_comms_intercepts_and_strikes_during_asi_uprising() {
        let setup = GameSetup::asi_crisis(42, 2);
        let g = GameState::new(&setup).expect("asi crisis state");
        let mut view = PlayerView::of(&g, PlayerId(0)).expect("view");
        view.own.stock = view.own.stock.saturating_add(
            &Stock::ZERO
                .with(R::Minerals, 500)
                .with(R::Propellant, 500)
                .with(R::Credits, 600)
                .with(R::Energy, 300),
        );
        view.asi.enabled = true;
        view.asi.phase = AsiPhase::Uprising;
        view.asi.earth_lost = true;
        view.own
            .asi
            .open_compromised
            .insert(LayerId::Moon, vec![CommsSource::Earth]);
        view.own.asi.base_integrity.insert(LayerId::Moon, 100);
        view.asi.probes.push(AsiProbe {
            id: 11,
            from: None,
            target_player: PlayerId(0),
            target_layer: LayerId::Moon,
            launch_turn: 1,
            arrival_turn: 3,
            strength: 100,
        });
        view.asi.captured_bases.push(AsiBaseState {
            origin: PlayerId(1),
            layer: LayerId::Mars,
            anchor: HexCoord::ORIGIN,
            integrity: 100,
            captured_turn: 1,
        });

        let orders = decide(&view, &AiParams::normal(1));
        assert!(orders.contains(&Order::CutComms {
            layer: LayerId::Moon,
            source: CommsSource::Earth,
        }));
        assert!(orders.contains(&Order::InterceptProbe { probe_id: 11 }));
        assert!(orders.contains(&Order::StrikeAsiBase {
            layer: LayerId::Mars,
            origin: PlayerId(1),
        }));
        assert!(!orders.contains(&Order::RequestCargo));
    }

    #[test]
    fn ai_builds_compute_core_when_asi_enabled_and_returns_empty_when_eliminated() {
        let setup = GameSetup::standard(17, 2).with_asi(true);
        let g = GameState::new(&setup).expect("asi standard state");
        let mut view = PlayerView::of(&g, PlayerId(0)).expect("view");
        view.own.asi.eliminated = true;
        assert!(decide(&view, &AiParams::hard(1)).is_empty());

        let mut view_ok = PlayerView::of(&g, PlayerId(0)).expect("view");
        view_ok.own.stock = view_ok.own.stock.saturating_add(
            &Stock::ZERO
                .with(R::Minerals, 600)
                .with(R::Credits, 600)
                .with(R::Energy, 200),
        );
        let mut plan = Plan::new(&view_ok);
        let mut added = Vec::new();
        for kind in [
            K::RegolithMine,
            K::RegolithMine,
            K::Electrolyzer,
            K::Greenhouse,
        ] {
            if let Some(c) = plan.best_site(kind) {
                plan.own.push((kind, c, true));
                plan.occupied.insert(c);
                added.push(ad2028_core::Structure {
                    kind,
                    owner: PlayerId(0),
                    coord: c,
                    build_left: 0,
                });
            }
        }
        for _ in 0..8 {
            let net = plan.projected_net();
            let need = if net.get(R::Energy) < 16 {
                Some(K::SolarArray)
            } else if net.get(R::Water) < 8 {
                Some(K::IceMiner)
            } else {
                None
            };
            let Some(kind) = need else { break };
            let Some(c) = plan.best_site(kind) else { break };
            plan.own.push((kind, c, true));
            plan.occupied.insert(c);
            added.push(ad2028_core::Structure {
                kind,
                owner: PlayerId(0),
                coord: c,
                build_left: 0,
            });
        }
        view_ok.structures.extend(added);
        let orders = decide(&view_ok, &AiParams::normal(1));
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::Build {
                    kind: K::ComputeCore,
                    ..
                }
            )),
            "expected ComputeCore build, got {orders:?}"
        );
    }
}
