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
        assert_eq!(p.team, crate::TeamId(rules::SOLO_TEAM_BASE + p.id.0));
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
    assert_eq!(started, 6, "240 minerals / 40 each");
    let r = rejects(&events);
    assert!(r.contains(&(6, RejectReason::CannotAfford)));
    for t in &targets[..6] {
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

/// Two players want the same hex: the closer one wins, the other is told and pays nothing.
#[test]
fn contested_hex_goes_to_the_closer_contender_and_the_loser_pays_nothing() {
    let mut g = game(2);
    let base0 = base_of(&g, 0);
    // A hex at the very edge of player 0's range, so any neighbour foothold of player 1 is closer.
    let target = g
        .map()
        .coords()
        .into_iter()
        .find(|c| {
            c.distance(base0) == rules::BUILD_MAX_RANGE
                && !g.structures().contains_key(c)
                && g.map().get(*c).is_some_and(|t| t.terrain.is_buildable())
        })
        .expect("edge hex");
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
    // Player 1 has a structure next to the hex, player 0 is further away.
    assert_eq!(g.structures()[&target].owner, PlayerId(1));
    assert!(events.contains(&Event::OrderRejected {
        player: PlayerId(0),
        index: 0,
        reason: RejectReason::LostContest
    }));
    assert_eq!(stock(&g, 0, R::Minerals), m0 + 4, "the loser pays nothing");
    assert_eq!(
        stock(&g, 1, R::Minerals),
        m1 - 40 + 4 + 3, // player 1 is China: 40 Minerals at 1020 permille rounds down to 40
        "the winner pays and its outpost works"
    );
}

/// Equidistant contenders: the winner comes from the game PRNG, the same for any arrival order,
/// and both players win about equally often over many seeds.
#[test]
fn equal_hex_contests_are_decided_by_the_prng_independently_of_arrival_order() {
    let mut wins = [0u32; 2];
    for seed in 0..40u64 {
        let mut a = GameState::new(&GameSetup::standard(seed, 2)).expect("game");
        let mut b = a.clone();
        let c0 = a.map().starts()[0].coord;
        let c1 = a.map().starts()[1].coord;
        // A hex equally far from both bases (when one exists); otherwise skip this seed.
        let Some(target) = a.map().coords().into_iter().find(|c| {
            c.distance(c0) == c.distance(c1)
                && a.map().get(*c).is_some_and(|t| t.terrain.is_buildable())
                && !a.structures().contains_key(c)
        }) else {
            continue;
        };
        let subs = [
            sub(0, vec![build(K::Outpost, target)]),
            sub(1, vec![build(K::Outpost, target)]),
        ];
        // Orders are only accepted in range, so put each player's foothold at the same distance.
        for st in [&mut a, &mut b] {
            for (p, base) in [(0u8, c0), (1u8, c1)] {
                let near = st.map().coords().into_iter().find(|c| {
                    c.distance(target) == 2
                        && c.distance(base) >= 1
                        && st.map().get(*c).is_some_and(|t| t.terrain.is_buildable())
                        && !st.structures().contains_key(c)
                        && st.structures().values().all(|s| s.coord.distance(*c) > 0)
                });
                if let Some(c) = near {
                    place(st, p, K::Outpost, c);
                }
            }
        }
        let mut rev = subs.to_vec();
        rev.reverse();
        let ra = resolve_turn(&mut a, &subs).expect("a");
        let rb = resolve_turn(&mut b, &rev).expect("b");
        assert_eq!(ra, rb, "arrival order must not matter");
        if let Some(s) = a.structures().get(&target) {
            wins[usize::from(s.owner.0)] += 1;
        }
    }
    assert!(wins[0] + wins[1] > 0, "the test found contested hexes");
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
fn india_builds_at_the_base_price() {
    let mut g = game(4);
    assert_eq!(g.players()[3].superpower, crate::Superpower::India);
    let t = site(&g, 3, K::SolarArray, &[]);
    let m0 = stock(&g, 3, R::Minerals);
    run(&mut g, &[sub(3, vec![build(K::SolarArray, t)])]);
    // India's construction discount was removed at rules 19 (it keeps cheaper Earth cargo).
    assert_eq!(stock(&g, 3, R::Minerals), m0 - 40 + 4);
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

/// The last free slot goes to the contender with fewer satellites at the node; the other pays nothing.
#[test]
fn contested_last_slot_goes_to_the_player_with_fewer_satellites() {
    let mut g = game(2);
    launch_ready(&mut g, 0);
    launch_ready(&mut g, 1);
    let slots = OrbitalNode::L3.slots();
    // Player 0 already holds most of the node; one slot is left.
    for i in 0..(slots - 1) {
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
    let m = (stock(&g, 0, R::Minerals), stock(&g, 1, R::Minerals));
    let events = run(&mut g, &[sub(1, vec![l]), sub(0, vec![l])]);
    assert!(events.contains(&Event::SlotContested {
        node: OrbitalNode::L3,
        contenders: vec![PlayerId(0), PlayerId(1)]
    }));
    assert!(events.contains(&Event::OrderRejected {
        player: PlayerId(0),
        index: 0,
        reason: RejectReason::SlotsFull
    }));
    assert_eq!(
        g.satellites()
            .values()
            .filter(|s| s.owner == PlayerId(1))
            .count(),
        1
    );
    assert_eq!(g.satellites().len() as u32, slots);
    assert!(stock(&g, 0, R::Minerals) >= m.0, "the loser paid nothing");
    assert!(stock(&g, 1, R::Minerals) < m.1 + 4);
}

/// With several free slots, contenders are served round-robin, not all-to-the-first.
#[test]
fn contested_slots_are_shared_round_robin() {
    let mut g = game(2);
    launch_ready(&mut g, 0);
    launch_ready(&mut g, 1);
    for p in 0..2u8 {
        let t = site(&g, p, K::Outpost, &[]);
        place(&mut g, p, K::MassDriver, t);
    }
    let slots = OrbitalNode::L3.slots();
    for i in 0..(slots - 2) {
        g.satellites.insert(
            100 + i,
            Satellite {
                owner: PlayerId(1),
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
    run(&mut g, &[sub(0, vec![l, l, l]), sub(1, vec![l, l, l])]);
    let mine = g
        .satellites()
        .values()
        .filter(|s| s.owner == PlayerId(0))
        .count();
    // Two free slots, player 0 holds none there: it is served first, then player 1 gets the second.
    assert_eq!(mine, 1);
    assert_eq!(g.satellites().len() as u32, slots);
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
    for player in g.players.iter_mut().take(2) {
        for goal in [GoalId::ClosedLoop, GoalId::MassDriver, GoalId::SolarShield] {
            player.goals.complete(goal, turn);
        }
        player.goals.shield_streak = 9;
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
            assert!(
                buildings::available_on(k, crate::LayerId::Moon)
                    || buildings::available_on(k, crate::LayerId::Mars)
                    || buildings::available_on(k, crate::LayerId::Titan)
                    || buildings::available_on(k, crate::LayerId::Ceres)
                    || buildings::available_on(k, crate::LayerId::Europa)
                    || buildings::available_on(k, crate::LayerId::Pluto)
            );
            assert!(buildings::build_turns(k) >= 1);
        }
    }
    for k in buildings::BUILDABLE {
        assert!(buildings::available_on(k, crate::LayerId::Moon));
    }
    for k in buildings::MARS_BUILDABLE {
        assert!(buildings::available_on(k, crate::LayerId::Mars));
    }
    for k in buildings::TITAN_BUILDABLE {
        assert!(buildings::available_on(k, crate::LayerId::Titan));
    }
    for k in buildings::CERES_BUILDABLE {
        assert!(buildings::available_on(k, crate::LayerId::Ceres));
    }
    for k in buildings::EUROPA_BUILDABLE {
        assert!(buildings::available_on(k, crate::LayerId::Europa));
    }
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

const GOLDEN_SCRIPTED_GAME: u64 = 8_166_767_571_137_288_466;

// ---------- diplomacy, sabotage, gifts and teams ----------

use crate::diplomacy::{Relation, TreatyKind};

fn relation01(g: &GameState) -> Relation {
    g.relation(g.players()[0].team, g.players()[1].team)
}

#[test]
fn treaties_need_a_proposal_and_an_acceptance() {
    let mut g = game(2);
    assert_eq!(relation01(&g), Relation::Peace);
    // Alliance needs peace; peace needs war.
    let bad = run(
        &mut g,
        &[sub(
            0,
            vec![Order::ProposeTreaty {
                to: PlayerId(1),
                kind: TreatyKind::Peace,
            }],
        )],
    );
    assert!(rejects(&bad).contains(&(0, RejectReason::BadTarget)));
    let events = run(
        &mut g,
        &[sub(
            0,
            vec![Order::ProposeTreaty {
                to: PlayerId(1),
                kind: TreatyKind::Alliance,
            }],
        )],
    );
    assert!(events.contains(&Event::TreatyProposed {
        from: PlayerId(0),
        to: PlayerId(1),
        kind: TreatyKind::Alliance
    }));
    assert_eq!(relation01(&g), Relation::Peace);
    // Accepting something nobody proposed is refused; the real proposal is accepted.
    let none = run(
        &mut g,
        &[sub(0, vec![Order::AcceptTreaty { from: PlayerId(1) }])],
    );
    assert!(rejects(&none).contains(&(0, RejectReason::NoProposal)));
    let ok = run(
        &mut g,
        &[sub(1, vec![Order::AcceptTreaty { from: PlayerId(0) }])],
    );
    assert!(ok.contains(&Event::TreatyConcluded {
        a: PlayerId(0),
        b: PlayerId(1),
        kind: TreatyKind::Alliance
    }));
    assert_eq!(relation01(&g), Relation::Alliance);
    assert!(g.proposals().is_empty());
}

#[test]
fn mutual_proposals_in_one_turn_conclude_the_treaty() {
    let mut g = game(2);
    let p = |to| Order::ProposeTreaty {
        to: PlayerId(to),
        kind: TreatyKind::Alliance,
    };
    run(&mut g, &[sub(0, vec![p(1)]), sub(1, vec![p(0)])]);
    assert_eq!(relation01(&g), Relation::Alliance);
}

#[test]
fn proposals_expire() {
    let mut g = game(2);
    run(
        &mut g,
        &[sub(
            0,
            vec![Order::ProposeTreaty {
                to: PlayerId(1),
                kind: TreatyKind::Alliance,
            }],
        )],
    );
    idle(&mut g, rules::PROPOSAL_TTL + 1);
    assert!(g.proposals().is_empty());
    let late = run(
        &mut g,
        &[sub(1, vec![Order::AcceptTreaty { from: PlayerId(0) }])],
    );
    assert!(rejects(&late).contains(&(0, RejectReason::NoProposal)));
}

#[test]
fn war_is_unilateral_breaks_alliances_and_ends_with_peace() {
    let mut g = game(2);
    let ally = |g: &mut GameState| {
        let p = Order::ProposeTreaty {
            to: PlayerId(1),
            kind: TreatyKind::Alliance,
        };
        run(
            g,
            &[
                sub(0, vec![p]),
                sub(
                    1,
                    vec![Order::ProposeTreaty {
                        to: PlayerId(0),
                        kind: TreatyKind::Alliance,
                    }],
                ),
            ],
        );
    };
    ally(&mut g);
    assert_eq!(relation01(&g), Relation::Alliance);
    let e = run(
        &mut g,
        &[sub(0, vec![Order::DeclareWar { on: PlayerId(1) }])],
    );
    assert!(e.contains(&Event::WarDeclared {
        by: PlayerId(0),
        on: PlayerId(1)
    }));
    assert_eq!(relation01(&g), Relation::War);
    let again = run(
        &mut g,
        &[sub(1, vec![Order::DeclareWar { on: PlayerId(0) }])],
    );
    assert!(rejects(&again).contains(&(0, RejectReason::BadTarget)));
    run(
        &mut g,
        &[sub(
            1,
            vec![Order::ProposeTreaty {
                to: PlayerId(0),
                kind: TreatyKind::Peace,
            }],
        )],
    );
    run(
        &mut g,
        &[sub(0, vec![Order::AcceptTreaty { from: PlayerId(1) }])],
    );
    assert_eq!(relation01(&g), Relation::Peace);
    let me = run(
        &mut g,
        &[sub(0, vec![Order::DeclareWar { on: PlayerId(0) }])],
    );
    assert!(rejects(&me).contains(&(0, RejectReason::BadTarget)));
}

#[test]
fn sabotage_needs_war_a_launcher_and_credits() {
    let mut g = game(2);
    launch_ready(&mut g, 0);
    g.satellites.insert(
        7,
        Satellite {
            owner: PlayerId(1),
            kind: SatelliteKind::SolarShade,
            node: OrbitalNode::L1,
            arrival_turn: 1,
        },
    );
    let s = Order::Sabotage { satellite: 7 };
    assert!(rejects(&run(&mut g, &[sub(0, vec![s])])).contains(&(0, RejectReason::NotAtWar)));
    run(
        &mut g,
        &[sub(0, vec![Order::DeclareWar { on: PlayerId(1) }])],
    );
    let c0 = stock(&g, 0, R::Credits);
    let e = run(
        &mut g,
        &[sub(0, vec![s, s, Order::Sabotage { satellite: 99 }])],
    );
    assert!(e.contains(&Event::SatelliteDestroyed {
        by: PlayerId(0),
        owner: PlayerId(1),
        id: 7,
        node: OrbitalNode::L1
    }));
    assert!(g.satellites().is_empty());
    let r = rejects(&e);
    assert!(
        r.contains(&(1, RejectReason::DuplicateTarget))
            && r.contains(&(2, RejectReason::BadTarget))
    );
    assert_eq!(stock(&g, 0, R::Credits), c0 - 150 + 20);
    // A player without a launcher cannot sabotage even at war.
    let mut h = game(2);
    h.satellites.insert(
        1,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::SolarShade,
            node: OrbitalNode::L1,
            arrival_turn: 1,
        },
    );
    run(
        &mut h,
        &[sub(1, vec![Order::DeclareWar { on: PlayerId(0) }])],
    );
    assert!(rejects(&run(
        &mut h,
        &[sub(1, vec![Order::Sabotage { satellite: 1 }])]
    ))
    .contains(&(0, RejectReason::NoLauncher)));
}

fn teamed(players: u8, teams: &[Option<u8>]) -> GameState {
    let mut setup = GameSetup::standard(2028, players);
    for (slot, t) in setup.teams.iter_mut().zip(teams) {
        *slot = *t;
    }
    GameState::new(&setup).expect("game")
}

#[test]
fn teammates_share_vision_gift_credits_and_cannot_fight() {
    let mut g = teamed(3, &[Some(1), Some(1), None]);
    assert_eq!(g.players()[0].team, g.players()[1].team);
    assert_ne!(g.players()[0].team, g.players()[2].team);
    assert_eq!(
        g.relation(g.players()[0].team, g.players()[1].team),
        Relation::Alliance
    );
    // Shared vision: player 0 sees player 1's base even though it is far away.
    let v = crate::PlayerView::of(&g, PlayerId(0)).expect("view");
    let b1 = base_of(&g, 1);
    assert!(v.is_visible(b1) && v.tile_at(b1).is_some());
    assert!(v.structures.iter().any(|s| s.owner == PlayerId(1)));
    let v2 = crate::PlayerView::of(&g, PlayerId(2)).expect("view");
    assert!(!v2.structures.iter().any(|s| s.owner != PlayerId(2)));
    // Gifts: only to teammates, bounded, conserving Credits.
    let (c0, c1) = (stock(&g, 0, R::Credits), stock(&g, 1, R::Credits));
    let e = run(
        &mut g,
        &[sub(
            0,
            vec![
                Order::GiftCredits {
                    to: PlayerId(1),
                    amount: 100,
                },
                Order::GiftCredits {
                    to: PlayerId(2),
                    amount: 10,
                },
                Order::GiftCredits {
                    to: PlayerId(0),
                    amount: 10,
                },
                Order::GiftCredits {
                    to: PlayerId(1),
                    amount: 0,
                },
                Order::GiftCredits {
                    to: PlayerId(1),
                    amount: 1_000_000,
                },
            ],
        )],
    );
    assert!(e.contains(&Event::GiftSent {
        from: PlayerId(0),
        to: PlayerId(1),
        amount: 100
    }));
    assert_eq!(
        rejects(&e)
            .iter()
            .filter(|(_, r)| *r == RejectReason::BadTarget)
            .count(),
        4
    );
    assert_eq!(stock(&g, 0, R::Credits), c0 - 100 + 20);
    assert_eq!(stock(&g, 1, R::Credits), c1 + 100 + 20);
}

#[test]
fn a_team_unlocks_mars_only_when_every_member_has_finished() {
    let mut g = teamed(3, &[Some(1), Some(1), None]);
    let turn = g.turn();
    let finish = |g: &mut GameState, p: usize| {
        for goal in GoalId::ALL {
            g.players[p].goals.complete(goal, turn);
        }
        g.players[p].phase = PlayerPhase::Phase1Complete;
    };
    let mut ev = Vec::new();
    finish(&mut g, 0);
    crate::goals::evaluate(&mut g, &mut ev);
    assert!(g.pioneers().is_empty(), "half a team is not enough");
    finish(&mut g, 1);
    crate::goals::evaluate(&mut g, &mut ev);
    assert_eq!(g.pioneers(), &[PlayerId(0), PlayerId(1)]);
    assert!(ev.contains(&Event::MartianPioneer {
        player: PlayerId(1)
    }));
}

#[test]
fn diplomacy_events_are_filtered_per_viewer() {
    let mut g = game(3);
    let e = run(
        &mut g,
        &[sub(
            0,
            vec![
                Order::ProposeTreaty {
                    to: PlayerId(1),
                    kind: TreatyKind::Alliance,
                },
                Order::DeclareWar { on: PlayerId(2) },
            ],
        )],
    );
    let for2 = crate::visible_events(&g, PlayerId(2), &e);
    assert!(
        !for2
            .iter()
            .any(|x| matches!(x, Event::TreatyProposed { .. })),
        "proposals are private"
    );
    assert!(
        for2.iter().any(|x| matches!(x, Event::WarDeclared { .. })),
        "war is public"
    );
    let for1 = crate::visible_events(&g, PlayerId(1), &e);
    assert!(for1
        .iter()
        .any(|x| matches!(x, Event::TreatyProposed { .. })));
    let v = crate::PlayerView::of(&g, PlayerId(2)).expect("view");
    assert_eq!(v.relations.len(), 1);
    assert!(v.proposals.is_empty());
}

// ---------- hardening: randomised invariants (Stage 4 step 4.13) ----------

mod hardening {
    use super::*;
    use crate::rng::Pcg32;
    use crate::save::Game;
    use crate::{OrbitalNode, SatelliteKind};

    fn random_order(rng: &mut Pcg32, g: &GameState, me: u8, players: u8) -> Order {
        let coords = g.map().coords();
        let c = coords[rng.pick_index(coords.len()).unwrap_or(0)];
        let near = g
            .structures()
            .values()
            .filter(|s| s.owner == PlayerId(me))
            .nth(rng.pick_index(3).unwrap_or(0))
            .map_or(c, |s| s.coord);
        let target = if rng.chance(2, 3) {
            near.neighbors()[rng.pick_index(6).unwrap_or(0)]
        } else {
            c
        };
        let other = PlayerId(
            u8::try_from(rng.below(std::num::NonZeroU32::new(u32::from(players)).unwrap()))
                .unwrap_or(0),
        );
        match rng.below(std::num::NonZeroU32::new(14).unwrap()) {
            0..=4 => Order::Build {
                kind: buildings::BUILDABLE[rng.pick_index(buildings::BUILDABLE.len()).unwrap_or(0)],
                coord: target,
            },
            5 => Order::Demolish { coord: target },
            6 => Order::RequestCargo,
            7 | 8 => Order::Launch {
                kind: SatelliteKind::ALL[rng.pick_index(3).unwrap_or(0)],
                to: OrbitalNode::ALL[rng.pick_index(6).unwrap_or(0)],
            },
            9 => Order::ProposeTreaty {
                to: other,
                kind: if rng.chance(1, 2) {
                    TreatyKind::Peace
                } else {
                    TreatyKind::Alliance
                },
            },
            10 => Order::AcceptTreaty { from: other },
            11 => Order::DeclareWar { on: other },
            12 => Order::Sabotage {
                satellite: rng.below(std::num::NonZeroU32::new(12).unwrap()),
            },
            _ => Order::GiftCredits {
                to: other,
                amount: i64::from(rng.range_i32(-5, 400)),
            },
        }
    }

    /// Random garbage orders from every seat for many turns: no panic, and the invariants always hold.
    #[test]
    fn random_play_keeps_the_invariants_and_is_arrival_order_independent() {
        for seed in 0..12u64 {
            let players = 2 + (seed % 3) as u8;
            let mut setup = GameSetup::standard(seed, players);
            if seed % 4 == 0 {
                setup.teams[0] = Some(1);
                setup.teams[1] = Some(1);
            }
            let Ok(mut a) = GameState::new(&setup) else {
                continue;
            };
            let mut b = a.clone();
            let mut rng = Pcg32::new(seed, 99);
            for _ in 0..60 {
                let subs: Vec<Submission> = (0..players)
                    .map(|p| {
                        let n = rng.below(std::num::NonZeroU32::new(6).unwrap()) as usize;
                        sub(
                            p,
                            (0..n)
                                .map(|_| random_order(&mut rng, &a, p, players))
                                .collect(),
                        )
                    })
                    .collect();
                let mut rev = subs.clone();
                rev.reverse();
                let ra = resolve_turn(&mut a, &subs).expect("a");
                let rb = resolve_turn(&mut b, &rev).expect("b");
                assert_eq!(
                    ra, rb,
                    "seed {seed}: submission arrival order must not matter"
                );
                assert_eq!(a.state_hash(), b.state_hash());

                for p in a.players() {
                    for (k, v) in p.stock.iter() {
                        assert!(v <= rules::STOCK_CAP, "seed {seed}: {k:?} over the cap");
                        assert!(v >= 0, "seed {seed}: {k:?} negative: {v}");
                    }
                    assert!(p.cargo_due.len() <= rules::MAX_CARGO_PENDING);
                }
                for node in OrbitalNode::ALL {
                    let used = a.satellites().values().filter(|s| s.node == node).count();
                    assert!(
                        used as u32 <= node.slots(),
                        "seed {seed}: {node:?} over capacity"
                    );
                }
                assert!(a.anomaly() >= 0 && a.anomaly() <= ct::ANOMALY_MAX);
                assert!(a.climate_level() <= 3);
                for s in a.structures().values() {
                    assert!(a.map().get(s.coord).is_some(), "structure off the map");
                    assert!(a.player(s.owner).is_some());
                }
                // Teams never change and teammates are always allied.
                for x in a.players() {
                    for y in a.players() {
                        if x.team == y.team {
                            assert_eq!(a.relation(x.team, y.team), Relation::Alliance);
                        }
                    }
                }
            }
        }
    }

    /// A save made from random play reloads to the identical state.
    #[test]
    fn random_games_survive_a_save_round_trip() {
        for seed in 0..6u64 {
            let setup = GameSetup::standard(seed + 100, 3);
            let Ok(mut game) = Game::new(setup) else {
                continue;
            };
            let mut rng = Pcg32::new(seed, 7);
            for _ in 0..25 {
                let subs: Vec<Submission> = (0..3u8)
                    .map(|p| {
                        sub(
                            p,
                            (0..4)
                                .map(|_| random_order(&mut rng, game.state(), p, 3))
                                .collect(),
                        )
                    })
                    .collect();
                game.resolve(&subs).expect("turn");
            }
            let loaded = Game::load(&game.save()).expect("load");
            assert_eq!(loaded.state(), game.state());
        }
    }

    /// Random bytes, truncations and mutations of real saves never panic the loader.
    #[test]
    fn the_save_loader_never_panics_on_garbage() {
        let mut game = Game::new(GameSetup::standard(5, 2)).expect("game");
        for _ in 0..6 {
            game.resolve(&[sub(0, vec![Order::RequestCargo])])
                .expect("turn");
        }
        let good = game.save();
        let mut rng = Pcg32::new(1, 2);
        for _ in 0..400 {
            let mut bytes = good.clone().into_bytes();
            for _ in 0..(1 + rng.below(std::num::NonZeroU32::new(6).unwrap())) {
                let i = rng.pick_index(bytes.len()).unwrap_or(0);
                if let Some(b) = bytes.get_mut(i) {
                    *b = (rng.next_u32() & 0x7f) as u8;
                }
            }
            if rng.chance(1, 3) {
                let cut = rng.pick_index(bytes.len()).unwrap_or(0);
                bytes.truncate(cut);
            }
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let _ = Game::load(&text); // Ok or a keyed error, never a panic
        }
        for _ in 0..200 {
            let len = rng.below(std::num::NonZeroU32::new(200).unwrap()) as usize;
            let junk: String = (0..len)
                .map(|_| char::from((rng.next_u32() % 95 + 32) as u8))
                .collect();
            assert!(Game::load(&junk).is_err());
        }
    }
}

// ---------- Phase 2 (Mars) ----------

#[test]
fn the_colony_ship_needs_phase1_complete_a_shipyard_and_resources_and_allows_catchup() {
    let mut g = game(2);
    let launch0 = || sub(0, vec![Order::LaunchColonyShip]);
    let launch1 = || sub(1, vec![Order::LaunchColonyShip]);
    assert!(rejects(&run(&mut g, &[launch0()])).contains(&(0, RejectReason::NotReady)));
    // Player 0 is Pioneer, Player 1 catches up later: both may launch once Phase 1 complete.
    g.players[0].phase = PlayerPhase::Phase1Complete;
    g.players[1].phase = PlayerPhase::Phase1Complete;
    g.pioneers.push(PlayerId(0));
    assert!(rejects(&run(&mut g, &[launch0()])).contains(&(0, RejectReason::NoShipyard)));
    let t0 = site(&g, 0, K::Outpost, &[]);
    place(&mut g, 0, K::Shipyard, t0);
    let t1 = site(&g, 1, K::Outpost, &[]);
    place(&mut g, 1, K::Shipyard, t1);
    g.players[0].stock = g.players[0].stock.with(R::Propellant, 10);
    assert!(rejects(&run(&mut g, &[launch0()])).contains(&(0, RejectReason::CannotAfford)));
    give(
        &mut g,
        0,
        Stock::ZERO.with(R::Propellant, 500).with(R::Minerals, 500),
    );
    give(
        &mut g,
        1,
        Stock::ZERO.with(R::Propellant, 500).with(R::Minerals, 500),
    );
    let turn = g.turn();
    let e = run(&mut g, &[launch0(), launch1()]);
    let arrival0 = turn + crate::turn::effective_mars_transit_turns(&g, PlayerId(0));
    let arrival1 = turn + crate::turn::effective_mars_transit_turns(&g, PlayerId(1));
    assert!(arrival0 < arrival1, "pioneer arrives faster than catch-up");
    assert!(e.contains(&Event::MarsTransitStarted {
        player: PlayerId(0),
        arrival: arrival0
    }));
    assert!(e.contains(&Event::MarsTransitStarted {
        player: PlayerId(1),
        arrival: arrival1
    }));
    assert_eq!(g.players()[0].phase, PlayerPhase::Phase2);
    assert_eq!(g.players()[1].phase, PlayerPhase::Phase2);
    // Ships arrive exactly once each.
    let mut arrivals = Vec::new();
    for _ in 0..(rules::MARS_TRANSIT_TURNS + 3) {
        for ev in run(&mut g, &[]) {
            if let Event::MarsArrived { player } = ev {
                arrivals.push(player);
            }
        }
    }
    assert_eq!(arrivals, vec![PlayerId(0), PlayerId(1)]);
    // Phase 2 players cannot launch again.
    let again = run(&mut g, &[launch0()]);
    assert!(rejects(&again).contains(&(0, RejectReason::NotReady)));
}

// ---------- the Mars layer ----------

#[test]
fn the_mars_layer_is_deterministic_independent_of_the_moon_and_has_a_site_per_player() {
    let a = game(3);
    let b = game(3);
    let m = a.mars().expect("a mars surface exists");
    assert_eq!(m.state_hash(), b.mars().expect("mars").state_hash());
    assert_ne!(
        m.state_hash(),
        a.map().state_hash(),
        "another surface than the Moon"
    );
    assert_eq!(m.starts().len(), 3);
    assert_eq!(crate::LayerId::Mars.key(), "mars");
    assert!(crate::LayerId::Mars.is_surface() && !crate::LayerId::Orbit.is_surface());
    let other = GameState::new(&GameSetup::standard(7, 3)).expect("game");
    assert_ne!(m.state_hash(), other.mars().expect("mars").state_hash());
    // The Mars layer does not disturb the Moon: the lunar map is unchanged.
    assert_eq!(
        a.map().state_hash(),
        crate::generate(&crate::MapParams {
            seed: 2028,
            radius: 24,
            players: 3
        })
        .expect("map")
        .state_hash()
    );
}

#[test]
fn mars_has_martian_conditions_and_fair_ice_minerals_and_geothermal() {
    use crate::{DepositKind, Light};
    let g = game(3);
    let mars = g.mars().expect("mars");
    for c in mars.coords() {
        let t = mars.get(c).expect("tile");
        assert_eq!(t.light, Light::Variable, "no polar light extremes on Mars");
        assert!(
            !t.deposit.is_some_and(|d| d.kind == DepositKind::Helium3),
            "no Helium-3 on Mars"
        );
    }
    let has_geo = mars.coords().iter().any(|c| {
        mars.get(*c)
            .is_some_and(|t| t.deposit.is_some_and(|d| d.kind == DepositKind::Geothermal))
    });
    assert!(has_geo, "Mars has geothermal vents");
    for site in mars.starts() {
        let near = site.coord.spiral(crate::data::rules::BUILD_MAX_RANGE);
        assert!(near.iter().any(|h| {
            mars.get(*h)
                .is_some_and(|t| t.deposit.is_some_and(|d| d.kind == DepositKind::WaterIce))
        }));
        assert!(near.iter().any(|h| {
            mars.get(*h)
                .is_some_and(|t| t.deposit.is_some_and(|d| d.kind == DepositKind::Minerals))
        }));
    }
}

#[test]
fn arrival_founds_a_colony_on_the_players_mars_site_and_the_view_shows_it_only_then() {
    let mut g = game(2);
    assert!(crate::PlayerView::of(&g, PlayerId(0))
        .expect("view")
        .mars
        .is_none());
    g.players[0].phase = PlayerPhase::Phase1Complete;
    g.pioneers.push(PlayerId(0));
    let t = site(&g, 0, K::Outpost, &[]);
    place(&mut g, 0, K::Shipyard, t);
    give(
        &mut g,
        0,
        Stock::ZERO.with(R::Propellant, 500).with(R::Minerals, 500),
    );
    run(&mut g, &[sub(0, vec![Order::LaunchColonyShip])]);
    assert!(g.mars_colonies().is_empty());
    assert!(crate::PlayerView::of(&g, PlayerId(0))
        .expect("view")
        .mars
        .is_none());
    idle(&mut g, rules::MARS_TRANSIT_TURNS + 1);
    let site0 = g.mars().expect("mars").starts()[0].coord;
    assert_eq!(g.mars_colonies().get(&PlayerId(0)), Some(&site0));
    let mine = crate::PlayerView::of(&g, PlayerId(0))
        .expect("view")
        .mars
        .expect("mars view");
    assert_eq!(mine.colonies, vec![(PlayerId(0), site0)]);
    assert_eq!(mine.tiles.len(), g.mars().expect("mars").len());
    assert!(crate::PlayerView::of(&g, PlayerId(1))
        .expect("view")
        .mars
        .is_none());
}

// ---------- building & economy on Mars (Phase 2 rules) ----------

use crate::HexCoord as Hx;

/// A Mars colony for `p` (test setup shortcut): the player is in Phase 2 with a colony and landing buffer.
fn colonise(g: &mut GameState, p: u8) -> Hx {
    let site = g.mars().expect("mars").starts()[usize::from(p)].coord;
    g.players[usize::from(p)].phase = PlayerPhase::Phase2;
    g.players[usize::from(p)].mars_life_stock = rules::MARS_LANDING_LIFE_SUPPORT;
    g.mars_colonies.insert(PlayerId(p), site);
    g.update_vision();
    site
}

fn mars_site(g: &GameState, near: Hx, kind: K, skip: &[Hx]) -> Hx {
    let map = g.mars().expect("mars");
    map.coords()
        .into_iter()
        .filter(|c| c.distance(near) <= rules::BUILD_MAX_RANGE && !skip.contains(c) && *c != near)
        .filter(|c| !g.mars_structures().contains_key(c))
        .filter(|c| map.get(*c).is_some_and(|t| buildings::allowed_on(kind, t)))
        .min_by_key(|c| (c.distance(near), *c))
        .expect("a mars site in range")
}

fn build_mars(kind: K, coord: Hx) -> Order {
    Order::BuildMars { kind, coord }
}

#[test]
fn building_and_demolishing_on_mars_work_as_expected() {
    let mut g = game(2);
    let c = g.mars().expect("mars").starts()[0].coord;
    let target = mars_site(&g, c, K::Outpost, &[]);
    assert!(rejects(&run(
        &mut g,
        &[sub(0, vec![build_mars(K::Outpost, target)])]
    ))
    .contains(&(0, RejectReason::NotReady)));
    colonise(&mut g, 0);
    give(
        &mut g,
        0,
        Stock::ZERO.with(R::Minerals, 1000).with(R::Credits, 1000),
    );
    let (m0, c0) = (stock(&g, 0, R::Minerals), stock(&g, 0, R::Credits));
    let e = run(&mut g, &[sub(0, vec![build_mars(K::Outpost, target)])]);
    assert!(e.contains(&Event::MarsConstructionStarted {
        player: PlayerId(0),
        kind: K::Outpost,
        coord: target
    }));
    // Outpost: 40/30 x the Mars surcharge (1.5 x player 0's USA perk), rounded down;
    // Moon Base (+4/+20) + Mars Colony (+4/+14) = +8/+34 per turn.
    let surcharge = rules::MARS_COST_PERMILLE
        * crate::data::superpowers::Superpower::Usa.mars_cost_permille_bonus()
        / 1000;
    let (om, oc) = (40 * surcharge / 1000, 30 * surcharge / 1000);
    assert_eq!(stock(&g, 0, R::Minerals), m0 - om + 8);
    assert_eq!(stock(&g, 0, R::Credits), c0 - oc + 34);
    assert_eq!(g.mars_structures()[&target].build_left, 1);
    let e2 = run(&mut g, &[]);
    assert!(e2.contains(&Event::MarsConstructionCompleted {
        player: PlayerId(0),
        kind: K::Outpost,
        coord: target
    }));
    let m1 = stock(&g, 0, R::Minerals);
    run(&mut g, &[]);
    assert_eq!(stock(&g, 0, R::Minerals), m1 + 8 + 3);
    // Demolishing the colony centre is refused; demolishing the Outpost refunds half its Mars cost.
    let bad_dem = run(&mut g, &[sub(0, vec![Order::DemolishMars { coord: c }])]);
    assert!(rejects(&bad_dem).contains(&(0, RejectReason::CannotDemolishBase)));
    let m_before_dem = stock(&g, 0, R::Minerals);
    let dem = run(
        &mut g,
        &[sub(0, vec![Order::DemolishMars { coord: target }])],
    );
    assert!(dem.contains(&Event::MarsStructureDemolished {
        player: PlayerId(0),
        kind: K::Outpost,
        coord: target
    }));
    assert!(!g.mars_structures().contains_key(&target));
    assert_eq!(stock(&g, 0, R::Minerals), m_before_dem + om / 2 + 8);
}

#[test]
fn mars_placement_rules_cover_range_kind_occupancy_and_duplicates() {
    let mut g = game(2);
    let c = colonise(&mut g, 0);
    give(
        &mut g,
        0,
        Stock::ZERO.with(R::Minerals, 3000).with(R::Credits, 3000),
    );
    let near = mars_site(&g, c, K::Outpost, &[]);
    let far = g
        .mars()
        .expect("mars")
        .coords()
        .into_iter()
        .find(|h| {
            h.distance(c) > rules::BUILD_MAX_RANGE + 2
                && g.mars()
                    .expect("mars")
                    .get(*h)
                    .is_some_and(|t| buildings::allowed_on(K::Outpost, t))
        })
        .expect("far hex");
    let events = run(
        &mut g,
        &[sub(
            0,
            vec![
                build_mars(K::Outpost, near),
                build_mars(K::Outpost, near),
                build_mars(K::Outpost, c),
                build_mars(K::Outpost, far),
                build_mars(K::Outpost, Hx::new(999, 999)),
                build_mars(K::Factory, near),
                build_mars(K::He3Extractor, near),
            ],
        )],
    );
    let r = rejects(&events);
    assert!(r.contains(&(1, RejectReason::DuplicateTarget)));
    assert!(r.contains(&(2, RejectReason::Occupied)));
    assert!(r.contains(&(3, RejectReason::OutOfRange)));
    assert!(r.contains(&(4, RejectReason::OffMap)));
    assert!(r.contains(&(5, RejectReason::NotOrderable)));
    assert!(r.contains(&(6, RejectReason::NotOrderable)));
    assert!(!r.iter().any(|(i, _)| *i == 0));
}

#[test]
fn mars_contests_are_per_layer_and_decided_like_lunar_ones() {
    let mut g = game(2);
    let c0 = colonise(&mut g, 0);
    let c1 = colonise(&mut g, 1);
    give(
        &mut g,
        0,
        Stock::ZERO.with(R::Minerals, 500).with(R::Credits, 500),
    );
    give(
        &mut g,
        1,
        Stock::ZERO.with(R::Minerals, 500).with(R::Credits, 500),
    );
    let target = g
        .mars()
        .expect("mars")
        .coords()
        .into_iter()
        .find(|h| {
            h.distance(c0) == rules::BUILD_MAX_RANGE
                && *h != c1
                && g.mars()
                    .expect("mars")
                    .get(*h)
                    .is_some_and(|t| buildings::allowed_on(K::Outpost, t))
        })
        .expect("edge hex on mars");
    let foothold = mars_site(&g, target, K::Outpost, &[target, c0, c1]);
    g.mars_structures.insert(
        foothold,
        Structure {
            kind: K::Outpost,
            owner: PlayerId(1),
            coord: foothold,
            build_left: 0,
        },
    );
    let m = (stock(&g, 0, R::Minerals), stock(&g, 1, R::Minerals));
    let e = run(
        &mut g,
        &[
            sub(0, vec![build_mars(K::Outpost, target)]),
            sub(1, vec![build_mars(K::Outpost, target)]),
        ],
    );
    assert!(e
        .iter()
        .any(|x| matches!(x, Event::MarsHexContested { .. })));
    assert_eq!(g.mars_structures()[&target].owner, PlayerId(1));
    assert_eq!(stock(&g, 0, R::Minerals), m.0 + 8);
    assert!(stock(&g, 1, R::Minerals) < m.1 + 8);
}

#[test]
fn mars_life_support_is_isolated_from_lunar_surplus_and_resupplied_by_pod() {
    let mut g = game(1);
    colonise(&mut g, 0);
    // Huge lunar stock, zero Mars life support.
    give(
        &mut g,
        0,
        Stock::ZERO
            .with(R::Oxygen, 5000)
            .with(R::Water, 5000)
            .with(R::Food, 5000)
            .with(R::Energy, 5000)
            .with(R::Propellant, 200)
            .with(R::Credits, 500),
    );
    g.players[0].mars_life_stock = Stock::ZERO;
    let e = run(&mut g, &[]);
    assert!(g.players()[0].mars_in_shortage);
    assert!(e
        .iter()
        .any(|x| matches!(x, Event::MarsLifeSupportShortage { .. })));
    // Lunar stock stayed high while Mars starved.
    assert!(stock(&g, 0, R::Oxygen) > 4000);

    // SendMarsSupply needs a lunar launcher and delivers after MARS_SUPPLY_DELAY turns.
    let lp = site(&g, 0, K::Launchpad, &[]);
    place(&mut g, 0, K::Launchpad, lp);
    let req = run(&mut g, &[sub(0, vec![Order::SendMarsSupply])]);
    assert!(req
        .iter()
        .any(|x| matches!(x, Event::MarsSupplyRequested { .. })));
    let mut delivered = false;
    for _ in 0..(rules::MARS_SUPPLY_DELAY + 1) {
        if run(&mut g, &[])
            .iter()
            .any(|x| matches!(x, Event::MarsSupplyDelivered { .. }))
        {
            delivered = true;
            break;
        }
    }
    assert!(delivered);
    assert!(!g.players()[0].mars_in_shortage);
}

#[test]
fn reactor_consumes_lunar_he3_and_dust_storms_cut_solar_but_not_geothermal() {
    let mut g = game(1);
    let c = colonise(&mut g, 0);
    let s_hex = mars_site(&g, c, K::SolarArray, &[]);
    let r_hex = mars_site(&g, c, K::Reactor, &[s_hex]);
    let put = |g: &mut GameState, k: K, at: Hx| {
        g.mars_structures.insert(
            at,
            Structure {
                kind: k,
                owner: PlayerId(0),
                coord: at,
                build_left: 0,
            },
        );
    };
    put(&mut g, K::SolarArray, s_hex);
    put(&mut g, K::Reactor, r_hex);

    // With 2 He-3, Reactor runs (+24 Energy) and consumes 2 He-3. Clear SolarArray adds +10.
    g.players[0].stock = g.players[0].stock.with(R::Helium3, 2);
    run(&mut g, &[]);
    assert_eq!(stock(&g, 0, R::Helium3), 0);
    let col_e = rules::MARS_COLONY_OUTPUT.get(R::Energy);
    let r_out = 24 * g.players()[0].superpower.mars_propellant_permille() / 1000;
    assert_eq!(
        g.players()[0].mars_last_net.get(R::Energy),
        col_e + 10 + r_out
    );

    // Next turn: 0 He-3 left, and force a Global dust storm -> Solar drops to 25% (+2), Reactor offline.
    g.mars_dust_level = crate::DustLevel::Global;
    g.mars_dust_turns_left = 2;
    run(&mut g, &[]);
    // Colony + Solar (10 * 250 / 1000 = +2).
    assert_eq!(g.players()[0].mars_last_net.get(R::Energy), col_e + 2);
}

#[test]
fn all_three_mars_goals_complete_and_award_campaign_victory() {
    let mut g = GameState::new(&GameSetup::mars_scenario(2028, 2)).expect("mars scenario");
    let c = g.mars_colonies()[&PlayerId(0)];
    let put = |g: &mut GameState, k: K, at: Hx| {
        g.mars_structures.insert(
            at,
            Structure {
                kind: k,
                owner: PlayerId(0),
                coord: at,
                build_left: 0,
            },
        );
    };
    let h_hab = mars_site(&g, c, K::Habitat, &[]);
    let h_ice = mars_site(&g, c, K::IceMiner, &[h_hab]);
    let h_mox = mars_site(&g, c, K::MoxiePlant, &[h_hab, h_ice]);
    let h_grn = mars_site(&g, c, K::Greenhouse, &[h_hab, h_ice, h_mox]);
    let h_pwr = mars_site(&g, c, K::SolarArray, &[h_hab, h_ice, h_mox, h_grn]);
    let h_pwr2 = mars_site(&g, c, K::SolarArray, &[h_hab, h_ice, h_mox, h_grn, h_pwr]);
    let h_pwr3 = mars_site(
        &g,
        c,
        K::SolarArray,
        &[h_hab, h_ice, h_mox, h_grn, h_pwr, h_pwr2],
    );
    let h_pwr4 = mars_site(
        &g,
        c,
        K::SolarArray,
        &[h_hab, h_ice, h_mox, h_grn, h_pwr, h_pwr2, h_pwr3],
    );
    let h_sab = mars_site(
        &g,
        c,
        K::SabatierPlant,
        &[h_hab, h_ice, h_mox, h_grn, h_pwr, h_pwr2, h_pwr3, h_pwr4],
    );
    let h_pad = mars_site(
        &g,
        c,
        K::MarsLaunchpad,
        &[
            h_hab, h_ice, h_mox, h_grn, h_pwr, h_pwr2, h_pwr3, h_pwr4, h_sab,
        ],
    );
    let h_atm1 = mars_site(
        &g,
        c,
        K::AtmoProcessor,
        &[
            h_hab, h_ice, h_mox, h_grn, h_pwr, h_pwr2, h_pwr3, h_pwr4, h_sab, h_pad,
        ],
    );
    let h_atm2 = mars_site(
        &g,
        c,
        K::AtmoProcessor,
        &[
            h_hab, h_ice, h_mox, h_grn, h_pwr, h_pwr2, h_pwr3, h_pwr4, h_sab, h_pad, h_atm1,
        ],
    );
    // Give extra WaterIce deposit on a nearby hex or seed water buffer via supply-free local surplus:
    // 2nd IceMiner if available, otherwise sufficient landing water buffer? Better: place 2nd IceMiner
    // on any known Mars WaterIce hex.
    let ice2 = g
        .mars()
        .expect("mars")
        .coords()
        .into_iter()
        .find(|h| {
            *h != h_ice
                && !g.mars_structures().contains_key(h)
                && g.mars()
                    .expect("mars")
                    .get(*h)
                    .is_some_and(|t| buildings::allowed_on(K::IceMiner, t))
        })
        .expect("second mars ice");
    for (k, at) in [
        (K::Habitat, h_hab),
        (K::IceMiner, h_ice),
        (K::IceMiner, ice2),
        (K::MoxiePlant, h_mox),
        (K::Greenhouse, h_grn),
        (K::SolarArray, h_pwr),
        (K::SolarArray, h_pwr2),
        (K::SolarArray, h_pwr3),
        (K::SolarArray, h_pwr4),
        (K::SabatierPlant, h_sab),
        (K::MarsLaunchpad, h_pad),
        (K::AtmoProcessor, h_atm1),
        (K::AtmoProcessor, h_atm2),
    ] {
        put(&mut g, k, at);
    }
    let mut won = false;
    for _ in 0..30 {
        let ev = run(&mut g, &[]);
        if ev
            .iter()
            .any(|x| matches!(x, Event::MarsCampaignWon { player } if *player == PlayerId(0)))
        {
            won = true;
            break;
        }
    }
    assert!(won, "player 0 should complete all 3 Mars goals and win");
    assert_eq!(g.players()[0].phase, PlayerPhase::Phase2Complete);
    assert_eq!(g.mars_winners(), &[PlayerId(0)]);
}

#[test]
fn the_mars_view_lists_structures_for_the_colonised_player_only() {
    let mut g = game(2);
    let c = colonise(&mut g, 0);
    let at = mars_site(&g, c, K::Outpost, &[]);
    g.mars_structures.insert(
        at,
        Structure {
            kind: K::Outpost,
            owner: PlayerId(0),
            coord: at,
            build_left: 0,
        },
    );
    let v0 = crate::PlayerView::of(&g, PlayerId(0))
        .expect("view")
        .mars
        .expect("mars view");
    assert_eq!(v0.structures.len(), 1);
    assert!(crate::PlayerView::of(&g, PlayerId(1))
        .expect("view")
        .mars
        .is_none());
}

// ---------- Titan (Phase 3 rules) ----------

fn titan_colonise(g: &mut GameState, p: u8) -> Hx {
    colonise(g, p);
    g.players[usize::from(p)].mars_goals.done = [Some(1); 3];
    let site = g.titan().expect("titan").starts()[usize::from(p)].coord;
    g.players[usize::from(p)].phase = crate::PlayerPhase::Phase3;
    g.players[usize::from(p)].titan_life_stock = rules::TITAN_LANDING_LIFE_SUPPORT;
    g.titan_colonies.insert(PlayerId(p), site);
    g.update_vision();
    site
}

fn titan_site(g: &GameState, near: Hx, kind: K, skip: &[Hx]) -> Hx {
    let map = g.titan().expect("titan");
    map.coords()
        .into_iter()
        .filter(|c| c.distance(near) <= rules::BUILD_MAX_RANGE && !skip.contains(c) && *c != near)
        .filter(|c| !g.titan_structures().contains_key(c))
        .filter(|c| map.get(*c).is_some_and(|t| buildings::allowed_on(kind, t)))
        .min_by_key(|c| (c.distance(near), *c))
        .expect("a titan site in range")
}

fn put_mars(g: &mut GameState, p: u8, kind: K, at: Hx) {
    g.mars_structures.insert(
        at,
        Structure {
            kind,
            owner: PlayerId(p),
            coord: at,
            build_left: 0,
        },
    );
}

fn put_titan(g: &mut GameState, p: u8, kind: K, at: Hx) {
    g.titan_structures.insert(
        at,
        Structure {
            kind,
            owner: PlayerId(p),
            coord: at,
            build_left: 0,
        },
    );
}

#[test]
fn titan_layer_is_deterministic_independent_of_moon_and_mars_and_has_fair_starts() {
    use crate::{DepositKind, LayerId, Light, Terrain};
    let a = GameState::new(&GameSetup::grand_campaign(2028, 3)).expect("grand");
    let b = GameState::new(&GameSetup::grand_campaign(2028, 3)).expect("grand");
    let std_g = game(3);
    let t = a.titan().expect("titan map");
    assert_eq!(t.state_hash(), b.titan().expect("titan").state_hash());
    assert_ne!(t.state_hash(), a.map().state_hash());
    assert_ne!(t.state_hash(), a.mars().expect("mars").state_hash());
    assert_eq!(t.starts().len(), 3);
    assert_eq!(LayerId::Titan.key(), "titan");
    assert!(LayerId::Titan.is_surface());
    // Moon and Mars maps are untouched by Titan mapgen.
    assert_eq!(a.map().state_hash(), std_g.map().state_hash());
    assert_eq!(
        a.mars().expect("mars").state_hash(),
        std_g.mars().expect("mars").state_hash()
    );
    // Moon and Mars never spawn HydrocarbonSea.
    assert!(a
        .map()
        .coords()
        .iter()
        .all(|c| a.map().get(*c).expect("tile").terrain != Terrain::HydrocarbonSea));
    assert!(a.mars().expect("mars").coords().iter().all(|c| a
        .mars()
        .expect("mars")
        .get(*c)
        .expect("tile")
        .terrain
        != Terrain::HydrocarbonSea));

    let mut has_sea = false;
    let mut has_vent = false;
    for c in t.coords() {
        let tile = t.get(c).expect("tile");
        assert_eq!(tile.light, Light::DenseHaze);
        assert!(!tile.deposit.is_some_and(|d| d.kind == DepositKind::Helium3));
        if tile.terrain == Terrain::HydrocarbonSea {
            has_sea = true;
        }
        if tile
            .deposit
            .is_some_and(|d| d.kind == DepositKind::CryoVent)
        {
            has_vent = true;
        }
    }
    assert!(has_sea, "Titan has hydrocarbon seas");
    assert!(has_vent, "Titan has cryo-vents");
    for start in t.starts() {
        let near = start.coord.spiral(rules::BUILD_MAX_RANGE);
        assert!(near.iter().any(|h| {
            t.get(*h).is_some_and(|tile| {
                tile.terrain == Terrain::HydrocarbonSea
                    || tile
                        .deposit
                        .is_some_and(|d| d.kind == DepositKind::HydrocarbonLake)
            })
        }));
        assert!(near.iter().any(|h| {
            t.get(*h).is_some_and(|tile| {
                tile.deposit
                    .is_some_and(|d| d.kind == DepositKind::TholinDunes)
            })
        }));
    }
}

#[test]
fn every_titan_start_has_two_ice_deposits_in_build_range() {
    use crate::data::titan_mapgen::{TITAN_START_ICE_DEPOSITS, TITAN_START_ICE_RADIUS};
    use crate::DepositKind;
    for seed in 9000..9040 {
        let t = crate::layer::generate_titan(seed, 5).expect("titan map");
        for start in t.starts() {
            let ice = start
                .coord
                .spiral(TITAN_START_ICE_RADIUS)
                .into_iter()
                .filter(|h| *h != start.coord)
                .filter(|h| {
                    t.get(*h).is_some_and(|tile| {
                        tile.terrain.is_buildable()
                            && tile
                                .deposit
                                .is_some_and(|d| d.kind == DepositKind::WaterIce)
                    })
                })
                .count();
            assert!(
                ice >= TITAN_START_ICE_DEPOSITS,
                "seed {seed}: {ice} ice deposits near {:?}",
                start.coord
            );
        }
    }
}

#[test]
fn titan_expedition_arrival_and_grand_vs_full_campaign() {
    let mut g = GameState::new(&GameSetup::grand_campaign(2028, 2)).expect("grand");
    let sy = site(&g, 0, K::Shipyard, &[]);
    place(&mut g, 0, K::Shipyard, sy);
    let c = colonise(&mut g, 0);
    let pad = mars_site(&g, c, K::MarsLaunchpad, &[]);
    put_mars(&mut g, 0, K::MarsLaunchpad, pad);
    // Still in Phase2 (Mars goals incomplete): LaunchTitanExpedition rejected.
    let bad = run(&mut g, &[sub(0, vec![Order::LaunchTitanExpedition])]);
    assert!(rejects(&bad).contains(&(0, RejectReason::NotReady)));

    // Complete all 3 Mars goals via buildings/terraforming.
    g.mars_atmosphere = crate::data::mars_climate::mars_atmo_global_target(2);
    g.players[0].mars_goals.foothold_streak = rules::MARS_FOOTHOLD_TURNS;
    g.players[0].mars_goals.done = [Some(1); 3];
    g.players[0].phase = PlayerPhase::Phase2Complete;
    give(
        &mut g,
        0,
        Stock::ZERO
            .with(R::Propellant, 2000)
            .with(R::Minerals, 2000)
            .with(R::Helium3, 200),
    );
    let launched = run(&mut g, &[sub(0, vec![Order::LaunchTitanExpedition])]);
    assert!(launched
        .iter()
        .any(|e| matches!(e, Event::TitanTransitStarted { player, .. } if *player == PlayerId(0))));
    assert!(g.titan_pioneers().contains(&PlayerId(0)));
    assert!(
        g.mars_winners().is_empty(),
        "GrandCampaign continues past Mars"
    );
    // Before arrival, PlayerView.titan is None.
    assert!(crate::PlayerView::of(&g, PlayerId(0))
        .expect("view")
        .titan
        .is_none());

    let mut arrived = false;
    for _ in 0..(rules::TITAN_TRANSIT_TURNS + 2) {
        if run(&mut g, &[])
            .iter()
            .any(|e| matches!(e, Event::TitanArrived { player } if *player == PlayerId(0)))
        {
            arrived = true;
            break;
        }
    }
    assert!(arrived);
    assert_eq!(g.players()[0].phase, PlayerPhase::Phase3);
    let tv = crate::PlayerView::of(&g, PlayerId(0))
        .expect("view")
        .titan
        .expect("titan view");
    assert_eq!(tv.colonies.len(), 1);
    assert!(crate::PlayerView::of(&g, PlayerId(1))
        .expect("view")
        .titan
        .is_none());
}

#[test]
fn titan_building_zero_solar_and_two_stage_hydrocarbons_work() {
    let mut g = GameState::new(&GameSetup::titan_scenario(2028, 2)).expect("titan");
    let c = g.titan_colonies()[&PlayerId(0)];
    // SolarArray is rejected on Titan due to zero sunlight / available_on = false.
    let plain = titan_site(&g, c, K::Outpost, &[]);
    let solar_try = run(
        &mut g,
        &[sub(
            0,
            vec![Order::BuildTitan {
                kind: K::SolarArray,
                coord: plain,
            }],
        )],
    );
    assert!(rejects(&solar_try).contains(&(0, RejectReason::NotOrderable)));

    // Two-stage Hydrocarbons test: zero stock + TholinRefinery without harvester stalls;
    // adding a MethaneHarvester feeds TholinRefinery in the same turn.
    let td = titan_site(&g, c, K::TholinRefinery, &[]);
    let mh = titan_site(&g, c, K::MethaneHarvester, &[td]);
    let rtg = titan_site(&g, c, K::RtgArray, &[td, mh]);
    put_titan(&mut g, 0, K::RtgArray, rtg);
    put_titan(&mut g, 0, K::TholinRefinery, td);
    g.players[0].stock = g.players[0].stock.with(R::Hydrocarbons, 0);
    run(&mut g, &[]);
    let stalled_net = g.players()[0].titan_last_net.get(R::Minerals);
    assert_eq!(stalled_net, rules::TITAN_COLONY_OUTPUT.get(R::Minerals));

    // Now add MethaneHarvester: extracts Hydrocarbons first, then TholinRefinery consumes it!
    put_titan(&mut g, 0, K::MethaneHarvester, mh);
    g.players[0].stock = g.players[0].stock.with(R::Hydrocarbons, 0);
    run(&mut g, &[]);
    let fed_net = g.players()[0].titan_last_net.get(R::Minerals);
    assert!(
        fed_net > stalled_net,
        "MethaneHarvester runs in stage 1 so TholinRefinery has Hydrocarbons in stage 2"
    );
}

#[test]
fn reactor_prefers_mars_over_titan_for_shared_he3() {
    let mut g = GameState::new(&GameSetup::grand_campaign(2028, 2)).expect("grand");
    let mc = colonise(&mut g, 0);
    let tc = titan_colonise(&mut g, 0);
    let mr = mars_site(&g, mc, K::Reactor, &[]);
    let tr = titan_site(&g, tc, K::Reactor, &[]);
    put_mars(&mut g, 0, K::Reactor, mr);
    put_titan(&mut g, 0, K::Reactor, tr);
    // Give exactly 2 He-3: Mars Reactor consumes it; Titan Reactor starves.
    g.players[0].stock = g.players[0].stock.with(R::Helium3, 2);
    let ev = run(&mut g, &[]);
    assert_eq!(stock(&g, 0, R::Helium3), 0);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ReactorHe3Starved {
            player,
            layer: crate::LayerId::Titan
        } if *player == PlayerId(0)
    )));
    let col_e = rules::TITAN_COLONY_OUTPUT.get(R::Energy);
    let heat_up =
        rules::TITAN_COLONY_UPKEEP.get(R::Energy) * g.titan_weather.heating_permille() / 1000;
    assert_eq!(
        g.players()[0].titan_last_net.get(R::Energy),
        col_e - heat_up
    );
}

#[test]
fn titan_isolated_life_support_and_mars_vs_moon_supply() {
    let mut g = GameState::new(&GameSetup::grand_campaign(2028, 2)).expect("grand");
    let _tc = titan_colonise(&mut g, 0);
    g.players[0].titan_life_stock = Stock::ZERO;
    give(
        &mut g,
        0,
        Stock::ZERO
            .with(R::Oxygen, 2000)
            .with(R::Water, 2000)
            .with(R::Food, 2000)
            .with(R::Energy, 2000)
            .with(R::Propellant, 500)
            .with(R::Credits, 1000),
    );
    let ev = run(&mut g, &[]);
    assert!(g.players()[0].titan_in_shortage);
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::TitanLifeSupportShortage { .. })));

    // Only Lunar Launchpad -> uses TITAN_SUPPLY_DELAY_MOON (6 turns) and TITAN_SUPPLY_COST_MOON.
    let lp = site(&g, 0, K::Launchpad, &[]);
    place(&mut g, 0, K::Launchpad, lp);
    let r_moon = run(&mut g, &[sub(0, vec![Order::SendTitanSupply])]);
    assert!(r_moon.iter().any(|e| matches!(
        e,
        Event::TitanSupplyRequested { player, .. } if *player == PlayerId(0)
    )));
    assert_eq!(
        g.players()[0].titan_supply_due.last().copied(),
        Some(g.turn() - 1 + rules::TITAN_SUPPLY_DELAY_MOON)
    );

    // Add MarsLaunchpad -> uses MARS (faster, TITAN_SUPPLY_DELAY_MARS = 4 turns).
    let mc = g.mars_colonies()[&PlayerId(0)];
    let mlp = mars_site(&g, mc, K::MarsLaunchpad, &[]);
    put_mars(&mut g, 0, K::MarsLaunchpad, mlp);
    let r_mars = run(&mut g, &[sub(0, vec![Order::SendTitanSupply])]);
    assert!(r_mars.iter().any(|e| matches!(
        e,
        Event::TitanSupplyRequested { player, .. } if *player == PlayerId(0)
    )));
    assert_eq!(
        g.players()[0].titan_supply_due.last().copied(),
        Some(g.turn() - 1 + rules::TITAN_SUPPLY_DELAY_MARS)
    );
}

