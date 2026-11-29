//! AI opponents for A.D. 2028.
//!
//! The AI sees exactly what a human seat sees (a [`PlayerView`]) and returns ordinary [`Order`]s.
//! It never touches `GameState`. Its randomness comes from a PRNG seeded from `(params.seed, viewer, turn)`,
//! so the same view and params always give the same orders (reproducible runs).
//!
//! Strategy, in priority order each turn:
//! 1. emergency Earth cargo when a life-support resource is about to run dry;
//! 2. launches: Shipyard modules, then shade satellites to L1 once the infrastructure is up;
//! 3. buildings: first whatever fixes the worst projected life-support deficit, then a fixed
//!    build order towards the four goals; deposits out of range are reached with outposts.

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

use ad2028_core::data::buildings;
use ad2028_core::data::climate as climate_tables;
use ad2028_core::data::orbit::{self, OrbitalNode, SatelliteKind};
use ad2028_core::data::rules;
use ad2028_core::goals::PlayerPhase;
use ad2028_core::{
    HexCoord, Light, Order, Pcg32, PlayerView, ResourceKind as R, Stock, StructureKind as K, Tile,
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
    /// Maximum construction orders per turn.
    pub max_builds: usize,
    /// Extra shade satellites beyond the estimated need.
    pub shade_margin: i64,
    /// Whether the AI may order emergency Earth cargo.
    pub emergency_cargo: bool,
    /// Turns of foresight when sizing the shade fleet.
    pub shade_lookahead: u32,
    /// Extra regolith mines beyond the standard build order (a stronger economy).
    pub mine_bonus: i32,
    /// Whether the AI accepts treaty proposals made to its team (it never declares war).
    pub accepts_treaties: bool,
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
        }
    }
}

/// Non-life-support build order: `(kind, how many in total)`.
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

/// Credits kept in hand when founding exploration outposts.
const EXPLORE_RESERVE: i64 = 80;
/// Upper bound on outposts (they only extend range and reveal the map).
const MAX_OUTPOSTS: usize = 10;

/// Minimum projected net per turn the AI wants on each life-support resource.
const LIFE_MARGIN: i64 = 2;

struct Plan<'a> {
    view: &'a PlayerView,
    budget: Stock,
    /// Own structure kinds including those under construction, with their coordinates.
    own: Vec<(K, HexCoord, bool)>,
    occupied: BTreeSet<HexCoord>,
    base: HexCoord,
    orders: Vec<Order>,
    builds: usize,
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
            base,
            orders: Vec::new(),
            builds: 0,
        }
    }

    /// Construction cost for this player (superpower perks apply).
    fn cost_of(&self, kind: K) -> Stock {
        buildings::cost(kind).scaled_permille(self.view.own.superpower.build_cost_permille())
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

    /// Net per-turn balance of the four life-support resources once everything owned works.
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

    /// Hexes within build range of an own structure, free, and valid for `kind`.
    fn candidates(&self, kind: K) -> Vec<HexCoord> {
        let mut seen = BTreeSet::new();
        for (_, c, _) in &self.own {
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

    /// Best hex for `kind`: resource kinds take what they need, others avoid wasting rich hexes.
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

    /// Tries to place `kind`; if no site is in range, extends towards a site with an outpost.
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
        self.own.push((kind, c, false));
        self.orders.push(Order::Build { kind, coord: c });
        self.builds += 1;
    }

    /// Outpost on the in-range hex that gets closest to the nearest valid site for `kind`.
    fn extend_towards(&mut self, kind: K) {
        let cost = self.cost_of(K::Outpost);
        // Exploration must never starve the colony: keep a Credits reserve and cap the chain.
        let reserve = cost.saturating_add(&Stock::ZERO.with(R::Credits, EXPLORE_RESERVE));
        if !self.affordable(&reserve) || self.count(K::Outpost) >= MAX_OUTPOSTS {
            return;
        }
        // Do not chain outposts while one is still being built: its range is not needed yet.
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
            // Nothing suitable is known: explore towards the nearest unseen hex.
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
            .filter(|c| c.distance(target) < now)
            .min_by_key(|c| (c.distance(target), *c));
        if let Some(c) = step {
            self.commit_build(K::Outpost, c, &cost);
        }
    }
}

/// Outcome of trying to fulfil one plan entry.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Placed {
    /// Ordered.
    Yes,
    /// Cannot afford it yet: save up.
    Wait,
    /// No valid site is known or reachable yet (an outpost may have been ordered to find one).
    Blocked,
}

