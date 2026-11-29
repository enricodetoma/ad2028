//! Rule tests for the turn pipeline: construction, economy, orbit, climate, goals, golden hash.

use crate::data::buildings;
use crate::data::climate as ct;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::goals::{GoalId, PlayerPhase};
use crate::hex::HexCoord;
use crate::ids::PlayerId;
use crate::orders::{Order, RejectReason, Submission};
use crate::resources::{ResourceKind as R, Stock};
use crate::state::{GameSetup, GameState, Satellite, Structure, StructureKind as K};
use crate::turn::{resolve_turn, Event, TurnError};

fn game(players: u8) -> GameState {
    GameState::new(&GameSetup::standard(2028, players)).expect("game")
}

fn sub(player: u8, orders: Vec<Order>) -> Submission {
    Submission {
        player: PlayerId(player),
        orders,
    }
}

fn build(kind: K, coord: HexCoord) -> Order {
    Order::Build { kind, coord }
}

fn base_of(state: &GameState, p: u8) -> HexCoord {
    state.map().starts()[usize::from(p)].coord
}

/// A free hex within build range of `p` where `kind` is allowed, not in `skip`.
fn site(state: &GameState, p: u8, kind: K, skip: &[HexCoord]) -> HexCoord {
    state
        .map()
        .coords()
        .into_iter()
        .filter(|c| !skip.contains(c) && !state.structures().contains_key(c))
        .filter(|c| {
            state
                .map()
                .get(*c)
                .is_some_and(|t| buildings::allowed_on(kind, t))
        })
        .filter(|c| {
            state
                .structures()
                .values()
                .any(|s| s.owner == PlayerId(p) && s.coord.distance(*c) <= rules::BUILD_MAX_RANGE)
        })
        .min_by_key(|c| (c.distance(base_of(state, p)), *c))
        .expect("a site in range")
}

/// Puts a finished structure on the map (test setup shortcut).
fn place(state: &mut GameState, p: u8, kind: K, coord: HexCoord) {
    state.structures.insert(
        coord,
        Structure {
            kind,
            owner: PlayerId(p),
            coord,
            build_left: 0,
        },
    );
}

fn give(state: &mut GameState, p: u8, extra: Stock) {
    let pl = &mut state.players[usize::from(p)];
    pl.stock = pl.stock.saturating_add(&extra);
}

fn stock(state: &GameState, p: u8, k: R) -> i64 {
    state.players()[usize::from(p)].stock.get(k)
}

fn rejects(events: &[Event]) -> Vec<(u16, RejectReason)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::OrderRejected { index, reason, .. } => Some((*index, *reason)),
            _ => None,
        })
        .collect()
}

fn run(state: &mut GameState, subs: &[Submission]) -> Vec<Event> {
    resolve_turn(state, subs).expect("turn").events
}

fn idle(state: &mut GameState, turns: u32) {
    for _ in 0..turns {
        run(state, &[]);
    }
}

// ---------- setup and empty turns ----------

#[test]
fn new_game_has_a_base_and_starting_stock_per_player() {
    let g = game(3);
    assert_eq!(
        (g.turn(), g.players().len(), g.structures().len()),
        (1, 3, 3)
    );
    for (i, p) in g.players().iter().enumerate() {
        assert_eq!(p.id, PlayerId(i as u8));
        assert_eq!(p.team, p.id.solo_team());
        assert_eq!(p.phase, PlayerPhase::Phase1);
        let bonus = p.superpower.starting_bonus();
        assert_eq!(p.stock, rules::STARTING_STOCK.saturating_add(&bonus));
        let s = g.structures().get(&base_of(&g, i as u8)).expect("base");
        assert_eq!((s.kind, s.owner, s.build_left), (K::Base, p.id, 0));
    }
    assert_eq!(g.anomaly(), ct::ANOMALY_START);
}

#[test]
fn too_many_players_is_refused() {
    let mut setup = GameSetup::standard(1, 9);
    setup.radius = 40;
    assert_eq!(
        GameState::new(&setup).err(),
        Some(crate::state::SetupError::TooManyPlayers)
    );
}

#[test]
fn explicit_superpowers_override_the_round_robin() {
    let mut setup = GameSetup::standard(2028, 2);
    setup.superpowers[0] = Some(crate::Superpower::India);
    let g = GameState::new(&setup).expect("game");
    assert_eq!(g.players()[0].superpower, crate::Superpower::India);
    assert_eq!(g.players()[1].superpower, crate::Superpower::China);
}

#[test]
fn base_economy_pays_income_and_life_support_upkeep() {
    let mut g = game(2);
    let before = g.players()[0].stock;
    let events = run(&mut g, &[]);
    assert_eq!(events, vec![Event::TurnAdvanced { turn: 2 }]);
    assert_eq!(g.turn(), 2);
    let after = g.players()[0].stock;
    assert_eq!(after.get(R::Minerals), before.get(R::Minerals) + 4);
    assert_eq!(after.get(R::Credits), before.get(R::Credits) + 20);
    assert_eq!(after.get(R::Energy), before.get(R::Energy) + 10);
    assert_eq!(after.get(R::Oxygen), before.get(R::Oxygen) - 2);
    assert_eq!(after.get(R::Water), before.get(R::Water) - 2);
}

#[test]
fn income_never_exceeds_the_cap() {
    let mut g = game(1);
    g.players[0].stock = Stock::ZERO
        .with(R::Credits, rules::STOCK_CAP)
        .with(R::Oxygen, 100)
        .with(R::Water, 100)
        .with(R::Food, 100);
    idle(&mut g, 1);
    assert_eq!(stock(&g, 0, R::Credits), rules::STOCK_CAP);
}

// ---------- construction ----------