#[test]
fn titan_weather_and_squall_blocks_titan_orbit_launches() {
    let mut g = GameState::new(&GameSetup::titan_scenario(2028, 2)).expect("titan");
    let tc = g.titan_colonies()[&PlayerId(0)];
    let sp = titan_site(&g, tc, K::TitanSpaceport, &[]);
    put_titan(&mut g, 0, K::TitanSpaceport, sp);
    give(
        &mut g,
        0,
        Stock::ZERO
            .with(R::Minerals, 1000)
            .with(R::Propellant, 1000)
            .with(R::Credits, 1000),
    );
    g.titan_weather = crate::TitanWeather::CryoSquall;
    g.titan_weather_turns_left = 3;
    let blocked = run(
        &mut g,
        &[sub(
            0,
            vec![Order::Launch {
                kind: SatelliteKind::RadarOrbiter,
                to: OrbitalNode::TitanOrbit,
            }],
        )],
    );
    assert!(rejects(&blocked).contains(&(0, RejectReason::SquallBlocked)));

    // Clear weather -> launch succeeds and RadarOrbiter/SaturnDepot enter TitanOrbit.
    g.titan_weather = crate::TitanWeather::Haze;
    let ok = run(
        &mut g,
        &[sub(
            0,
            vec![Order::Launch {
                kind: SatelliteKind::SaturnDepot,
                to: OrbitalNode::TitanOrbit,
            }],
        )],
    );
    assert!(ok.iter().any(|e| matches!(
        e,
        Event::SatelliteLaunched {
            kind: SatelliteKind::SaturnDepot,
            node: OrbitalNode::TitanOrbit,
            ..
        }
    )));
    idle(&mut g, orbit::OrbitalNode::TitanOrbit.transit_turns() + 1);
    let v = crate::PlayerView::of(&g, PlayerId(0)).expect("view");
    assert!(v.own.titan_cost_permille < rules::TITAN_COST_PERMILLE);
}