/// Which producer fixes the deficit of a life-support resource.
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
    if view.turn <= params.opening_delay {
        return Vec::new();
    }
    let mut rng = Pcg32::new(
        params.seed ^ (u64::from(view.turn) << 8) ^ u64::from(view.viewer.0),
        0x4149,
    );
    if rng.chance(params.idle_permille, 1000) {
        return Vec::new();
    }
    let mut plan = Plan::new(view);

    diplomacy(&mut plan, params);
    emergency_cargo(&mut plan, params);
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
    if !params.emergency_cargo || !plan.view.own.cargo_due.is_empty() {
        return;
    }
    let low = rules::LIFE_SUPPORT.iter().any(|k| {
        let net = plan.view.own.last_net.get(*k);
        net < 0 && plan.view.own.stock.get(*k) + net * 6 < 0
    });
    let cost = rules::CARGO_COST.scaled_permille(plan.view.own.superpower.cargo_cost_permille());
    if low && plan.affordable(&cost.saturating_add(&Stock::ZERO.with(R::Credits, 100))) {
        plan.spend(&cost);
        plan.orders.push(Order::RequestCargo);
    }
}

fn launches(plan: &mut Plan<'_>, params: &AiParams) {
    let md = plan.operational(K::MassDriver) * orbit::MASS_DRIVER_CAPACITY as usize;
    let lp = plan.operational(K::Launchpad) * orbit::LAUNCHPAD_CAPACITY as usize;
    let mut capacity = md + lp;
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
    let players = plan.view.rivals.len() + 1;
    let horizon = plan.view.turn.saturating_add(params.shade_lookahead);
    let quota = ad2028_core::climate::quota(horizon, players);
    let wanted = usize::try_from(
        (quota + orbit::SHADE_PER_SATELLITE - 1) / orbit::SHADE_PER_SATELLITE + params.shade_margin,
    )
    .unwrap_or(0);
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

    while capacity > 0 {
        let use_md = md > 0 && capacity > lp;
        let extra = launch_extra(plan, use_md);
        let (kind, node) = if plan.operational(K::Shipyard) > 0
            && modules < orbit::SHIPYARD_MODULES_REQUIRED as usize
        {
            (SatelliteKind::ShipyardModule, OrbitalNode::LunarOrbit)
        } else if infrastructure_ready && shades < wanted {
            (SatelliteKind::SolarShade, OrbitalNode::L1)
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
            _ => shades += 1,
        }
    }
}

/// Mars kinds in the order the AI wants them: the three foothold buildings, then growth.
const MARS_BUILD_ORDER: &[(K, usize)] = &[
    (K::SolarArray, 1),
    (K::IceMiner, 1),
    (K::Greenhouse, 1),
    (K::SolarArray, 2),
    (K::Habitat, 1),
];