#[test]
fn building_pays_upfront_takes_turns_then_produces() {
    let mut g = game(1);
    let t = site(&g, 0, K::SolarArray, &[]);
    let (m0, e0) = (stock(&g, 0, R::Minerals), stock(&g, 0, R::Energy));
    let events = run(&mut g, &[sub(0, vec![build(K::SolarArray, t)])]);
    assert!(events.contains(&Event::ConstructionStarted {
        player: PlayerId(0),
        kind: K::SolarArray,
        coord: t
    }));
    // 1 construction turn: completes at the end of this very turn, produces from the next one.
    assert!(events.contains(&Event::ConstructionCompleted {
        player: PlayerId(0),
        kind: K::SolarArray,
        coord: t
    }));
    assert_eq!(stock(&g, 0, R::Minerals), m0 - 40 + 4);
    assert_eq!(stock(&g, 0, R::Energy), e0 + 10);
    idle(&mut g, 1);
    assert_eq!(stock(&g, 0, R::Energy), e0 + 10 + 10 + 10);
}

#[test]
fn multi_turn_construction_does_not_work_until_done() {
    let mut g = game(1);
    let t = site(&g, 0, K::Habitat, &[]);
    let e1 = run(&mut g, &[sub(0, vec![build(K::Habitat, t)])]);
    assert!(!e1
        .iter()
        .any(|e| matches!(e, Event::ConstructionCompleted { .. })));
    assert_eq!(g.structures()[&t].build_left, 1);
    let o_before = stock(&g, 0, R::Oxygen);
    let e2 = run(&mut g, &[]);
    assert!(e2
        .iter()
        .any(|e| matches!(e, Event::ConstructionCompleted { .. })));
    // Not yet a working habitat during turn 2: oxygen only fell by the base upkeep.
    assert_eq!(stock(&g, 0, R::Oxygen), o_before - 2);
    idle(&mut g, 1);
    assert_eq!(stock(&g, 0, R::Oxygen), o_before - 2 - 2 - 3);
}

#[test]
fn rejections_cover_each_placement_rule() {
    let mut g = game(2);
    let base = base_of(&g, 0);
    let near = site(&g, 0, K::Outpost, &[]);
    let far = HexCoord::ORIGIN
        .ring(g.map().radius())
        .into_iter()
        .next()
        .expect("ring");
    let crater = g
        .map()
        .coords()
        .into_iter()
        .find(|c| {
            g.map()
                .get(*c)
                .is_some_and(|t| !t.terrain.is_buildable() && t.deposit.is_none())
        })
        .expect("non-buildable hex");
    // A buildable hex without a helium deposit in range.
    let no_deposit = site(&g, 0, K::Outpost, &[near]);
    let orders = vec![
        build(K::Outpost, HexCoord::new(1000, 1000)), // 0 off map
        build(K::Outpost, crater),                    // 1 not buildable
        build(K::Outpost, base),                      // 2 occupied
        build(K::Outpost, far),                       // 3 out of range / not buildable
        build(K::Outpost, near),                      // 4 ok
        build(K::Outpost, near),                      // 5 duplicate
        build(K::Base, no_deposit),                   // 6 not orderable
        build(K::He3Extractor, no_deposit),           // 7 needs a deposit
    ];
    let events = run(&mut g, &[sub(0, orders)]);
    let r = rejects(&events);
    assert!(r.contains(&(0, RejectReason::OffMap)));
    assert!(r.contains(&(1, RejectReason::NotBuildable)));
    assert!(r.contains(&(2, RejectReason::Occupied)));
    assert!(r.iter().any(
        |(i, x)| *i == 3 && matches!(x, RejectReason::OutOfRange | RejectReason::NotBuildable)
    ));
    assert!(r.contains(&(5, RejectReason::DuplicateTarget)));
    assert!(r.contains(&(6, RejectReason::NotOrderable)));
    assert!(r.contains(&(7, RejectReason::NotAllowedHere)));
    assert!(!r.iter().any(|(i, _)| *i == 4));
    assert!(g.structures().contains_key(&near));
}

#[test]
fn site_requirements_follow_the_tables() {
    let g = game(1);
    let map = g.map();
    for c in map.coords() {
        let t = map.get(c).expect("tile");
        if t.light == crate::Light::PermanentShadow {
            assert!(!buildings::allowed_on(K::SolarArray, t));
        }
        if t.deposit.map(|d| d.kind) == Some(crate::DepositKind::WaterIce) {
            assert!(
                buildings::allowed_on(K::IceMiner, t),
                "ice miners work on crater floors"
            );
            assert!(!buildings::allowed_on(K::Outpost, t));
        } else {
            assert!(!buildings::allowed_on(K::IceMiner, t));
        }
    }
}

#[test]
fn eternal_light_doubles_solar_output() {
    let mut g = game(1);
    let lit = g
        .map()
        .coords()
        .into_iter()
        .find(|c| {
            g.map().get(*c).is_some_and(|t| {
                t.light == crate::Light::EternalLight && buildings::allowed_on(K::SolarArray, t)
            })
        })
        .expect("a lit hex");
    let dim = site(&g, 0, K::SolarArray, &[lit]);
    assert_ne!(
        g.map().get(dim).map(|t| t.light),
        Some(crate::Light::EternalLight)
    );
    let probe = |at: HexCoord| {
        let mut x = game(1);
        place(&mut x, 0, K::SolarArray, at);
        let e0 = stock(&x, 0, R::Energy);
        idle(&mut x, 1);
        stock(&x, 0, R::Energy) - e0
    };
    // Player 0 is the USA in the default round-robin: solar multiplier 1.0.
    assert_eq!(probe(dim), 10 + 10);
    assert_eq!(probe(lit), 10 + 20);
    g.players[0].superpower = crate::Superpower::Eu;
    place(&mut g, 0, K::SolarArray, dim);
    let e0 = stock(&g, 0, R::Energy);
    idle(&mut g, 1);
    // 10 base + 12 (10 * 1.25, truncated).
    assert_eq!(stock(&g, 0, R::Energy) - e0, 10 + 12);
}