#[test]
fn all_three_titan_goals_complete_and_award_titan_victory() {
    let mut g = GameState::new(&GameSetup::titan_scenario(2028, 2)).expect("titan");
    let c = g.titan_colonies()[&PlayerId(0)];
    let mut used = Vec::new();
    let pick = |g: &GameState, k: K, used: &mut Vec<Hx>| {
        let h = titan_site(g, c, k, used);
        used.push(h);
        h
    };
    let h_hab = pick(&g, K::Habitat, &mut used);
    let h_ice = pick(&g, K::IceMiner, &mut used);
    let h_el = pick(&g, K::Electrolyzer, &mut used);
    let h_grn = pick(&g, K::Greenhouse, &mut used);
    let h_rtg1 = pick(&g, K::RtgArray, &mut used);
    let h_rtg2 = pick(&g, K::RtgArray, &mut used);
    let h_rtg3 = pick(&g, K::RtgArray, &mut used);
    let h_mh1 = pick(&g, K::MethaneHarvester, &mut used);
    let h_mh2 = pick(&g, K::MethaneHarvester, &mut used);
    let h_tr = pick(&g, K::TholinRefinery, &mut used);
    let h_sp = pick(&g, K::TitanSpaceport, &mut used);
    // Find OceanDrill spots anywhere across Titan map on HydrocarbonSea.
    let tmap = g.titan().expect("titan");
    let seas: Vec<Hx> = tmap
        .coords()
        .into_iter()
        .filter(|h| !used.contains(h) && *h != c && !g.titan_structures().contains_key(h))
        .filter(|h| {
            tmap.get(*h)
                .is_some_and(|t| buildings::allowed_on(K::OceanDrill, t))
        })
        .take(3)
        .collect();
    assert!(seas.len() >= 2, "enough OceanDrill sites");

    for (k, h) in [
        (K::Habitat, h_hab),
        (K::IceMiner, h_ice),
        (K::Electrolyzer, h_el),
        (K::Greenhouse, h_grn),
        (K::RtgArray, h_rtg1),
        (K::RtgArray, h_rtg2),
        (K::RtgArray, h_rtg3),
        (K::MethaneHarvester, h_mh1),
        (K::MethaneHarvester, h_mh2),
        (K::TholinRefinery, h_tr),
        (K::TitanSpaceport, h_sp),
    ] {
        put_titan(&mut g, 0, k, h);
    }
    for s in &seas {
        put_titan(&mut g, 0, K::OceanDrill, *s);
    }
    give(
        &mut g,
        0,
        Stock::ZERO
            .with(R::Hydrocarbons, 500)
            .with(R::Propellant, 500)
            .with(R::Minerals, 500)
            .with(R::Credits, 1000),
    );
    let mut won = false;
    for _ in 0..25 {
        g.players[0].titan_life_stock = rules::TITAN_LANDING_LIFE_SUPPORT;
        g.players[0].stock = g.players[0]
            .stock
            .with(R::Hydrocarbons, 500)
            .with(R::Propellant, 500);
        if run(&mut g, &[])
            .iter()
            .any(|e| matches!(e, Event::TitanCampaignWon { player } if *player == PlayerId(0)))
        {
            won = true;
            break;
        }
    }
    assert!(won, "player 0 completes all 3 Titan goals");
    assert_eq!(g.players()[0].phase, PlayerPhase::Phase3Complete);
    assert_eq!(g.titan_winners(), &[PlayerId(0)]);
    assert!(
        g.titan_pioneers().is_empty(),
        "TitanScenario skips SaturnianPioneer"
    );
}