/// Phase 2: once a pioneer, send the colony ship; once the colony exists, build the foothold.
fn mars(plan: &mut Plan<'_>, params: &AiParams) {
    let view = plan.view;
    let me = view.viewer;
    if view.own.phase == PlayerPhase::Phase1Complete
        && view.pioneers.contains(&me)
        && plan.operational(K::Shipyard) > 0
        && plan.affordable(&rules::MARS_SHIP_COST)
    {
        plan.spend(&rules::MARS_SHIP_COST);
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
    let rr = i32::try_from(mars.radius).unwrap_or(0);
    // Tiles are row-major over the hex disc (same layout as `PlayerView::coords`).
    let tile_at = |c: HexCoord| -> Option<&Tile> {
        if c.r < -rr || c.r > rr {
            return None;
        }
        let qmin = (-rr).max(-rr - c.r);
        let qmax = rr.min(rr - c.r);
        if c.q < qmin || c.q > qmax {
            return None;
        }
        let mut index = 0usize;
        for r in -rr..c.r {
            let width = rr.min(rr - r) - (-rr).max(-rr - r) + 1;
            index += usize::try_from(width).ok()?;
        }
        mars.tiles.get(index + usize::try_from(c.q - qmin).ok()?)
    };
    let mut taken: BTreeSet<HexCoord> = mars
        .structures
        .iter()
        .map(|s| s.coord)
        .chain(mars.colonies.iter().map(|(_, c)| *c))
        .collect();
    let own: Vec<(K, HexCoord)> = mars
        .structures
        .iter()
        .filter(|s| s.owner == me)
        .map(|s| (s.kind, s.coord))
        .collect();
    let mut placed = 0;
    for (kind, target) in MARS_BUILD_ORDER {
        if placed >= params.max_builds.min(2) {
            return;
        }
        let have = own.iter().filter(|(k, _)| k == kind).count()
            + plan
                .orders
                .iter()
                .filter(|o| matches!(o, Order::BuildMars { kind: k, .. } if k == kind))
                .count();
        if have >= *target {
            continue;
        }
        let cost = buildings::cost(*kind)
            .scaled_permille(view.own.superpower.build_cost_permille())
            .scaled_permille(rules::MARS_COST_PERMILLE);
        if !plan.affordable(&cost) {
            return;
        }
        let site = std::iter::once(colony)
            .chain(own.iter().map(|(_, c)| *c))
            .flat_map(|a| a.spiral(rules::BUILD_MAX_RANGE))
            .filter(|h| !taken.contains(h))
            .filter(|h| tile_at(*h).is_some_and(|t| buildings::allowed_on(*kind, t)))
            .min_by_key(|h| (h.distance(colony), h.q, h.r));
        let Some(site) = site else {
            continue;
        };
        plan.spend(&cost);
        taken.insert(site);
        plan.orders.push(Order::BuildMars {
            kind: *kind,
            coord: site,
        });
        placed += 1;
    }
}

fn builds(plan: &mut Plan<'_>, params: &AiParams) {
    // 1. Fix the worst projected life-support deficit first (energy, water, oxygen, food).
    let mut guard = 0;
    while plan.builds < params.max_builds && guard < 8 {
        guard += 1;
        let net = plan.projected_net();
        let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| net.get(*k) < LIFE_MARGIN)
        else {
            break;
        };
        let kind = producer_for(worst);
        // Do not stack producers faster than they can be completed.
        if plan.own.iter().filter(|(_, _, op)| !*op).count() >= 4 {
            break;
        }
        match plan.place(kind) {
            Placed::Yes => {}
            Placed::Wait => return,
            Placed::Blocked => break,
        }
    }
    // 2. The goal-driven build order.
    for (kind, target) in BUILD_ORDER {
        if plan.builds >= params.max_builds {
            return;
        }
        let target = if *kind == K::RegolithMine {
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
        // Never add a consumer that would push a life-support balance below zero: build the
        // missing producer first.
        let after = plan
            .projected_net()
            .saturating_add(&buildings::output(*kind))
            .saturating_add(&buildings::upkeep(*kind).scaled_permille(-1000));
        if let Some(worst) = [R::Energy, R::Water, R::Oxygen, R::Food]
            .into_iter()
            .find(|k| after.get(*k) < 0)
        {
            plan.place(producer_for(worst));
            return;
        }
        // Spend in order: wait (save up) for the next entry rather than buying later ones.
        // Keep a life-support projection check so expansion never starves the colony.
        match plan.place(*kind) {
            Placed::Wait => return,
            Placed::Blocked => continue,
            Placed::Yes => {
                // Re-check life support after each placement.
                let net = plan.projected_net();
                if rules::LIFE_SUPPORT.iter().any(|k| net.get(*k) < 0) {
                    return;
                }
            }
        }
    }
}