#[test]
fn china_builds_faster_but_never_below_one_turn() {
    let mut g = game(2);
    assert_eq!(g.players()[1].superpower, crate::Superpower::China);
    let t = site(&g, 1, K::Habitat, &[]);
    let o = site(&g, 1, K::Outpost, &[t]);
    run(
        &mut g,
        &[sub(1, vec![build(K::Habitat, t), build(K::Outpost, o)])],
    );
    // Habitat: 2 turns - 1 bonus = 1 turn, so it completed this turn; the outpost stays at 1 turn.
    assert!(g.structures()[&t].operational());
    assert!(g.structures()[&o].operational());
}

#[test]
fn budget_is_spent_in_command_order() {
    let mut g = game(1);
    let mut targets: Vec<HexCoord> = Vec::new();
    for _ in 0..7 {
        let t = site(&g, 0, K::Outpost, &targets);
        targets.push(t);
    }
    let orders: Vec<Order> = targets.iter().map(|c| build(K::Outpost, *c)).collect();
    let events = run(&mut g, &[sub(0, orders)]);
    let started = events
        .iter()
        .filter(|e| matches!(e, Event::ConstructionStarted { .. }))
        .count();
    assert_eq!(started, 5, "200 minerals / 40 each");
    let r = rejects(&events);
    assert!(
        r.contains(&(5, RejectReason::CannotAfford))
            && r.contains(&(6, RejectReason::CannotAfford))
    );
    for t in &targets[..5] {
        assert!(g.structures().contains_key(t));
    }
}

#[test]
fn too_many_orders_are_rejected() {
    let mut g = game(1);
    let t = site(&g, 0, K::Outpost, &[]);
    let mut orders = vec![build(K::Outpost, HexCoord::new(1000, 0)); rules::MAX_ORDERS_PER_TURN];
    orders.push(build(K::Outpost, t));
    let events = run(&mut g, &[sub(0, orders)]);
    assert!(rejects(&events).contains(&(
        rules::MAX_ORDERS_PER_TURN as u16,
        RejectReason::TooManyOrders
    )));
    assert!(!g.structures().contains_key(&t));
}

#[test]
fn contested_hex_bounces_everyone_and_costs_nothing() {
    let mut g = game(2);
    let target = site(&g, 0, K::Outpost, &[]);
    let foothold = g
        .map()
        .coords()
        .into_iter()
        .find(|c| {
            *c != target
                && c.distance(target) == 1
                && !g.structures().contains_key(c)
                && g.map().get(*c).is_some_and(|t| t.terrain.is_buildable())
        })
        .expect("neighbour");
    place(&mut g, 1, K::Outpost, foothold);
    let (m0, m1) = (stock(&g, 0, R::Minerals), stock(&g, 1, R::Minerals));
    let events = run(
        &mut g,
        &[
            sub(1, vec![build(K::Outpost, target)]),
            sub(0, vec![build(K::Outpost, target)]),
        ],
    );
    assert!(events.contains(&Event::HexContested {
        coord: target,
        contenders: vec![PlayerId(0), PlayerId(1)],
    }));
    assert!(!g.structures().contains_key(&target));
    assert_eq!(stock(&g, 0, R::Minerals), m0 + 4);
    assert_eq!(stock(&g, 1, R::Minerals), m1 + 4 + 3);
}

#[test]
fn demolish_refunds_half_and_protects_bases_and_rivals() {
    let mut g = game(2);
    let t = site(&g, 0, K::Outpost, &[]);
    place(&mut g, 0, K::Outpost, t);
    let m0 = stock(&g, 0, R::Minerals);
    let base0 = base_of(&g, 0);
    let base1 = base_of(&g, 1);
    let events = run(
        &mut g,
        &[sub(
            0,
            vec![
                Order::Demolish { coord: t },
                Order::Demolish { coord: base0 },
                Order::Demolish { coord: base1 },
                Order::Demolish { coord: t },
            ],
        )],
    );
    assert!(!g.structures().contains_key(&t));
    // Refund 20, base income 5 (the outpost no longer produces).
    assert_eq!(stock(&g, 0, R::Minerals), m0 + 20 + 4);
    let r = rejects(&events);
    assert!(r.contains(&(1, RejectReason::CannotDemolishBase)));
    assert!(r.contains(&(2, RejectReason::NotYours)));
    assert!(r.contains(&(3, RejectReason::DuplicateTarget)));
}

// ---------- economy and shortages ----------

#[test]
fn shortage_is_reported_clamped_and_stops_other_production() {
    let mut g = game(1);
    g.players[0].stock = Stock::ZERO
        .with(R::Water, 1)
        .with(R::Oxygen, 100)
        .with(R::Food, 100);
    let events = run(&mut g, &[]);
    assert!(events.contains(&Event::LifeSupportShortage {
        player: PlayerId(0),
        resource: R::Water
    }));
    let p = &g.players()[0];
    assert!(p.in_shortage);
    assert_eq!(p.stock.get(R::Water), 0);
    // Only the Base's own goods arrive while life support is down (no death spiral).
    assert_eq!(p.stock.get(R::Credits), 20);
    assert_eq!(p.stock.get(R::Minerals), 4);
    // Energy produced by the base is life support and still arrives.
    assert_eq!(p.stock.get(R::Energy), 10);
}

#[test]
fn net_balance_is_recorded_per_turn() {
    let mut g = game(1);
    idle(&mut g, 1);
    let net = g.players()[0].last_net;
    assert_eq!(net.get(R::Energy), 10);
    assert_eq!(net.get(R::Oxygen), -2);
    assert_eq!(net.get(R::Credits), 20);
}