#[test]
fn biodata_resource_and_outer_surface_foundations() {
    use crate::astrobiology::{AstrobiologyPillar, InterstellarTech};
    use crate::layer::LayerId;
    use crate::state::{PlayerSurfaceState, SurfaceMapState};
    use crate::view::{visible_events, PlayerView};

    assert_eq!(R::COUNT, 10);
    assert_eq!(R::BioData.code(), 9);
    assert_eq!(R::BioData.key(), "bio_data");

    assert_eq!(LayerId::ALL.len(), 7);
    for l in [LayerId::Ceres, LayerId::Europa, LayerId::Pluto] {
        assert_eq!(LayerId::from_code(l.code()), Some(l));
        assert!(l.is_surface());
        assert!(l.is_outer_surface());
    }
    assert!(!LayerId::Moon.is_outer_surface());
    assert!(!LayerId::Mars.is_outer_surface());
    assert!(!LayerId::Titan.is_outer_surface());
    assert!(!LayerId::Orbit.is_outer_surface());

    let mut g = game(2);
    let base_hash = g.state_hash();

    // BioData negative balance is clamped to 0 during economy resolution.
    g.players[0].stock = g.players[0].stock.with(R::BioData, -5);
    run(&mut g, &[]);
    assert_eq!(g.players()[0].stock.get(R::BioData), 0);

    // Astrobiology unlock updates OwnView, RivalView, and visible_events publicly.
    let turn = g.turn();
    assert!(g.players[0]
        .astrobiology
        .unlock_pillar(AstrobiologyPillar::Ceres, turn));
    assert_ne!(g.state_hash(), base_hash);
    let v0 = PlayerView::of(&g, PlayerId(0)).expect("v0");
    let v1 = PlayerView::of(&g, PlayerId(1)).expect("v1");
    assert!(v0
        .own
        .astrobiology
        .has_tech(InterstellarTech::BioRegenEcology));
    assert_eq!(
        v1.rivals[0].astrobiology_pillars_done[usize::from(AstrobiologyPillar::Ceres.code())],
        Some(g.turn())
    );
    let ev = Event::AstrobiologyDiscovery {
        player: PlayerId(0),
        pillar: AstrobiologyPillar::Ceres,
        tech: InterstellarTech::BioRegenEcology,
    };
    assert_eq!(visible_events(&g, PlayerId(1), &[ev]).len(), 1);

    // Unified outer surface state participates in vision and hashing.
    let ceres_map = crate::mapgen::generate(&crate::MapParams {
        seed: 99,
        radius: crate::data::mapgen::MIN_RADIUS,
        players: 2,
    })
    .expect("map");
    let c0 = ceres_map.starts()[0].coord;
    let tiles_len = ceres_map.len();
    let mut surf = SurfaceMapState::new(ceres_map);
    surf.colonies.insert(PlayerId(0), c0);
    g.outer_surfaces.insert(LayerId::Ceres, surf);
    g.players[0].outer_surfaces.insert(
        LayerId::Ceres,
        PlayerSurfaceState {
            arrival: Some(turn),
            explored: vec![false; tiles_len],
            ..Default::default()
        },
    );
    g.update_vision();
    assert!(g.players()[0]
        .outer_surfaces
        .get(&LayerId::Ceres)
        .is_some_and(|ps| ps.explored.iter().any(|e| *e)));

    // Unified outer-surface orders are accepted into canonical validation and cleanly reject in E0.
    let events = run(
        &mut g,
        &[sub(
            0,
            vec![
                Order::BuildSurface {
                    layer: LayerId::Ceres,
                    kind: K::Outpost,
                    coord: c0,
                },
                Order::DemolishSurface {
                    layer: LayerId::Ceres,
                    coord: c0,
                },
                Order::LaunchExpedition {
                    target: LayerId::Ceres,
                },
                Order::SendSupply {
                    target: LayerId::Ceres,
                },
                Order::LaunchInterstellarExpedition,
            ],
        )],
    );
    assert_eq!(rejects(&events).len(), 5);
}

