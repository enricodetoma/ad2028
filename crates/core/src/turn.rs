//! Simultaneous turn resolution.
//!
//! Every submission is judged against the **same snapshot** (the state at the start of the turn).
//! Resolution is independent of the order in which submissions arrive:
//!
//! 1. Orders are flattened and sorted canonically by `(phase, player id, command index)`.
//! 2. Each order is validated in that order. Affordability is judged against the stock at turn
//!    start minus what the same player's earlier accepted orders reserve (bounces in step 3 do
//!    *not* retroactively free budget).
//! 3. **Conflict rule (placeholder):** if two or more different players target the same hex in
//!    the same turn, *all* of those orders bounce: nobody builds there and nobody pays.
//! 4. Surviving orders are applied in canonical order.
//! 5. Income is paid from the structures that exist after construction.
//!
//! Bad orders never abort the turn; they produce [`Event::OrderRejected`]. Only a malformed
//! submission set (unknown or duplicated player) is a [`TurnError`], checked before any change.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::rules;
use crate::hex::HexCoord;
use crate::ids::PlayerId;
use crate::orders::{Order, RejectReason, Submission};
use crate::resources::Stock;
use crate::state::{GameState, Structure, StructureKind};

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
    /// Several players targeted the same hex; none got it.
    HexContested {
        /// The contested hex.
        coord: HexCoord,
        /// The players who targeted it, in id order.
        contenders: Vec<PlayerId>,
    },
    /// An outpost was founded.
    OutpostBuilt {
        /// Owner.
        player: PlayerId,
        /// Where.
        coord: HexCoord,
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
    /// Events: rejections, contests, constructions, then `TurnAdvanced`.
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

struct Entry {
    phase: u8,
    player: PlayerId,
    index: u16,
    order: Order,
}

struct Pending {
    player: PlayerId,
    index: u16,
    coord: HexCoord,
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
    let mut remaining: BTreeMap<PlayerId, Stock> =
        state.players.iter().map(|p| (p.id, p.stock)).collect();
    let mut targeted: BTreeSet<(PlayerId, HexCoord)> = BTreeSet::new();
    let mut rejected: Vec<Event> = Vec::new();
    let mut pending: Vec<Pending> = Vec::new();

    for e in &entries {
        let Order::BuildOutpost { coord } = e.order;
        let verdict = if usize::from(e.index) >= rules::MAX_ORDERS_PER_TURN {
            Err(RejectReason::TooManyOrders)
        } else {
            let stock = remaining.get(&e.player).copied().unwrap_or(Stock::ZERO);
            check_outpost(state, e.player, coord, &stock, &targeted)
        };
        match verdict {
            Ok(left) => {
                targeted.insert((e.player, coord));
                remaining.insert(e.player, left);
                pending.push(Pending {
                    player: e.player,
                    index: e.index,
                    coord,
                });
            }
            Err(reason) => rejected.push(Event::OrderRejected {
                player: e.player,
                index: e.index,
                reason,
            }),
        }
    }

    // 3. Conflicts: different players on the same hex all bounce.
    let mut by_coord: BTreeMap<HexCoord, Vec<PlayerId>> = BTreeMap::new();
    for p in &pending {
        by_coord.entry(p.coord).or_default().push(p.player);
    }
    let mut contested: Vec<Event> = Vec::new();
    let mut bounced: BTreeSet<HexCoord> = BTreeSet::new();
    for (coord, mut players) in by_coord {
        players.sort();
        players.dedup();
        if players.len() > 1 {
            bounced.insert(coord);
            contested.push(Event::HexContested {
                coord,
                contenders: players,
            });
        }
    }

    // 4. Apply survivors in canonical order.
    let mut built: Vec<Event> = Vec::new();
    for p in pending.iter().filter(|p| !bounced.contains(&p.coord)) {
        let paid = state
            .players
            .iter_mut()
            .find(|pl| pl.id == p.player)
            .and_then(|pl| pl.stock.checked_sub(&rules::OUTPOST_COST).map(|s| (pl, s)));
        match paid {
            Some((pl, left)) => {
                pl.stock = left;
                state.structures.insert(
                    p.coord,
                    Structure {
                        kind: StructureKind::Outpost,
                        owner: p.player,
                        coord: p.coord,
                    },
                );
                built.push(Event::OutpostBuilt {
                    player: p.player,
                    coord: p.coord,
                });
            }
            None => rejected.push(Event::OrderRejected {
                player: p.player,
                index: p.index,
                reason: RejectReason::CannotAfford,
            }),
        }
    }

    // 5. Income.
    for pl in &mut state.players {
        for s in state.structures.values().filter(|s| s.owner == pl.id) {
            pl.stock = pl
                .stock
                .saturating_add_capped(&rules::income_of(s.kind), rules::STOCK_CAP);
        }
    }

    let resolved = state.turn;
    state.turn = state.turn.saturating_add(1);

    let mut events = rejected;
    events.extend(contested);
    events.extend(built);
    events.push(Event::TurnAdvanced { turn: state.turn });
    Ok(TurnReport { resolved, events })
}

/// Static validation of one outpost order. Returns the player's remaining stock if accepted.
fn check_outpost(
    state: &GameState,
    player: PlayerId,
    coord: HexCoord,
    stock: &Stock,
    targeted: &BTreeSet<(PlayerId, HexCoord)>,
) -> Result<Stock, RejectReason> {
    let tile = state.map.get(coord).ok_or(RejectReason::OffMap)?;
    if !tile.terrain.is_buildable() {
        return Err(RejectReason::NotBuildable);
    }
    if state.structures.contains_key(&coord) {
        return Err(RejectReason::Occupied);
    }
    if targeted.contains(&(player, coord)) {
        return Err(RejectReason::DuplicateTarget);
    }
    let in_range = state
        .structures
        .values()
        .any(|s| s.owner == player && s.coord.distance(coord) <= rules::OUTPOST_MAX_RANGE);
    if !in_range {
        return Err(RejectReason::OutOfRange);
    }
    if !stock.covers(&rules::OUTPOST_COST) {
        return Err(RejectReason::CannotAfford);
    }
    stock
        .checked_sub(&rules::OUTPOST_COST)
        .ok_or(RejectReason::CannotAfford)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::ResourceKind;
    use crate::state::GameSetup;

    fn game(players: u8) -> GameState {
        GameState::new(&GameSetup::standard(2028, players)).expect("game")
    }

    fn sub(player: u8, orders: Vec<Order>) -> Submission {
        Submission {
            player: PlayerId(player),
            orders,
        }
    }

    fn build(coord: HexCoord) -> Order {
        Order::BuildOutpost { coord }
    }

    /// A buildable, unoccupied hex within `range` of `from`, smallest ring order first.
    fn free_hex_near(state: &GameState, from: HexCoord, range: u32, skip: &[HexCoord]) -> HexCoord {
        from.spiral(range)
            .into_iter()
            .filter(|c| *c != from && !skip.contains(c))
            .filter(|c| {
                state
                    .map()
                    .get(*c)
                    .is_some_and(|t| t.terrain.is_buildable())
            })
            .find(|c| !state.structures().contains_key(c))
            .expect("a free buildable hex nearby")
    }

    fn base_of(state: &GameState, p: u8) -> HexCoord {
        state.map().starts()[usize::from(p)].coord
    }

    fn minerals(state: &GameState, p: u8) -> i64 {
        state
            .player(PlayerId(p))
            .expect("player")
            .stock
            .get(ResourceKind::Minerals)
    }

    #[test]
    fn new_game_has_a_base_and_starting_stock_per_player() {
        let g = game(3);
        assert_eq!(g.turn(), 1);
        assert_eq!(g.players().len(), 3);
        assert_eq!(g.structures().len(), 3);
        for (i, p) in g.players().iter().enumerate() {
            assert_eq!(p.id, PlayerId(i as u8));
            assert_eq!(p.team, p.id.solo_team());
            assert_eq!(p.stock, rules::STARTING_STOCK);
            let s = g.structures().get(&base_of(&g, i as u8)).expect("base");
            assert_eq!((s.kind, s.owner), (StructureKind::Base, p.id));
        }
    }

    #[test]
    fn empty_turn_pays_income_and_advances() {
        let mut g = game(2);
        let before = minerals(&g, 0);
        let report = resolve_turn(&mut g, &[]).expect("turn");
        assert_eq!(report.resolved, 1);
        assert_eq!(report.events, vec![Event::TurnAdvanced { turn: 2 }]);
        assert_eq!(g.turn(), 2);
        assert_eq!(minerals(&g, 0), before + 5);
    }

    #[test]
    fn building_an_outpost_costs_resources_and_pays_income() {
        let mut g = game(2);
        let target = free_hex_near(&g, base_of(&g, 0), 2, &[]);
        let report = resolve_turn(&mut g, &[sub(0, vec![build(target)])]).expect("turn");
        assert!(report.events.contains(&Event::OutpostBuilt {
            player: PlayerId(0),
            coord: target
        }));
        assert_eq!(
            g.structures().get(&target).map(|s| s.kind),
            Some(StructureKind::Outpost)
        );
        // 200 start - 40 cost + 5 base income + 3 outpost income; the other player just earns 5.
        assert_eq!(minerals(&g, 0), 200 - 40 + 5 + 3);
        assert_eq!(minerals(&g, 1), 205);
    }

    #[test]
    fn rejections_cover_each_rule() {
        let mut g = game(2);
        let base = base_of(&g, 0);
        let near = free_hex_near(&g, base, 2, &[]);
        let far = HexCoord::ORIGIN
            .ring(g.map().radius())
            .into_iter()
            .next()
            .expect("ring");
        let off_map = HexCoord::new(1000, 1000);
        let crater = g
            .map()
            .coords()
            .into_iter()
            .find(|c| g.map().get(*c).is_some_and(|t| !t.terrain.is_buildable()))
            .expect("non-buildable hex");
        let orders = vec![
            build(off_map), // 0
            build(crater),  // 1
            build(base),    // 2 occupied
            build(far),     // 3 out of range (or not buildable)
            build(near),    // 4 ok
            build(near),    // 5 duplicate
        ];
        let report = resolve_turn(&mut g, &[sub(0, orders)]).expect("turn");
        let reasons: Vec<(u16, RejectReason)> = report
            .events
            .iter()
            .filter_map(|e| match e {
                Event::OrderRejected { index, reason, .. } => Some((*index, *reason)),
                _ => None,
            })
            .collect();
        assert!(reasons.contains(&(0, RejectReason::OffMap)));
        assert!(reasons.contains(&(1, RejectReason::NotBuildable)));
        assert!(reasons.contains(&(2, RejectReason::Occupied)));
        assert!(reasons
            .iter()
            .any(|(i, r)| *i == 3
                && matches!(r, RejectReason::OutOfRange | RejectReason::NotBuildable)));
        assert!(reasons.contains(&(5, RejectReason::DuplicateTarget)));
        assert!(!reasons.iter().any(|(i, _)| *i == 4));
        assert!(g.structures().contains_key(&near));
    }

    #[test]
    fn budget_is_spent_in_command_order() {
        let mut g = game(1);
        // 200 minerals / 40 each = 5 affordable outposts.
        let base = base_of(&g, 0);
        let mut targets: Vec<HexCoord> = Vec::new();
        for _ in 0..7 {
            let t = free_hex_near(&g, base, 3, &targets);
            targets.push(t);
        }
        let orders: Vec<Order> = targets.iter().map(|c| build(*c)).collect();
        let report = resolve_turn(&mut g, &[sub(0, orders)]).expect("turn");
        let built = report
            .events
            .iter()
            .filter(|e| matches!(e, Event::OutpostBuilt { .. }))
            .count();
        assert_eq!(built, 5);
        for i in [5u16, 6] {
            assert!(report.events.contains(&Event::OrderRejected {
                player: PlayerId(0),
                index: i,
                reason: RejectReason::CannotAfford
            }));
        }
        // Earlier commands win: the first five targets were built.
        for t in &targets[..5] {
            assert!(g.structures().contains_key(t));
        }
    }

    #[test]
    fn too_many_orders_are_rejected() {
        let mut g = game(1);
        let t = free_hex_near(&g, base_of(&g, 0), 2, &[]);
        let mut orders: Vec<Order> =
            vec![build(HexCoord::new(1000, 0)); rules::MAX_ORDERS_PER_TURN];
        orders.push(build(t));
        let report = resolve_turn(&mut g, &[sub(0, orders)]).expect("turn");
        assert!(report.events.contains(&Event::OrderRejected {
            player: PlayerId(0),
            index: rules::MAX_ORDERS_PER_TURN as u16,
            reason: RejectReason::TooManyOrders,
        }));
        assert!(!g.structures().contains_key(&t));
    }

    /// Two players on the same hex: nobody builds, nobody pays.
    #[test]
    fn contested_hex_bounces_everyone_and_costs_nothing() {
        let mut g = game(2);
        let target = free_hex_near(&g, base_of(&g, 0), 2, &[]);
        // Give player 1 a foothold next to the target so the hex is in range for both.
        let foothold = free_hex_near(&g, target, 1, &[]);
        g.structures.insert(
            foothold,
            Structure {
                kind: StructureKind::Outpost,
                owner: PlayerId(1),
                coord: foothold,
            },
        );
        let (m0, m1) = (minerals(&g, 0), minerals(&g, 1));
        let report = resolve_turn(
            &mut g,
            &[sub(1, vec![build(target)]), sub(0, vec![build(target)])],
        )
        .expect("turn");
        assert!(report.events.contains(&Event::HexContested {
            coord: target,
            contenders: vec![PlayerId(0), PlayerId(1)],
        }));
        assert!(!g.structures().contains_key(&target));
        // Only income changed (+5 base; player 1 also has the extra outpost: +3).
        assert_eq!(minerals(&g, 0), m0 + 5);
        assert_eq!(minerals(&g, 1), m1 + 5 + 3);
    }

    #[test]
    fn submission_arrival_order_does_not_matter() {
        let mut a = game(3);
        let mut b = a.clone();
        let subs: Vec<Submission> = (0..3u8)
            .map(|p| {
                let t = free_hex_near(&a, base_of(&a, p), 2, &[]);
                sub(p, vec![build(t), build(HexCoord::new(500, 500))])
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
    fn income_never_exceeds_the_cap() {
        let mut g = game(1);
        g.players[0].stock = Stock::ZERO.with(ResourceKind::Credits, rules::STOCK_CAP);
        resolve_turn(&mut g, &[]).expect("turn");
        assert_eq!(
            g.players[0].stock.get(ResourceKind::Credits),
            rules::STOCK_CAP
        );
    }

    /// Scripted six-turn game. The hash must never change silently: any intentional change to
    /// rules, ordering or generation changes it, and must be called out when updated.
    #[test]
    fn golden_scripted_game_hash() {
        let mut g = game(3);
        for turn in 0..6u32 {
            let subs: Vec<Submission> = (0..3u8)
                .map(|p| {
                    let own: Vec<HexCoord> = g
                        .structures()
                        .values()
                        .filter(|s| s.owner == PlayerId(p))
                        .map(|s| s.coord)
                        .collect();
                    let anchor = own[(turn as usize) % own.len()];
                    let t = free_hex_near(&g, anchor, 3, &[]);
                    let mut orders = vec![build(t)];
                    if turn == 2 {
                        orders.push(build(HexCoord::new(-999, 7))); // always rejected
                    }
                    sub(p, orders)
                })
                .collect();
            resolve_turn(&mut g, &subs).expect("turn");
        }
        assert_eq!(g.turn(), 7);
        let outposts = g
            .structures()
            .values()
            .filter(|s| s.kind == StructureKind::Outpost)
            .count();
        assert_eq!(outposts, 18);
        assert_eq!(g.state_hash(), GOLDEN_SCRIPTED_GAME);
    }

    const GOLDEN_SCRIPTED_GAME: u64 = 15_015_354_023_712_078_400;
}