// ---------- Earth cargo ----------

#[test]
fn cargo_costs_credits_arrives_after_the_delay_and_is_recorded() {
    let mut g = game(1);
    let c0 = stock(&g, 0, R::Credits);
    let e = run(&mut g, &[sub(0, vec![Order::RequestCargo])]);
    assert!(e.contains(&Event::CargoRequested {
        player: PlayerId(0),
        due: 1 + rules::CARGO_DELAY
    }));
    assert_eq!(stock(&g, 0, R::Credits), c0 - 80 + 20);
    assert_eq!(g.players()[0].last_cargo_turn, None);
    let o = stock(&g, 0, R::Oxygen);
    idle(&mut g, 1);
    let e = run(&mut g, &[]);
    assert!(e.contains(&Event::CargoDelivered {
        player: PlayerId(0),
        permille: 1000
    }));
    assert_eq!(g.players()[0].last_cargo_turn, Some(3));
    // Two turns of base upkeep, one delivery of 40.
    assert_eq!(stock(&g, 0, R::Oxygen), o - 2 - 2 + 40);
}

#[test]
fn india_builds_five_percent_cheaper() {
    let mut g = game(4);
    assert_eq!(g.players()[3].superpower, crate::Superpower::India);
    let t = site(&g, 3, K::SolarArray, &[]);
    let m0 = stock(&g, 3, R::Minerals);
    run(&mut g, &[sub(3, vec![build(K::SolarArray, t)])]);
    assert_eq!(stock(&g, 3, R::Minerals), m0 - 38 + 4);
}

#[test]
fn cargo_is_capped_in_flight_and_cheaper_for_india() {
    let mut g = game(4);
    assert_eq!(g.players()[3].superpower, crate::Superpower::India);
    let c0 = stock(&g, 3, R::Credits);
    let e = run(
        &mut g,
        &[sub(
            3,
            vec![
                Order::RequestCargo,
                Order::RequestCargo,
                Order::RequestCargo,
            ],
        )],
    );
    assert!(rejects(&e).contains(&(2, RejectReason::CargoPending)));
    assert_eq!(stock(&g, 3, R::Credits), c0 - 2 * 56 + 20);
}

#[test]
fn climate_disasters_reduce_cargo_deliveries() {
    let mut g = game(1);
    g.climate_level = 2;
    g.climate_penalty = 400;
    g.anomaly = ct::THRESHOLDS[1];
    g.players[0].cargo_due.push(1);
    let e = run(&mut g, &[]);
    assert!(e.contains(&Event::CargoDelivered {
        player: PlayerId(0),
        permille: 600
    }));
}

// ---------- orbit ----------

fn launch_ready(g: &mut GameState, p: u8) {
    let base = base_of(g, p);
    let s = |g: &GameState, skip: &[HexCoord]| site(g, p, K::Outpost, skip);
    let a = s(g, &[]);
    let b = s(g, &[a]);
    let c = s(g, &[a, b]);
    place(g, p, K::Factory, a);
    place(g, p, K::Launchpad, b);
    place(g, p, K::Shipyard, c);
    let _ = base;
    give(
        g,
        p,
        Stock::ZERO
            .with(R::Minerals, 2000)
            .with(R::Credits, 2000)
            .with(R::Propellant, 500)
            .with(R::Energy, 500),
    );
}

#[test]
fn launch_needs_a_launcher_and_a_factory() {
    let mut g = game(1);
    let l = Order::Launch {
        kind: SatelliteKind::SolarShade,
        to: OrbitalNode::L1,
    };
    assert!(rejects(&run(&mut g, &[sub(0, vec![l])])).contains(&(0, RejectReason::NoLauncher)));
    let t = site(&g, 0, K::Outpost, &[]);
    place(&mut g, 0, K::Launchpad, t);
    assert!(rejects(&run(&mut g, &[sub(0, vec![l])])).contains(&(0, RejectReason::NoFactory)));
    let f = site(&g, 0, K::Outpost, &[t]);
    place(&mut g, 0, K::Factory, f);
    let module = Order::Launch {
        kind: SatelliteKind::ShipyardModule,
        to: OrbitalNode::LunarOrbit,
    };
    assert!(rejects(&run(&mut g, &[sub(0, vec![module])])).contains(&(0, RejectReason::NoShipyard)));
}

#[test]
fn launch_timing_capacity_and_cost() {
    let mut g = game(1);
    launch_ready(&mut g, 0);
    let l = |n| Order::Launch {
        kind: SatelliteKind::SolarShade,
        to: n,
    };
    let (m0, p0) = (stock(&g, 0, R::Minerals), stock(&g, 0, R::Propellant));
    let e = run(
        &mut g,
        &[sub(0, vec![l(OrbitalNode::L1), l(OrbitalNode::L1)])],
    );
    // One launchpad = one launch per turn.
    assert!(rejects(&e).contains(&(1, RejectReason::LauncherBusy)));
    assert!(e.contains(&Event::SatelliteLaunched {
        player: PlayerId(0),
        id: 0,
        kind: SatelliteKind::SolarShade,
        node: OrbitalNode::L1,
        arrival: 3
    }));
    // USA: launch costs x0.8 (16 propellant), satellite costs 50 minerals.
    assert_eq!(stock(&g, 0, R::Propellant), p0 - 16);
    assert!(stock(&g, 0, R::Minerals) < m0 - 70 + 100);
    assert_eq!(g.satellites().len(), 1);
    let e = run(&mut g, &[]);
    assert!(!e
        .iter()
        .any(|x| matches!(x, Event::SatelliteArrived { .. })));
    let e = run(&mut g, &[]);
    assert!(e.contains(&Event::SatelliteArrived {
        player: PlayerId(0),
        id: 0,
        kind: SatelliteKind::SolarShade,
        node: OrbitalNode::L1
    }));
}