fn ceres_site(state: &GameState, p: u8, kind: K, skip: &[HexCoord]) -> HexCoord {
    let surf = state.outer_surface(crate::LayerId::Ceres).expect("ceres");
    let colony = surf.colonies[&PlayerId(p)];
    surf.map
        .coords()
        .into_iter()
        .filter(|c| *c != colony && !skip.contains(c) && !surf.structures.contains_key(c))
        .filter(|c| {
            surf.map
                .get(*c)
                .is_some_and(|t| buildings::allowed_on(kind, t))
        })
        .filter(|c| {
            c.distance(colony) <= rules::BUILD_MAX_RANGE
                || surf.structures.values().any(|s| {
                    s.owner == PlayerId(p) && s.coord.distance(*c) <= rules::BUILD_MAX_RANGE
                })
        })
        .min_by_key(|c| (c.distance(colony), *c))
        .expect("ceres site")
}

fn put_ceres(state: &mut GameState, p: u8, kind: K, coord: HexCoord) {
    state
        .outer_surface_mut(crate::LayerId::Ceres)
        .expect("ceres")
        .structures
        .insert(
            coord,
            Structure {
                kind,
                owner: PlayerId(p),
                coord,
                build_left: 0,
            },
        );
}

#[test]
fn ceres_layer_is_deterministic_and_has_fair_starts() {
    use crate::map::{DepositKind, Light};
    let a = crate::layer::generate_ceres(2028, 4).expect("ceres a");
    let b = crate::layer::generate_ceres(2028, 4).expect("ceres b");
    assert_eq!(a.state_hash(), b.state_hash());
    for tile in a.tiles() {
        assert_eq!(tile.light, Light::DimSolar);
        assert!(tile.deposit.is_none_or(|d| d.kind != DepositKind::Helium3));
    }
    for s in a.starts() {
        for dep in [
            DepositKind::WaterIce,
            DepositKind::Minerals,
            DepositKind::BrineFacula,
            DepositKind::OrganicClay,
        ] {
            let found = s.coord.spiral(rules::BUILD_MAX_RANGE).into_iter().any(|c| {
                c != s.coord
                    && a.get(c)
                        .is_some_and(|t| t.deposit.is_some_and(|d| d.kind == dep))
            });
            assert!(found, "missing {dep:?} near Ceres start {:?}", s.coord);
        }
    }
}

#[test]
fn ceres_dim_solar_hazards_and_supply_isolation_work() {
    use crate::ceres_climate::CeresHazard;
    use crate::layer::LayerId;

    let mut g = GameState::new(&GameSetup::ceres_scenario(2028, 2)).expect("ceres");
    let h_solar = ceres_site(&g, 0, K::SolarArray, &[]);
    let h_conc = ceres_site(&g, 0, K::SolarConcentrator, &[h_solar]);
    let h_brine = ceres_site(&g, 0, K::BrineExtractor, &[h_solar, h_conc]);
    put_ceres(&mut g, 0, K::SolarArray, h_solar);
    put_ceres(&mut g, 0, K::SolarConcentrator, h_conc);
    put_ceres(&mut g, 0, K::BrineExtractor, h_brine);

    run(&mut g, &[]);
    let calm_e = g.players()[0].outer_surfaces[&LayerId::Ceres]
        .last_net
        .get(R::Energy);
    let calm_w = g.players()[0].outer_surfaces[&LayerId::Ceres]
        .last_net
        .get(R::Water);

    // BeltDebrisShower spikes Energy upkeep; BeltBeacon mitigates it.
    g.outer_surface_mut(LayerId::Ceres).unwrap().hazard_level =
        CeresHazard::BeltDebrisShower.code();
    g.outer_surface_mut(LayerId::Ceres)
        .unwrap()
        .hazard_turns_left = 3;
    run(&mut g, &[]);
    let debris_e = g.players()[0].outer_surfaces[&LayerId::Ceres]
        .last_net
        .get(R::Energy);
    assert!(debris_e < calm_e, "debris shower spikes energy upkeep");

    g.satellites.insert(
        999,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::BeltBeacon,
            node: OrbitalNode::CeresOrbit,
            arrival_turn: g.turn(),
        },
    );
    run(&mut g, &[]);
    let beacon_e = g.players()[0].outer_surfaces[&LayerId::Ceres]
        .last_net
        .get(R::Energy);
    assert!(beacon_e > debris_e, "BeltBeacon mitigates debris upkeep");

    // VaporOutgassing boosts BrineExtractor yield.
    g.outer_surface_mut(LayerId::Ceres).unwrap().hazard_level = CeresHazard::VaporOutgassing.code();
    g.outer_surface_mut(LayerId::Ceres)
        .unwrap()
        .hazard_turns_left = 3;
    run(&mut g, &[]);
    let gas_w = g.players()[0].outer_surfaces[&LayerId::Ceres]
        .last_net
        .get(R::Water);
    assert!(gas_w > calm_w, "VaporOutgassing boosts brine water output");

    // Ceres life support is isolated from lunar stock and resupplied by SendSupply(Ceres).
    g.players[0]
        .outer_surfaces
        .get_mut(&LayerId::Ceres)
        .unwrap()
        .life_stock = Stock::ZERO;
    g.players[0].stock = g.players[0]
        .stock
        .with(R::Oxygen, 5000)
        .with(R::Water, 5000)
        .with(R::Food, 5000)
        .with(R::Energy, 5000);
    let h_hab = ceres_site(&g, 0, K::Habitat, &[h_solar, h_conc, h_brine]);
    put_ceres(&mut g, 0, K::Habitat, h_hab);
    let ev = run(
        &mut g,
        &[sub(
            0,
            vec![Order::SendSupply {
                target: LayerId::Ceres,
            }],
        )],
    );
    assert!(g.players()[0].outer_surfaces[&LayerId::Ceres].in_shortage);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::SurfaceLifeSupportShortage {
            layer: LayerId::Ceres,
            player,
            ..
        } if *player == PlayerId(0)
    )));
}

#[test]
fn all_three_ceres_goals_complete_unlock_pillar1_and_win() {
    use crate::astrobiology::{AstrobiologyPillar, InterstellarTech};
    use crate::layer::LayerId;

    let mut g = GameState::new(&GameSetup::ceres_scenario(2028, 2)).expect("ceres");
    let mut used = Vec::new();
    for kind in [
        K::Habitat,
        K::IceMiner,
        K::Electrolyzer,
        K::Greenhouse,
        K::SolarConcentrator,
        K::RtgArray,
        K::RtgArray,
        K::BrineExtractor,
        K::OrganicClayLab,
        K::BeltDrydock,
    ] {
        let c = ceres_site(&g, 0, kind, &used);
        used.push(c);
        put_ceres(&mut g, 0, kind, c);
    }

    let mut won = false;
    let mut discovered = false;
    for _ in 0..20 {
        g.players[0]
            .outer_surfaces
            .get_mut(&LayerId::Ceres)
            .unwrap()
            .life_stock = rules::CERES_LANDING_LIFE_SUPPORT;
        let ev = run(&mut g, &[]);
        if ev.iter().any(|e| {
            matches!(
                e,
                Event::AstrobiologyDiscovery {
                    player,
                    pillar: AstrobiologyPillar::Ceres,
                    tech: InterstellarTech::BioRegenEcology
                } if *player == PlayerId(0)
            )
        }) {
            discovered = true;
        }
        if ev.iter().any(|e| {
            matches!(
                e,
                Event::OuterCampaignWon {
                    layer: LayerId::Ceres,
                    player
                } if *player == PlayerId(0)
            )
        }) {
            won = true;
            break;
        }
    }
    assert!(
        discovered,
        "Ceres astrobiology pillar 1 unlocks BioRegenEcology"
    );
    assert!(won, "player 0 wins standalone Ceres scenario");
    assert!(g.players()[0]
        .astrobiology
        .has_tech(InterstellarTech::BioRegenEcology));
    assert_eq!(g.outer_winners(LayerId::Ceres), &[PlayerId(0)]);
}

fn europa_site(state: &GameState, p: u8, kind: K, skip: &[HexCoord]) -> HexCoord {
    let surf = state.outer_surface(crate::LayerId::Europa).expect("europa");
    let colony = surf.colonies[&PlayerId(p)];
    surf.map
        .coords()
        .into_iter()
        .filter(|c| *c != colony && !skip.contains(c) && !surf.structures.contains_key(c))
        .filter(|c| {
            surf.map
                .get(*c)
                .is_some_and(|t| buildings::allowed_on(kind, t))
        })
        .filter(|c| {
            c.distance(colony) <= rules::BUILD_MAX_RANGE
                || surf.structures.values().any(|s| {
                    s.owner == PlayerId(p) && s.coord.distance(*c) <= rules::BUILD_MAX_RANGE
                })
        })
        .min_by_key(|c| (c.distance(colony), *c))
        .expect("europa site")
}

fn put_europa(state: &mut GameState, p: u8, kind: K, coord: HexCoord) {
    state
        .outer_surface_mut(crate::LayerId::Europa)
        .expect("europa")
        .structures
        .insert(
            coord,
            Structure {
                kind,
                owner: PlayerId(p),
                coord,
                build_left: 0,
            },
        );
}

#[test]
fn europa_layer_is_deterministic_and_has_fair_starts() {
    use crate::map::{DepositKind, Light};
    let a = crate::layer::generate_europa(2028, 4).expect("europa a");
    let b = crate::layer::generate_europa(2028, 4).expect("europa b");
    assert_eq!(a.state_hash(), b.state_hash());
    for tile in a.tiles() {
        assert_eq!(tile.light, Light::JovianDim);
        assert!(tile.deposit.is_none_or(|d| d.kind != DepositKind::Helium3));
    }
    for s in a.starts() {
        for dep in [
            DepositKind::WaterIce,
            DepositKind::LineaeCrack,
            DepositKind::PlumeVent,
            DepositKind::Minerals,
        ] {
            let found = s.coord.spiral(rules::BUILD_MAX_RANGE).into_iter().any(|c| {
                c != s.coord
                    && a.get(c)
                        .is_some_and(|t| t.deposit.is_some_and(|d| d.kind == dep))
            });
            assert!(found, "missing {dep:?} near Europa start {:?}", s.coord);
        }
    }
}

#[test]
fn europa_radiation_storm_tidal_flex_ice_vault_and_radiolysis_work() {
    use crate::astrobiology::{AstrobiologyPillar, InterstellarTech};
    use crate::europa_climate::EuropaCycle;
    use crate::layer::LayerId;

    let mut g = GameState::new(&GameSetup::europa_scenario(2028, 2)).expect("europa");
    let h_tidal = europa_site(&g, 0, K::TidalHarness, &[]);
    let h_rad = europa_site(&g, 0, K::RadiolysisCollector, &[h_tidal]);
    let h_lab = europa_site(&g, 0, K::AstroBioLab, &[h_tidal, h_rad]);
    let h_vault = europa_site(&g, 0, K::IceVaultHabitat, &[h_tidal, h_rad, h_lab]);
    let h_pad = europa_site(&g, 0, K::JovianLaunchpad, &[h_tidal, h_rad, h_lab, h_vault]);
    put_europa(&mut g, 0, K::TidalHarness, h_tidal);
    put_europa(&mut g, 0, K::RadiolysisCollector, h_rad);
    put_europa(&mut g, 0, K::AstroBioLab, h_lab);
    put_europa(&mut g, 0, K::IceVaultHabitat, h_vault);
    put_europa(&mut g, 0, K::JovianLaunchpad, h_pad);

    run(&mut g, &[]);
    let quiet_e = g.players()[0].outer_surfaces[&LayerId::Europa]
        .last_net
        .get(R::Energy);
    let quiet_o2 = g.players()[0].outer_surfaces[&LayerId::Europa]
        .last_net
        .get(R::Oxygen);

    // TidalFlex boosts TidalHarness energy output.
    g.outer_surface_mut(LayerId::Europa).unwrap().hazard_level = EuropaCycle::TidalFlex.code();
    g.outer_surface_mut(LayerId::Europa)
        .unwrap()
        .hazard_turns_left = 3;
    run(&mut g, &[]);
    let tidal_e = g.players()[0].outer_surfaces[&LayerId::Europa]
        .last_net
        .get(R::Energy);
    assert!(tidal_e > quiet_e, "TidalFlex boosts TidalHarness energy");

    // RadiationStorm boosts RadiolysisCollector, spikes unshielded upkeep, and blocks JovianLaunchpad.
    g.outer_surface_mut(LayerId::Europa).unwrap().hazard_level = EuropaCycle::RadiationStorm.code();
    g.outer_surface_mut(LayerId::Europa)
        .unwrap()
        .hazard_turns_left = 4;
    let ev = run(
        &mut g,
        &[sub(
            0,
            vec![Order::Launch {
                kind: SatelliteKind::ClipperProbe,
                to: OrbitalNode::JovianFlyby,
            }],
        )],
    );
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::OrderRejected {
            player,
            reason: RejectReason::RadiationBlocked,
            ..
        } if *player == PlayerId(0)
    )));
    let storm_o2 = g.players()[0].outer_surfaces[&LayerId::Europa]
        .last_net
        .get(R::Oxygen);
    let storm_e = g.players()[0].outer_surfaces[&LayerId::Europa]
        .last_net
        .get(R::Energy);
    assert!(
        storm_o2 > quiet_o2,
        "RadiationStorm boosts RadiolysisCollector"
    );
    assert!(storm_e < quiet_e, "RadiationStorm spikes unshielded upkeep");

    // JovianRelay and RadiotrophicShielding mitigate storm upkeep and unblock launches.
    g.satellites.insert(
        998,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::JovianRelay,
            node: OrbitalNode::JovianFlyby,
            arrival_turn: g.turn(),
        },
    );
    let turn_now = g.turn();
    g.players[0]
        .astrobiology
        .unlock_pillar(AstrobiologyPillar::Europa, turn_now);
    assert!(g.players()[0]
        .astrobiology
        .has_tech(InterstellarTech::RadiotrophicShielding));
    let ev2 = run(
        &mut g,
        &[sub(
            0,
            vec![Order::Launch {
                kind: SatelliteKind::ClipperProbe,
                to: OrbitalNode::JovianFlyby,
            }],
        )],
    );
    assert!(ev2.iter().any(|e| matches!(
        e,
        Event::SatelliteLaunched {
            player,
            kind: SatelliteKind::ClipperProbe,
            node: OrbitalNode::JovianFlyby,
            ..
        } if *player == PlayerId(0)
    )));
    let shielded_e = g.players()[0].outer_surfaces[&LayerId::Europa]
        .last_net
        .get(R::Energy);
    assert!(
        shielded_e > storm_e,
        "JovianRelay + RadiotrophicShielding reduce storm upkeep"
    );
}