#[test]
fn mass_driver_launches_more_and_cheaper() {
    let mut g = game(1);
    launch_ready(&mut g, 0);
    let t = site(&g, 0, K::Outpost, &[]);
    place(&mut g, 0, K::MassDriver, t);
    let l = Order::Launch {
        kind: SatelliteKind::SolarShade,
        to: OrbitalNode::L1,
    };
    let p0 = stock(&g, 0, R::Propellant);
    let e = run(&mut g, &[sub(0, vec![l, l, l, l])]);
    // Mass driver: 3 launches (energy only), then the launchpad for the 4th.
    assert!(rejects(&e).is_empty());
    assert_eq!(g.satellites().len(), 4);
    assert_eq!(
        stock(&g, 0, R::Propellant),
        p0 - 16,
        "only the 4th launch used propellant"
    );
    let e = run(&mut g, &[sub(0, vec![l, l, l, l, l])]);
    assert!(rejects(&e).contains(&(4, RejectReason::LauncherBusy)));
}

#[test]
fn single_player_gets_slots_in_order_and_the_rest_is_rejected() {
    let mut g = game(1);
    launch_ready(&mut g, 0);
    let t = site(&g, 0, K::Outpost, &[]);
    place(&mut g, 0, K::MassDriver, t);
    for i in 0..(OrbitalNode::L3.slots() - 1) {
        g.satellites.insert(
            100 + i,
            Satellite {
                owner: PlayerId(0),
                kind: SatelliteKind::RelayPower,
                node: OrbitalNode::L3,
                arrival_turn: 1,
            },
        );
    }
    let l = Order::Launch {
        kind: SatelliteKind::RelayPower,
        to: OrbitalNode::L3,
    };
    let e = run(&mut g, &[sub(0, vec![l, l])]);
    assert!(rejects(&e).contains(&(1, RejectReason::SlotsFull)));
    assert_eq!(
        g.satellites()
            .values()
            .filter(|s| s.node == OrbitalNode::L3)
            .count() as u32,
        OrbitalNode::L3.slots()
    );
}

#[test]
fn contested_last_slot_bounces_every_contender_and_nobody_pays() {
    let mut g = game(2);
    launch_ready(&mut g, 0);
    launch_ready(&mut g, 1);
    for i in 0..(OrbitalNode::L3.slots() - 1) {
        g.satellites.insert(
            100 + i,
            Satellite {
                owner: PlayerId(0),
                kind: SatelliteKind::RelayPower,
                node: OrbitalNode::L3,
                arrival_turn: 1,
            },
        );
    }
    let l = Order::Launch {
        kind: SatelliteKind::RelayPower,
        to: OrbitalNode::L3,
    };
    let before = (g.players()[0].stock, g.players()[1].stock);
    let e = run(&mut g, &[sub(1, vec![l]), sub(0, vec![l])]);
    assert!(e.contains(&Event::SlotContested {
        node: OrbitalNode::L3,
        contenders: vec![PlayerId(0), PlayerId(1)]
    }));
    assert_eq!(g.satellites().len() as u32, OrbitalNode::L3.slots() - 1);
    // Nobody paid for the launch: both stocks only moved by upkeep and income, never by 60+ minerals.
    assert!(g.players()[0].stock.get(R::Minerals) >= before.0.get(R::Minerals));
    assert!(g.players()[1].stock.get(R::Minerals) >= before.1.get(R::Minerals));
}

#[test]
fn only_active_shade_at_l1_counts_and_energy_shortage_deactivates_it() {
    let mut g = game(1);
    g.satellites.insert(
        0,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::SolarShade,
            node: OrbitalNode::L1,
            arrival_turn: 1,
        },
    );
    g.satellites.insert(
        1,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::SolarShade,
            node: OrbitalNode::L2,
            arrival_turn: 1,
        },
    );
    g.satellites.insert(
        2,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::SolarShade,
            node: OrbitalNode::L1,
            arrival_turn: 50,
        },
    );
    idle(&mut g, 1);
    assert_eq!(g.players()[0].shade, orbit::SHADE_PER_SATELLITE);
    g.players[0].stock = g.players[0].stock.with(R::Water, 0);
    g.structures.remove(&base_of(&g, 0));
    let base0 = base_of(&g, 0);
    place(&mut g, 0, K::Habitat, base0);
    idle(&mut g, 1);
    assert!(g.players()[0].in_shortage);
    assert_eq!(g.players()[0].shade, 0);
}

#[test]
fn relay_at_l1_beams_credits_to_earth() {
    let mut g = game(1);
    g.satellites.insert(
        0,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::RelayPower,
            node: OrbitalNode::L1,
            arrival_turn: 1,
        },
    );
    let c0 = stock(&g, 0, R::Credits);
    idle(&mut g, 1);
    assert_eq!(stock(&g, 0, R::Credits), c0 + 20 + orbit::RELAY_CREDITS);
}

// ---------- climate ----------

#[test]
fn anomaly_uses_integer_arithmetic_and_shade_reduces_it() {
    let mut a = game(1);
    let mut b = a.clone();
    b.satellites.insert(
        0,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::SolarShade,
            node: OrbitalNode::L1,
            arrival_turn: 1,
        },
    );
    idle(&mut a, 1);
    idle(&mut b, 1);
    assert_eq!(a.anomaly(), ct::ANOMALY_START + ct::warming(1));
    assert_eq!(
        b.anomaly(),
        ct::ANOMALY_START + ct::warming(1) - orbit::SHADE_PER_SATELLITE
    );
}