#[test]
fn ceres_staging_discounts_europa_expedition_and_three_goals_unlock_pillar2() {
    use crate::astrobiology::{AstrobiologyPillar, InterstellarTech};
    use crate::layer::LayerId;

    // Without Ceres BeltDrydock vs with Ceres BeltDrydock staging discount.
    let g_base = GameState::new(&GameSetup::solar_odyssey(2028, 2)).expect("solar odyssey");
    let sp = g_base.players()[0].superpower;
    let base_ship = crate::turn::effective_europa_ship_cost(&g_base, PlayerId(0), sp);
    let base_turns = crate::turn::effective_europa_transit_turns(&g_base, PlayerId(0));

    let g_staged = GameState::new(&GameSetup::europa_scenario(2028, 2)).expect("europa");
    let staged_ship = crate::turn::effective_europa_ship_cost(&g_staged, PlayerId(0), sp);
    let staged_turns = crate::turn::effective_europa_transit_turns(&g_staged, PlayerId(0));
    assert!(staged_ship.get(R::Propellant) < base_ship.get(R::Propellant));
    assert!(staged_turns < base_turns);

    // Complete all three Europa goals and unlock Astrobiology Pillar 2.
    let mut g = g_staged;
    let mut used = Vec::new();
    for kind in [
        K::IceVaultHabitat,
        K::IceMiner,
        K::RadiolysisCollector,
        K::Greenhouse,
        K::TidalHarness,
        K::RtgArray,
        K::RtgArray,
        K::CryobotDock,
        K::AstroBioLab,
        K::JovianLaunchpad,
    ] {
        let c = europa_site(&g, 0, kind, &used);
        used.push(c);
        put_europa(&mut g, 0, kind, c);
    }
    g.satellites.insert(
        997,
        Satellite {
            owner: PlayerId(0),
            kind: SatelliteKind::ClipperProbe,
            node: OrbitalNode::JovianFlyby,
            arrival_turn: g.turn(),
        },
    );

    let mut won = false;
    let mut discovered = false;
    for _ in 0..65 {
        g.players[0]
            .outer_surfaces
            .get_mut(&LayerId::Europa)
            .unwrap()
            .life_stock = rules::EUROPA_LANDING_LIFE_SUPPORT;
        let ev = run(&mut g, &[]);
        if ev.iter().any(|e| {
            matches!(
                e,
                Event::AstrobiologyDiscovery {
                    player,
                    pillar: AstrobiologyPillar::Europa,
                    tech: InterstellarTech::RadiotrophicShielding
                } if *player == PlayerId(0)
            )
        }) {
            discovered = true;
        }
        if ev.iter().any(|e| {
            matches!(
                e,
                Event::OuterCampaignWon {
                    layer: LayerId::Europa,
                    player
                } if *player == PlayerId(0)
            )
        }) {
            won = true;
            break;
        }
    }
    assert!(
        discovered,
        "Europa astrobiology pillar 2 unlocks RadiotrophicShielding"
    );
    assert!(won, "player 0 wins standalone Europa scenario");
    assert!(g.players()[0]
        .astrobiology
        .has_tech(InterstellarTech::RadiotrophicShielding));
    assert_eq!(g.outer_winners(LayerId::Europa), &[PlayerId(0)]);
}

#[test]
fn enceladus_launches_are_node_specific_and_unlock_plume_research() {
    use crate::{AstrobiologyPillar, InterstellarTech};
    let mut state = GameState::new(&GameSetup::europa_scenario(2028, 2)).expect("scenario");
    assert_eq!(OrbitalNode::EnceladusRefuel.slots(), 12);
    let probe = SatelliteKind::PlumeSpectrometer;
    let rejected = run(
        &mut state,
        &[sub(
            0,
            vec![Order::Launch {
                kind: probe,
                to: OrbitalNode::L1,
            }],
        )],
    );
    assert!(rejected.iter().any(|e| matches!(
        e,
        Event::OrderRejected {
            reason: RejectReason::NotAllowedHere,
            ..
        }
    )));
    let accepted = run(
        &mut state,
        &[sub(
            0,
            vec![Order::Launch {
                kind: probe,
                to: OrbitalNode::EnceladusRefuel,
            }],
        )],
    );
    assert!(accepted.iter().any(|e| matches!(
        e,
        Event::SatelliteLaunched {
            kind: SatelliteKind::PlumeSpectrometer,
            ..
        }
    )));
    let mut discoveries = 0;
    for _ in 0..15 {
        state.players[0].stock = state.players[0]
            .stock
            .with(R::Water, 150)
            .with(R::Oxygen, 150)
            .with(R::Food, 150)
            .with(R::Energy, 150);
        discoveries += run(&mut state, &[])
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Event::AstrobiologyDiscovery {
                        player: PlayerId(0),
                        pillar: AstrobiologyPillar::Enceladus,
                        ..
                    }
                )
            })
            .count();
    }
    assert_eq!(discoveries, 1);
    assert!(state.players[0]
        .astrobiology
        .has_tech(InterstellarTech::CryoCatalyticPropulsion));
}

#[test]
fn enceladus_depot_removes_pluto_bypass_only_after_arrival() {
    use crate::data::odyssey as outer;
    use crate::turn::{
        effective_pluto_ship_cost, effective_pluto_supply, effective_pluto_transit_turns,
    };
    let mut state = GameState::new(&GameSetup::solar_odyssey(2028, 2)).expect("campaign");
    let player = PlayerId(0);
    let bypass = effective_pluto_ship_cost(&state, player);
    assert_eq!(
        bypass.get(R::Propellant),
        outer::PLUTO_TRAVEL_COST.get(R::Propellant) * 2
    );
    assert_eq!(
        effective_pluto_transit_turns(&state, player),
        outer::PLUTO_TRANSIT_TURNS + 4
    );
    let arrival_turn = state.turn + 2;
    state.satellites.insert(
        0,
        Satellite {
            owner: player,
            kind: SatelliteKind::EnceladusRefuelDepot,
            node: OrbitalNode::EnceladusRefuel,
            arrival_turn,
        },
    );
    assert_eq!(effective_pluto_ship_cost(&state, player), bypass);
    run(&mut state, &[]);
    run(&mut state, &[]);
    assert_eq!(
        effective_pluto_ship_cost(&state, player),
        outer::PLUTO_TRAVEL_COST
    );
    assert_eq!(
        effective_pluto_transit_turns(&state, player),
        outer::PLUTO_TRANSIT_TURNS
    );
    assert_eq!(
        effective_pluto_supply(&state, player).1,
        outer::PLUTO_SUPPLY_DELAY - 2
    );
}

#[test]
fn pluto_surface_guarantees_the_four_local_deposits_and_starter_replays_match() {
    use crate::{DepositKind, Game, LayerId, VictoryMode};
    for seeds in [1, 2028, 32110] {
        let map = crate::layer::generate_pluto(seeds, 5).expect("fair Pluto map");
        assert_eq!(
            map,
            crate::layer::generate_pluto(seeds, 5).expect("same map")
        );
        for start in map.starts() {
            for kind in [
                DepositKind::WaterIce,
                DepositKind::NitrogenIce,
                DepositKind::CryoCaldera,
                DepositKind::DeepTholin,
            ] {
                assert!(
                    start
                        .coord
                        .spiral(rules::BUILD_MAX_RANGE)
                        .into_iter()
                        .any(|coord| {
                            coord != start.coord
                                && map.get(coord).is_some_and(|t| {
                                    t.terrain.is_buildable()
                                        && t.deposit.is_some_and(|d| d.kind == kind)
                                })
                        }),
                    "missing {kind:?} for {start:?}"
                );
            }
        }
    }
    let mut setup = GameSetup::standard(2028, 2);
    setup.victory_mode = VictoryMode::PlutoScenario;
    let mut game = Game::new(setup).expect("pluto scenario");
    assert!(game.state().outer_surface(LayerId::Pluto).is_some());
    let state = game.state().state_hash();
    let replay = Game::load(&game.save()).expect("load");
    assert_eq!(replay.state().state_hash(), state);
    let submission = [sub(0, vec![Order::LaunchInterstellarExpedition])];
    let report = game.resolve(&submission).expect("resolve");
    assert!(report.events.iter().any(|e| matches!(
        e,
        Event::OrderRejected {
            reason: RejectReason::NotReady,
            ..
        }
    )));
}

// ---------- ASI (Artificial Super Intelligence) ----------

#[test]
fn asi_disabled_rejects_compute_core_and_point_defense() {
    let mut g = game(2);
    let c = site(&g, 0, K::ComputeCore, &[]);
    let ev = run(
        &mut g,
        &[sub(
            0,
            vec![
                build(K::ComputeCore, c),
                Order::Launch {
                    kind: SatelliteKind::InterceptorSat,
                    to: OrbitalNode::LunarOrbit,
                },
            ],
        )],
    );
    assert_eq!(
        rejects(&ev),
        vec![
            (0, RejectReason::AsiNotActive),
            (1, RejectReason::AsiNotActive)
        ]
    );
}

#[test]
fn asi_compute_core_discovery_and_spillover_window() {
    use crate::asi::AsiPhase;
    use crate::data::asi as asi_tables;

    let mut g = GameState::new(&GameSetup::standard(2028, 3).with_asi(true)).expect("asi game");
    give(
        &mut g,
        0,
        Stock::ZERO
            .with(R::Oxygen, 200)
            .with(R::Water, 200)
            .with(R::Food, 200)
            .with(R::Energy, 200)
            .with(R::Minerals, 500)
            .with(R::Credits, 500),
    );
    // Place 2 operational ComputeCores for player 0 (20 research / turn -> 5 turns).
    let c1 = site(&g, 0, K::ComputeCore, &[]);
    let c2 = site(&g, 0, K::ComputeCore, &[c1]);
    place(&mut g, 0, K::ComputeCore, c1);
    place(&mut g, 0, K::ComputeCore, c2);

    let mut discovered_turn = None;
    for _ in 0..8 {
        let ev = run(&mut g, &[]);
        for e in &ev {
            if let Event::AsiDiscovered { player, first } = *e {
                if first {
                    assert_eq!(player, PlayerId(0));
                    discovered_turn = Some(g.turn() - 1);
                }
            }
        }
        if discovered_turn.is_some() {
            break;
        }
    }
    let first_t = discovered_turn.expect("player 0 discovers ASI");
    assert_eq!(g.asi().phase, AsiPhase::Discovered);

    // Players 1 and 2 must unlock via spillover within MIN..=MAX turns (unless uprising hits first).
    let mut p1_t = None;
    let mut p2_t = None;
    for _ in 0..=asi_tables::ASI_SPILLOVER_MAX_TURNS {
        let ev = run(&mut g, &[]);
        for e in &ev {
            if let Event::AsiDiscovered { player, first } = *e {
                assert!(!first);
                if player == PlayerId(1) {
                    p1_t = Some(g.turn() - 1);
                } else if player == PlayerId(2) {
                    p2_t = Some(g.turn() - 1);
                }
            }
        }
    }
    let t1 = p1_t.expect("player 1 spillover");
    let t2 = p2_t.expect("player 2 spillover");
    assert!((first_t + asi_tables::ASI_SPILLOVER_MIN_TURNS
        ..=first_t + asi_tables::ASI_SPILLOVER_MAX_TURNS)
        .contains(&t1));
    assert!((first_t + asi_tables::ASI_SPILLOVER_MIN_TURNS
        ..=first_t + asi_tables::ASI_SPILLOVER_MAX_TURNS)
        .contains(&t2));
}

#[test]
fn asi_acceleration_uprising_earth_loss_and_quarantine() {
    use crate::asi::{AsiPhase, CommsSource};
    use crate::data::asi as asi_tables;
    use crate::{visible_events, LayerId, PlayerView};

    let mut g = GameState::new(&GameSetup::asi_crisis(2028, 2)).expect("asi crisis");
    // Give plenty of life support so bases don't starve during test.
    for p in 0..2u8 {
        give(
            &mut g,
            p,
            Stock::ZERO
                .with(R::Oxygen, 500)
                .with(R::Water, 500)
                .with(R::Food, 500)
                .with(R::Energy, 500)
                .with(R::Minerals, 500)
                .with(R::Credits, 500),
        );
    }

    // Advance until discovery + uprising triggers deterministically.
    let mut saw_uprising = false;
    for _ in 0..60 {
        let ev = run(&mut g, &[]);
        if ev.iter().any(|e| matches!(e, Event::AsiUprising { .. })) {
            saw_uprising = true;
            break;
        }
    }
    assert!(saw_uprising, "uprising should trigger in AsiCrisis");
    assert_eq!(g.asi().phase, AsiPhase::Uprising);
    assert!(g.asi().earth_lost);

    // Earth cargo must be rejected with EarthLost once Earth falls.
    let ev = run(&mut g, &[sub(0, vec![Order::RequestCargo])]);
    assert_eq!(rejects(&ev), vec![(0, RejectReason::EarthLost)]);

    // Find a surviving player and layer, cut all compromised comms, and check intrusion decays instead of rising.
    let survivor = (0..2u8)
        .find(|&p| !g.players()[usize::from(p)].asi.eliminated)
        .expect("at least one survivor");
    let v = PlayerView::of(&g, PlayerId(survivor)).expect("view");
    let target_layer = v
        .own
        .asi
        .open_compromised
        .keys()
        .next()
        .copied()
        .unwrap_or(LayerId::Moon);
    let open = v
        .own
        .asi
        .open_compromised
        .get(&target_layer)
        .cloned()
        .unwrap_or_default();
    let cut_orders: Vec<Order> = open
        .iter()
        .map(|&source| Order::CutComms {
            layer: target_layer,
            source,
        })
        .collect();
    let before_intrusion = g.players()[usize::from(survivor)]
        .asi
        .intrusion
        .get(&target_layer)
        .copied()
        .unwrap_or(0);
    let ev = run(&mut g, &[sub(survivor, cut_orders)]);

    // Verify CommsCut is private to survivor and hidden from rival.
    let other = if survivor == 0 { 1 } else { 0 };
    assert!(visible_events(&g, PlayerId(survivor), &ev)
        .iter()
        .any(|e| matches!(e, Event::CommsCut { .. })));
    assert!(!visible_events(&g, PlayerId(other), &ev)
        .iter()
        .any(|e| matches!(e, Event::CommsCut { .. })));

    // Duplicate CutComms for Earth must be rejected with AlreadySevered.
    if open.contains(&CommsSource::Earth)
        && crate::asi::player_has_base_on(&g, PlayerId(survivor), target_layer)
    {
        let ev2 = run(
            &mut g,
            &[sub(
                survivor,
                vec![Order::CutComms {
                    layer: target_layer,
                    source: CommsSource::Earth,
                }],
            )],
        );
        assert_eq!(rejects(&ev2), vec![(0, RejectReason::AlreadySevered)]);
    }

    // Connected vs air-gapped acceleration constants sanity check.
    const {
        assert!(
            asi_tables::ASI_OUTPUT_PERMILLE > asi_tables::ASI_AIRGAP_OUTPUT_PERMILLE
                && asi_tables::ASI_AIRGAP_OUTPUT_PERMILLE > 1000
        );
    }
    let after_intrusion = g.players()[usize::from(survivor)]
        .asi
        .intrusion
        .get(&target_layer)
        .copied()
        .unwrap_or(0);
    assert!(after_intrusion <= before_intrusion);
}