#[test]
fn thresholds_fire_once_per_crossing_with_seeded_severity() {
    let mut g = game(1);
    g.anomaly = ct::THRESHOLDS[0] - 1;
    let e = run(&mut g, &[]);
    let hits: Vec<_> = e
        .iter()
        .filter(|x| matches!(x, Event::ClimateThreshold { .. }))
        .collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(g.climate_level(), 1);
    assert!(
        g.climate_penalty() >= ct::PENALTY_PER_LEVEL
            && g.climate_penalty() < ct::PENALTY_PER_LEVEL + i64::from(ct::SEVERITY_MAX)
    );
    let e = run(&mut g, &[]);
    assert!(
        !e.iter()
            .any(|x| matches!(x, Event::ClimateThreshold { .. })),
        "no repeat while above"
    );
    // Same seed, same history: same severity.
    let mut h = game(1);
    h.anomaly = ct::THRESHOLDS[0] - 1;
    run(&mut h, &[]);
    assert_eq!(g.climate_penalty(), h.climate_penalty());
    assert_eq!(g.state_hash(), {
        let mut k = game(1);
        k.anomaly = ct::THRESHOLDS[0] - 1;
        run(&mut k, &[]);
        run(&mut k, &[]);
        k.state_hash()
    });
}

#[test]
fn disaster_levels_cut_credits_income_and_can_ease() {
    let mut g = game(1);
    g.climate_level = 1;
    g.climate_penalty = 200;
    g.anomaly = ct::THRESHOLDS[0] + 100;
    let c0 = stock(&g, 0, R::Credits);
    run(&mut g, &[]);
    assert_eq!(stock(&g, 0, R::Credits), c0 + 16, "20 credits cut by 20 %");
    g.anomaly = ct::THRESHOLDS[0] - 200;
    let e = run(&mut g, &[]);
    assert!(e.contains(&Event::ClimateEased { level: 0 }));
    assert_eq!(g.climate_penalty(), 0);
}

/// Balance guard: with no shade at all the disasters arrive on a visible schedule.
#[test]
fn ignoring_the_climate_reaches_every_disaster_level() {
    let mut g = game(1);
    let mut first = [None; 3];
    for _ in 0..200 {
        run(&mut g, &[]);
        for (i, slot) in first.iter_mut().enumerate() {
            if slot.is_none() && usize::from(g.climate_level()) > i {
                *slot = Some(g.turn());
            }
        }
    }
    let [l1, l2, l3] = first.map(|t| t.expect("level reached"));
    eprintln!("disaster levels reached at turns {l1} {l2} {l3}");
    assert!((20..=60).contains(&l1), "level 1 at turn {l1}");
    assert!(l1 < l2 && l2 < l3);
    assert!(l3 <= 150, "level 3 at turn {l3}");
    assert!(g.climate_penalty() >= 3 * ct::PENALTY_PER_LEVEL);
}

#[test]
fn shares_sum_correctly_for_n_players() {
    for n in 1..=8usize {
        let q = crate::climate::quota(100, n);
        assert!(
            q * n as i64 >= ct::warming(100),
            "quotas cover the global need"
        );
        assert!((q - 1) * (n as i64) < ct::warming(100));
        assert_eq!(crate::climate::shadow_share_permille(100, n, q), 1000);
    }
}

#[test]
fn warming_is_bounded_and_monotonic() {
    let mut last = 0;
    for t in 1..400 {
        let w = ct::warming(t);
        assert!(w >= last && w <= 60);
        last = w;
    }
}

// ---------- goals ----------

fn done(g: &GameState, goal: GoalId) -> bool {
    g.players()[0].goals.is_done(goal)
}

#[test]
fn mass_driver_goal_needs_an_operational_driver() {
    let mut g = game(1);
    let t = site(&g, 0, K::MassDriver, &[]);
    give(
        &mut g,
        0,
        Stock::ZERO.with(R::Minerals, 1000).with(R::Credits, 1000),
    );
    let e = run(&mut g, &[sub(0, vec![build(K::MassDriver, t)])]);
    assert!(!done(&g, GoalId::MassDriver), "still under construction");
    assert!(!e.iter().any(|x| matches!(x, Event::GoalCompleted { .. })));
    idle(&mut g, 4);
    assert!(!done(&g, GoalId::MassDriver));
    let e = run(&mut g, &[]);
    assert!(done(&g, GoalId::MassDriver));
    assert!(e.contains(&Event::GoalCompleted {
        player: PlayerId(0),
        goal: GoalId::MassDriver
    }));
}

#[test]
fn closed_loop_streak_logic_with_forced_balances() {
    let mut g = game(1);
    // A base alone is negative in oxygen, water and food, so the streak stays at zero.
    idle(&mut g, 6);
    assert_eq!(g.players()[0].goals.closed_loop_streak, 0);
    assert!(!done(&g, GoalId::ClosedLoop));
    // Give the base positive balances by pretending producers: swap in surplus structures.
    let mut used = vec![];
    for kind in [
        K::IceMiner,
        K::IceMiner,
        K::Electrolyzer,
        K::Electrolyzer,
        K::Greenhouse,
        K::Greenhouse,
        K::SolarArray,
        K::SolarArray,
        K::SolarArray,
        K::SolarArray,
    ] {
        let s = site_any(&g, kind, &used);
        if let Some(s) = s {
            used.push(s);
            place(&mut g, 0, kind, s);
        }
    }
    g.players[0].stock = g.players[0].stock.saturating_add(
        &Stock::ZERO
            .with(R::Water, 900)
            .with(R::Oxygen, 900)
            .with(R::Food, 900),
    );
    let mut positive_turns = 0;
    for _ in 0..8 {
        idle(&mut g, 1);
        let n = g.players()[0].last_net;
        if rules::LIFE_SUPPORT.iter().all(|k| n.get(*k) > 0) {
            positive_turns += 1;
        }
    }
    if positive_turns >= 5 {
        assert!(done(&g, GoalId::ClosedLoop));
    }
}