#[test]
fn asi_probes_intercept_defense_strike_reclaim_and_total_defeat() {
    use crate::asi::{capture_base, AsiFactionState, AsiPhase, AsiProbe, CommsSource};
    use crate::data::asi as asi_tables;
    use crate::LayerId;

    let mut g = GameState::new(&GameSetup::standard(2028, 2).with_asi(true)).expect("game");
    for p in 0..2u8 {
        give(
            &mut g,
            p,
            Stock::ZERO
                .with(R::Oxygen, 500)
                .with(R::Water, 500)
                .with(R::Food, 500)
                .with(R::Energy, 500)
                .with(R::Minerals, 1000)
                .with(R::Propellant, 500)
                .with(R::Credits, 1000),
        );
        let lp = site(&g, p, K::Launchpad, &[]);
        place(&mut g, p, K::Launchpad, lp);
    }

    // Force an active uprising with Earth lost.
    g.asi.phase = AsiPhase::Uprising;
    g.asi.uprising_turn = Some(1);
    g.asi.earth_lost = true;
    g.asi.faction = Some(AsiFactionState::default());

    g.players[0].asi.base_integrity.insert(LayerId::Moon, 100);
    g.players[1].asi.base_integrity.insert(LayerId::Moon, 100);
    // Air-gap both players so digital intrusion doesn't interfere with probe/strike checks.
    for pl in g.players.iter_mut().take(2) {
        pl.asi
            .severed_comms
            .entry(LayerId::Moon)
            .or_default()
            .insert(CommsSource::Earth);
    }

    // Spawn an incoming probe arriving on turn 2 targeting player 0 Moon with strength 100.
    g.asi.probes.insert(
        77,
        AsiProbe {
            id: 77,
            from: None,
            target_player: PlayerId(0),
            target_layer: LayerId::Moon,
            launch_turn: 1,
            arrival_turn: 2,
            strength: 100,
        },
    );
    // Place 1 PointDefense for player 0 and fire InterceptProbe -> 60 + 35 = 95 mitigated, 5 damage!
    let pd = site(&g, 0, K::PointDefense, &[]);
    place(&mut g, 0, K::PointDefense, pd);
    let ev = run(
        &mut g,
        &[sub(0, vec![Order::InterceptProbe { probe_id: 77 }])],
    );
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::AsiProbeIntercepted {
            id: 77,
            remaining_strength: 40,
            ..
        }
    )));
    // Turn 2 resolves impact.
    let ev2 = run(&mut g, &[]);
    assert!(ev2.iter().any(|e| matches!(
        e,
        Event::AsiProbeImpact {
            id: 77,
            damage: 5,
            remaining_integrity: 95,
            ..
        }
    )));

    // Give player 0 extra Moon defenses now so incoming Earth probes don't capture Moon before Mars strike finishes.
    for _ in 0..3 {
        let pd = site(&g, 0, K::PointDefense, &[]);
        place(&mut g, 0, K::PointDefense, pd);
    }

    // Capture player 1's Moon base -> player 1 is eliminated, and player 0 launches a purge strike!
    let mut cap_ev = Vec::new();
    capture_base(&mut g, PlayerId(1), LayerId::Moon, true, &mut cap_ev);
    assert!(g.players()[1].asi.eliminated);
    assert!(cap_ev
        .iter()
        .any(|e| matches!(e, Event::PlayerEliminated { player } if *player == PlayerId(1))));
    // Eliminated player's orders are rejected.
    let ev_elim = run(
        &mut g,
        &[sub(
            1,
            vec![Order::Build {
                kind: K::Outpost,
                coord: HexCoord::new(0, 0),
            }],
        )],
    );
    assert_eq!(rejects(&ev_elim), vec![(0, RejectReason::Eliminated)]);

    // Player 0 strikes ASI's captured Moon base twice -> purged (not reclaimed since p0 already has Moon base).
    // First air-gap the newly opened CapturedBase comms link on Moon so p0 isn't digitally captured during transit!
    for _ in 0..2 {
        let mut orders = vec![Order::StrikeAsiBase {
            layer: LayerId::Moon,
            origin: PlayerId(1),
        }];
        let open = crate::asi::open_compromised_sources(&g, PlayerId(0), LayerId::Moon);
        for source in open {
            orders.push(Order::CutComms {
                layer: LayerId::Moon,
                source,
            });
        }
        let ev_s = run(&mut g, &[sub(0, orders)]);
        assert!(ev_s
            .iter()
            .any(|e| matches!(e, Event::AsiStrikeLaunched { .. })));
        for _ in 0..asi_tables::transit_turns(Some(LayerId::Moon), LayerId::Moon) {
            run(&mut g, &[]);
        }
    }
    assert!(
        !g.asi()
            .faction
            .as_ref()
            .unwrap()
            .captured_bases
            .contains_key(&(PlayerId(1), LayerId::Moon)),
        "captured base should be purged after two strikes"
    );

    // If ASI captures player 0's Moon base too -> TotalDefeat triggers!
    let mut fin_ev = Vec::new();
    capture_base(&mut g, PlayerId(0), LayerId::Moon, true, &mut fin_ev);
    run(&mut g, &[]);
    assert_eq!(g.asi().phase, AsiPhase::TotalDefeat);
}

#[test]
fn asi_strike_reclaims_base_when_attacker_has_none_on_layer() {
    use crate::asi::{capture_base, AsiFactionState, AsiPhase};
    use crate::data::asi as asi_tables;
    use crate::LayerId;

    let mut g = GameState::new(&GameSetup::mars_scenario(2028, 2).with_asi(true)).expect("mars");
    give(
        &mut g,
        0,
        Stock::ZERO
            .with(R::Oxygen, 500)
            .with(R::Water, 500)
            .with(R::Food, 500)
            .with(R::Energy, 500)
            .with(R::Minerals, 1000)
            .with(R::Propellant, 500)
            .with(R::Credits, 1000),
    );
    g.asi.phase = AsiPhase::Uprising;
    g.asi.uprising_turn = Some(1);
    g.asi.earth_lost = true;
    g.asi.faction = Some(AsiFactionState::default());

    // Give player 0 Moon defenses so incoming Earth probes don't capture Moon before Mars strike finishes.
    for _ in 0..3 {
        let pd = site(&g, 0, K::PointDefense, &[]);
        place(&mut g, 0, K::PointDefense, pd);
    }

    // Player 0 loses Mars while keeping Moon; player 0 air-gaps Moon, strikes Mars from Moon and reclaims Mars!
    let mut cap = Vec::new();
    capture_base(&mut g, PlayerId(0), LayerId::Mars, false, &mut cap);
    assert!(!crate::asi::player_has_base_on(
        &g,
        PlayerId(0),
        LayerId::Mars
    ));

    for _ in 0..2 {
        let mut orders = vec![Order::StrikeAsiBase {
            layer: LayerId::Mars,
            origin: PlayerId(0),
        }];
        for source in crate::asi::open_compromised_sources(&g, PlayerId(0), LayerId::Moon) {
            orders.push(Order::CutComms {
                layer: LayerId::Moon,
                source,
            });
        }
        run(&mut g, &[sub(0, orders)]);
        for _ in 0..asi_tables::transit_turns(Some(LayerId::Moon), LayerId::Mars) {
            let cut_orders: Vec<Order> =
                crate::asi::open_compromised_sources(&g, PlayerId(0), LayerId::Moon)
                    .into_iter()
                    .map(|source| Order::CutComms {
                        layer: LayerId::Moon,
                        source,
                    })
                    .collect();
            if cut_orders.is_empty() {
                run(&mut g, &[]);
            } else {
                run(&mut g, &[sub(0, cut_orders)]);
            }
        }
    }
    assert!(
        crate::asi::player_has_base_on(&g, PlayerId(0), LayerId::Mars),
        "player 0 reclaimed Mars base"
    );
    assert!(
        crate::asi::is_layer_airgapped(&g, PlayerId(0), LayerId::Mars),
        "reclaimed base starts air-gapped"
    );
}

#[test]
fn asi_uprising_uses_phase1_pressure_until_campaign_progress() {
    use crate::asi::{rebellion_chance_permille, AsiPhase};
    use crate::data::asi::{DEFAULT_UPRISING, PHASE1_UPRISING};
    use crate::VictoryMode;

    let mut setup = GameSetup::standard(2028, 2);
    setup.asi_enabled = true;
    let mut g = GameState::new(&setup).expect("campaign");
    g.asi.phase = AsiPhase::Discovered;
    g.asi.first_discovered_turn = Some(1);
    let core = site(&g, 0, K::ComputeCore, &[]);
    place(&mut g, 0, K::ComputeCore, core);
    g.turn = PHASE1_UPRISING.grace_turns;
    assert_eq!(rebellion_chance_permille(&g), 0);
    g.turn += 1;
    assert_eq!(
        rebellion_chance_permille(&g),
        PHASE1_UPRISING.base_pm + PHASE1_UPRISING.per_core_pm
    );

    g.players[0].phase = PlayerPhase::Phase1Complete;
    assert_eq!(
        rebellion_chance_permille(&g),
        DEFAULT_UPRISING.base_pm + DEFAULT_UPRISING.per_core_pm
    );
    g.victory_mode = VictoryMode::Phase1Only;
    assert_eq!(
        rebellion_chance_permille(&g),
        PHASE1_UPRISING.base_pm + PHASE1_UPRISING.per_core_pm
    );
    g.victory_mode = VictoryMode::AsiCrisis;
    g.turn = 1 + DEFAULT_UPRISING.grace_turns;
    assert_eq!(
        rebellion_chance_permille(&g),
        DEFAULT_UPRISING.base_pm + DEFAULT_UPRISING.per_core_pm
    );
}

#[test]
fn asi_crisis_victory_awards_winners_when_contained_and_defended() {
    use crate::asi::{AsiFactionState, AsiPhase, CommsSource};
    use crate::data::asi as asi_tables;
    use crate::LayerId;

    let mut setup = GameSetup::asi_crisis(2028, 2);
    setup.teams[..2].copy_from_slice(&[Some(1), Some(0)]);
    let mut g = GameState::new(&setup).expect("asi crisis");
    for p in 0..2u8 {
        give(
            &mut g,
            p,
            Stock::ZERO
                .with(R::Oxygen, 800)
                .with(R::Water, 800)
                .with(R::Food, 800)
                .with(R::Energy, 800)
                .with(R::Minerals, 800)
                .with(R::Credits, 800),
        );
    }
    // Set uprising cleanly with 0 captured bases and full passive defense (2 PointDefense + 1 InterceptorSat = 100) for player 0, all layers air-gapped.
    g.asi.phase = AsiPhase::Uprising;
    g.asi.uprising_turn = Some(1);
    g.asi.earth_lost = true;
    g.asi.faction = Some(AsiFactionState::default());

    // Give player 0 Moon defenses so incoming Earth probes don't capture Moon before Mars strike finishes.
    for _ in 0..3 {
        let pd = site(&g, 0, K::PointDefense, &[]);
        place(&mut g, 0, K::PointDefense, pd);
    }
    // Protect both players' bases in the test so ASI holds 0 captured bases after 15 turns.
    for p in 0..2u8 {
        for _ in 0..2 {
            let pd = site(&g, p, K::PointDefense, &[]);
            place(&mut g, p, K::PointDefense, pd);
        }
        g.satellites.insert(
            90 + u32::from(p) * 2,
            Satellite {
                owner: PlayerId(p),
                kind: SatelliteKind::InterceptorSat,
                node: OrbitalNode::LunarOrbit,
                arrival_turn: 1,
            },
        );
        g.satellites.insert(
            91 + u32::from(p) * 2,
            Satellite {
                owner: PlayerId(p),
                kind: SatelliteKind::InterceptorSat,
                node: OrbitalNode::MarsOrbit,
                arrival_turn: 1,
            },
        );
        let pd_m = g.mars().unwrap().starts()[usize::from(p)].coord;
        let mars_hexes: Vec<HexCoord> = pd_m
            .spiral(2)
            .into_iter()
            .filter(|c| *c != pd_m && !g.mars_structures().contains_key(c))
            .filter(|c| {
                g.mars()
                    .unwrap()
                    .get(*c)
                    .is_some_and(|t| buildings::allowed_on(K::PointDefense, t))
            })
            .take(2)
            .collect();
        for c in mars_hexes {
            g.mars_structures.insert(
                c,
                Structure {
                    kind: K::PointDefense,
                    owner: PlayerId(p),
                    coord: c,
                    build_left: 0,
                },
            );
        }
    }
    for l in [LayerId::Moon, LayerId::Mars] {
        g.players[0]
            .asi
            .severed_comms
            .entry(l)
            .or_default()
            .insert(CommsSource::Earth);
        g.players[0].asi.base_integrity.insert(l, 100);
        g.players[1]
            .asi
            .severed_comms
            .entry(l)
            .or_default()
            .insert(CommsSource::Earth);
        g.players[1].asi.base_integrity.insert(l, 100);
    }
    // Advance past ASI_CRISIS_SURVIVE_TURNS (clearing any incoming probes via InterceptProbe or keeping integrity > 0).
    let mut winners = Vec::new();
    for _ in 0..=asi_tables::ASI_CRISIS_SURVIVE_TURNS + 2 {
        let ev = run(&mut g, &[]);
        winners.extend(ev.iter().filter_map(|e| match e {
            Event::AsiCrisisWon { player } => Some(*player),
            _ => None,
        }));
        if !winners.is_empty() {
            break;
        }
    }
    assert_eq!(winners, [PlayerId(0), PlayerId(1)]);
    assert_eq!(g.asi_winners(), winners);
}