/// Like `site` but ignores the build range (test setup only).
fn site_any(state: &GameState, kind: K, skip: &[HexCoord]) -> Option<HexCoord> {
    state
        .map()
        .coords()
        .into_iter()
        .filter(|c| !skip.contains(c) && !state.structures().contains_key(c))
        .filter(|c| {
            state
                .map()
                .get(*c)
                .is_some_and(|t| buildings::allowed_on(kind, t))
        })
        .min_by_key(|c| (c.distance(base_of(state, 0)), *c))
}

#[test]
fn closed_loop_directly_with_a_streak_and_a_cargo_arrival() {
    let mut g = game(1);
    g.players[0].goals.closed_loop_streak = 3;
    // Fake a positive balance by granting a huge supply of producers is overkill: evaluate via last_net instead.
    g.players[0].last_net = Stock::ZERO
        .with(R::Oxygen, 1)
        .with(R::Water, 1)
        .with(R::Food, 1)
        .with(R::Energy, 1);
    let mut ev = Vec::new();
    crate::goals::evaluate(&mut g, &mut ev);
    assert_eq!(g.players()[0].goals.closed_loop_streak, 4);
    // A cargo arrival this turn resets it.
    g.players[0].last_cargo_turn = Some(g.turn());
    crate::goals::evaluate(&mut g, &mut ev);
    assert_eq!(g.players()[0].goals.closed_loop_streak, 0);
    // Five clean turns complete the goal.
    g.players[0].last_cargo_turn = None;
    for _ in 0..5 {
        crate::goals::evaluate(&mut g, &mut ev);
    }
    assert!(done(&g, GoalId::ClosedLoop));
    assert!(ev.contains(&Event::GoalCompleted {
        player: PlayerId(0),
        goal: GoalId::ClosedLoop
    }));
    // Shortage also resets it (new game, since the goal latched).
    let mut h = game(1);
    h.players[0].goals.closed_loop_streak = 4;
    h.players[0].last_net = g.players[0].last_net;
    h.players[0].in_shortage = true;
    crate::goals::evaluate(&mut h, &mut ev);
    assert_eq!(h.players()[0].goals.closed_loop_streak, 0);
}

#[test]
fn shield_goal_needs_the_share_held_for_three_turns() {
    let mut g = game(2);
    let q = crate::climate::quota(g.turn(), 2);
    let mut ev = Vec::new();
    g.players[0].shade = q;
    crate::goals::evaluate(&mut g, &mut ev);
    crate::goals::evaluate(&mut g, &mut ev);
    assert!(!done(&g, GoalId::SolarShield));
    g.players[0].shade = q - 1; // flicker below 100 %
    crate::goals::evaluate(&mut g, &mut ev);
    assert_eq!(g.players()[0].goals.shield_streak, 0);
    g.players[0].shade = q;
    for _ in 0..ct::SHIELD_HOLD_TURNS {
        crate::goals::evaluate(&mut g, &mut ev);
    }
    assert!(done(&g, GoalId::SolarShield));
}

#[test]
fn shipyard_goal_counts_modules_only_at_lunar_orbit_or_l2() {
    let mut g = game(1);
    let mut ev = Vec::new();
    let add = |g: &mut GameState, id, node, arrival| {
        g.satellites.insert(
            id,
            Satellite {
                owner: PlayerId(0),
                kind: SatelliteKind::ShipyardModule,
                node,
                arrival_turn: arrival,
            },
        );
    };
    add(&mut g, 0, OrbitalNode::LunarOrbit, 1);
    add(&mut g, 1, OrbitalNode::L2, 1);
    add(&mut g, 2, OrbitalNode::L1, 1); // wrong place
    add(&mut g, 3, OrbitalNode::L2, 99); // still in flight
    crate::goals::evaluate(&mut g, &mut ev);
    assert!(!done(&g, GoalId::CislunarShipyard));
    add(&mut g, 4, OrbitalNode::LunarOrbit, 1);
    crate::goals::evaluate(&mut g, &mut ev);
    assert!(done(&g, GoalId::CislunarShipyard));
}

#[test]
fn finishing_all_goals_completes_phase_one_and_ties_share_the_pioneer_flag() {
    let mut g = game(3);
    let turn = g.turn();
    for p in 0..2 {
        for goal in [GoalId::ClosedLoop, GoalId::MassDriver, GoalId::SolarShield] {
            g.players[p].goals.complete(goal, turn);
        }
        g.players[p].goals.shield_streak = 9;
    }
    let mut ev = Vec::new();
    // Player 0 and 1 hold three goals and the shipyard modules are the last piece for both.
    for p in 0..2u8 {
        for i in 0..3 {
            g.satellites.insert(
                u32::from(p) * 10 + i,
                Satellite {
                    owner: PlayerId(p),
                    kind: SatelliteKind::ShipyardModule,
                    node: OrbitalNode::LunarOrbit,
                    arrival_turn: 1,
                },
            );
        }
    }
    crate::goals::evaluate(&mut g, &mut ev);
    assert_eq!(g.players()[0].phase, PlayerPhase::Phase1Complete);
    assert_eq!(g.players()[1].phase, PlayerPhase::Phase1Complete);
    assert_eq!(g.players()[2].phase, PlayerPhase::Phase1);
    assert_eq!(g.pioneers(), &[PlayerId(0), PlayerId(1)]);
    assert!(ev.contains(&Event::MartianPioneer {
        player: PlayerId(0)
    }));
    // A later finisher does not get the flag.
    for goal in GoalId::ALL {
        g.players[2].goals.complete(goal, turn + 5);
    }
    crate::goals::evaluate(&mut g, &mut ev);
    assert_eq!(g.pioneers().len(), 2);
}

// ---------- determinism ----------

#[test]
fn submission_arrival_order_does_not_matter() {
    let mut a = game(3);
    let mut b = a.clone();
    let subs: Vec<Submission> = (0..3u8)
        .map(|p| {
            let t = site(&a, p, K::Outpost, &[]);
            sub(
                p,
                vec![
                    build(K::Outpost, t),
                    build(K::Outpost, HexCoord::new(500, 500)),
                    Order::RequestCargo,
                ],
            )
        })
        .collect();
    let mut reversed = subs.clone();
    reversed.reverse();
    let ra = resolve_turn(&mut a, &subs).expect("a");
    let rb = resolve_turn(&mut b, &reversed).expect("b");
    assert_eq!(ra, rb);
    assert_eq!(a, b);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn malformed_submission_sets_leave_the_state_untouched() {
    let mut g = game(2);
    let snapshot = g.clone();
    assert_eq!(
        resolve_turn(&mut g, &[sub(9, vec![])]),
        Err(TurnError::UnknownPlayer(PlayerId(9)))
    );
    assert_eq!(
        resolve_turn(&mut g, &[sub(0, vec![]), sub(0, vec![])]),
        Err(TurnError::DuplicateSubmission(PlayerId(0)))
    );
    assert_eq!(g, snapshot);
}

#[test]
fn keys_are_unique_snake_case_and_stable() {
    let mut all: Vec<&str> = Vec::new();
    all.extend(buildings::ALL.iter().map(|k| k.key()));
    all.extend(R::ALL.iter().map(|k| k.key()));
    all.extend(GoalId::ALL.iter().map(|k| k.key()));
    all.extend(OrbitalNode::ALL.iter().map(|k| k.key()));
    all.extend(SatelliteKind::ALL.iter().map(|k| k.key()));
    all.extend(crate::Superpower::ALL.iter().map(|k| k.key()));
    // Keys are unique within their family; check each family separately.
    for fam in [
        buildings::ALL.iter().map(|k| k.key()).collect::<Vec<_>>(),
        R::ALL.iter().map(|k| k.key()).collect(),
        GoalId::ALL.iter().map(|k| k.key()).collect(),
        OrbitalNode::ALL.iter().map(|k| k.key()).collect(),
        SatelliteKind::ALL.iter().map(|k| k.key()).collect(),
        crate::Superpower::ALL.iter().map(|k| k.key()).collect(),
    ] {
        let set: std::collections::BTreeSet<_> = fam.iter().collect();
        assert_eq!(set.len(), fam.len());
    }
    for k in all {
        assert!(
            k.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{k}"
        );
    }
    assert_eq!(K::MassDriver.key(), "mass_driver");
    assert_eq!(RejectReason::OutOfRange.key(), "out_of_range");
    assert_eq!(PlayerPhase::Phase1Complete.key(), "phase1_complete");
}

#[test]
fn building_kinds_have_consistent_tables() {
    for k in buildings::ALL {
        assert_eq!(K::from_code(k.code()), Some(k));
        if buildings::is_orderable(k) {
            assert!(buildings::BUILDABLE.contains(&k));
            assert!(buildings::build_turns(k) >= 1);
        }
    }
    assert_eq!(buildings::BUILDABLE.len() + 1, buildings::ALL.len());
    for n in OrbitalNode::ALL {
        assert_eq!(OrbitalNode::from_code(n.code()), Some(n));
    }
    for s in SatelliteKind::ALL {
        assert_eq!(SatelliteKind::from_code(s.code()), Some(s));
    }
    for s in crate::Superpower::ALL {
        assert_eq!(crate::Superpower::from_code(s.code()), Some(s));
    }
}

/// Scripted 40-turn game with building, cargo, launches and climate. Any intentional change to rules,
/// ordering or generation changes the hash and must be called out when the constant is updated.
#[test]
fn golden_scripted_game_hash() {
    let mut g = game(3);
    for turn in 0..40u32 {
        let subs: Vec<Submission> = (0..3u8)
            .map(|p| {
                let mut orders = Vec::new();
                let schedule = [(0u32, K::SolarArray), (6, K::Factory), (12, K::Launchpad)];
                if let Some((_, kind)) = schedule.iter().copied().find(|(t, _)| *t == turn) {
                    let skip: Vec<HexCoord> = Vec::new();
                    if let Some(c) = g
                        .map()
                        .coords()
                        .into_iter()
                        .filter(|c| !skip.contains(c) && !g.structures().contains_key(c))
                        .filter(|c| {
                            g.map()
                                .get(*c)
                                .is_some_and(|t| buildings::allowed_on(kind, t))
                        })
                        .filter(|c| {
                            g.structures().values().any(|s| {
                                s.owner == PlayerId(p)
                                    && s.coord.distance(*c) <= rules::BUILD_MAX_RANGE
                            })
                        })
                        .min_by_key(|c| (c.distance(base_of(&g, p)), *c))
                    {
                        orders.push(build(kind, c));
                    }
                }
                if turn == 3 {
                    orders.push(Order::RequestCargo);
                }
                if turn >= 20 && turn % 5 == 0 {
                    orders.push(Order::Launch {
                        kind: SatelliteKind::SolarShade,
                        to: OrbitalNode::L1,
                    });
                }
                if turn == 2 {
                    orders.push(build(K::Outpost, HexCoord::new(-999, 7))); // always rejected
                }
                sub(p, orders)
            })
            .collect();
        resolve_turn(&mut g, &subs).expect("turn");
    }
    assert_eq!(g.turn(), 41);
    assert!(!g.satellites().is_empty(), "the script launches satellites");
    assert_eq!(g.state_hash(), GOLDEN_SCRIPTED_GAME);
}

const GOLDEN_SCRIPTED_GAME: u64 = 17_454_510_767_988_315_258;
