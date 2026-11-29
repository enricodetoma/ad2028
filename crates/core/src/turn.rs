//! Simultaneous turn resolution.
//!
//! Every submission is judged against the **same snapshot** (the state at the start of the turn).
//! Resolution is independent of the order in which submissions arrive:
//!
//! 1. Orders are flattened and sorted canonically by `(phase, player id, command index)`.
//! 2. Each order is validated in that order. Affordability, launcher capacity and cargo limits are
//!    judged against the turn-start state minus what the same player's earlier accepted orders
//!    reserve (bounces in step 3 do *not* retroactively free budget).
//! 3. **Conflict rules (placeholder, see `docs/stage-3-plan.md` step 3.11):**
//!    * different players building on the same hex in the same turn: *all* of those orders bounce;
//!    * launches to a node with fewer free slots than requested: if two or more players asked,
//!      *all* requests for that node bounce; if only one player asked, the first ones in canonical
//!      order get the slots and the rest are rejected as `SlotsFull`.
//!
//!    Bounced orders cost nothing.
//! 4. Surviving orders are applied in canonical order and paid from the real stock.
//! 5. End of turn, in this order: Earth cargo arrives, the economy runs (production, upkeep,
//!    shortages), satellites arrive, construction progresses, the climate advances, goals are
//!    evaluated, vision is updated and the turn counter advances.
//!
//! Bad orders never abort the turn; they produce [`Event::OrderRejected`]. Only a malformed
//! submission set (unknown or duplicated player) is a [`TurnError`], checked before any change.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::buildings;
use crate::data::orbit::{self, OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::goals::GoalId;
use crate::hex::HexCoord;
use crate::ids::PlayerId;
use crate::orders::{Order, RejectReason, Submission};
use crate::resources::{ResourceKind, Stock};
use crate::state::{GameState, Satellite, Structure, StructureKind};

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
    /// A life-support resource ran dry; production of other goods stops this turn.
    LifeSupportShortage {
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
    /// A goal was completed.
    GoalCompleted {
        /// Who.
        player: PlayerId,
        /// Which goal.
        goal: GoalId,
    },
    /// A player finished all four goals.
    Phase1Completed {
        /// Who.
        player: PlayerId,
    },
    /// A player unlocked Mars first (the "Martian Pioneer" perk).
    MartianPioneer {
        /// Who.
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

struct Entry {
    phase: u8,
    player: PlayerId,
    index: u16,
    order: Order,
}

#[derive(Clone, Copy)]
enum Accepted {
    Build {
        kind: StructureKind,
        coord: HexCoord,
        cost: Stock,
    },
    Demolish {
        coord: HexCoord,
    },
    Cargo {
        cost: Stock,
    },
    Launch {
        kind: SatelliteKind,
        node: OrbitalNode,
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
    targeted: BTreeSet<HexCoord>,
    demolished: BTreeSet<HexCoord>,
    cargo_pending: usize,
    mass_driver_left: u32,
    launchpad_left: u32,
    launchers_total: u32,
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
            (
                p.id,
                Running {
                    stock: p.stock,
                    targeted: BTreeSet::new(),
                    demolished: BTreeSet::new(),
                    cargo_pending: p.cargo_due.len(),
                    mass_driver_left: md,
                    launchpad_left: lp,
                    launchers_total: md.saturating_add(lp),
                },
            )
        })
        .collect();
    let mut rejected: Vec<Event> = Vec::new();
    let mut pending: Vec<Pending> = Vec::new();

    for e in &entries {
        let verdict = if usize::from(e.index) >= rules::MAX_ORDERS_PER_TURN {
            Err(RejectReason::TooManyOrders)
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

    // 3a. Hex conflicts: different players building on the same hex all bounce.
    let mut by_coord: BTreeMap<HexCoord, Vec<PlayerId>> = BTreeMap::new();
    for p in &pending {
        if let Accepted::Build { coord, .. } = p.what {
            by_coord.entry(coord).or_default().push(p.player);
        }
    }
    let mut contested: Vec<Event> = Vec::new();
    let mut bounced_hexes: BTreeSet<HexCoord> = BTreeSet::new();
    for (coord, mut players) in by_coord {
        players.sort();
        players.dedup();
        if players.len() > 1 {
            bounced_hexes.insert(coord);
            contested.push(Event::HexContested {
                coord,
                contenders: players,
            });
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
    let mut dropped: BTreeSet<usize> = BTreeSet::new();
    for (node, idxs) in requests {
        let free = node
            .slots()
            .saturating_sub(occupied.get(&node).copied().unwrap_or(0));
        if u32::try_from(idxs.len()).unwrap_or(u32::MAX) <= free {
            continue;
        }
        let mut players: Vec<PlayerId> = idxs
            .iter()
            .filter_map(|i| pending.get(*i).map(|p| p.player))
            .collect();
        players.sort();
        players.dedup();
        if players.len() > 1 {
            contested.push(Event::SlotContested {
                node,
                contenders: players,
            });
            dropped.extend(idxs);
        } else {
            for i in idxs.iter().skip(free as usize) {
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
    }

    // 4. Apply survivors in canonical order.
    let mut applied: Vec<Event> = Vec::new();
    for (i, p) in pending.iter().enumerate() {
        if dropped.contains(&i) {
            continue;
        }
        if let Accepted::Build { coord, .. } = p.what {
            if bounced_hexes.contains(&coord) {
                continue;
            }
        }
        apply(state, p, &mut applied, &mut rejected);
    }

    // 5. End of turn.
    let mut tail: Vec<Event> = Vec::new();
    crate::economy::run(state, &mut tail);
    crate::climate::run(state, &mut tail);
    crate::goals::evaluate(state, &mut tail);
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

/// Static validation of one order. Reserves budget in `run` when accepted.
fn validate(
    state: &GameState,
    player: PlayerId,
    order: &Order,
    run: &mut Running,
) -> Result<Accepted, RejectReason> {
    let superpower = state.player(player).map(|p| p.superpower);
    match *order {
        Order::Build { kind, coord } => {
            if !buildings::is_orderable(kind) {
                return Err(RejectReason::NotOrderable);
            }
            let tile = state.map.get(coord).ok_or(RejectReason::OffMap)?;
            if !buildings::allowed_on(kind, tile) {
                return Err(
                    if !tile.terrain.is_buildable() && kind != StructureKind::IceMiner {
                        RejectReason::NotBuildable
                    } else {
                        RejectReason::NotAllowedHere
                    },
                );
            }
            if state.structures.contains_key(&coord) {
                return Err(RejectReason::Occupied);
            }
            if run.targeted.contains(&coord) {
                return Err(RejectReason::DuplicateTarget);
            }
            let in_range = state
                .structures
                .values()
                .any(|s| s.owner == player && s.coord.distance(coord) <= rules::BUILD_MAX_RANGE);
            if !in_range {
                return Err(RejectReason::OutOfRange);
            }
            let cost = buildings::cost(kind)
                .scaled_permille(superpower.map_or(1000, |s| s.build_cost_permille()));
            let left = pay(&run.stock, &cost)?;
            run.stock = left;
            run.targeted.insert(coord);
            Ok(Accepted::Build { kind, coord, cost })
        }
        Order::Demolish { coord } => {
            let s = state
                .structures
                .get(&coord)
                .filter(|s| s.owner == player)
                .ok_or(RejectReason::NotYours)?;
            if s.kind == StructureKind::Base {
                return Err(RejectReason::CannotDemolishBase);
            }
            if !run.demolished.insert(coord) {
                return Err(RejectReason::DuplicateTarget);
            }
            Ok(Accepted::Demolish { coord })
        }
        Order::RequestCargo => {
            if run.cargo_pending >= rules::MAX_CARGO_PENDING {
                return Err(RejectReason::CargoPending);
            }
            let permille = superpower.map_or(1000, |s| s.cargo_cost_permille());
            let cost = rules::CARGO_COST.scaled_permille(permille);
            run.stock = pay(&run.stock, &cost)?;
            run.cargo_pending += 1;
            Ok(Accepted::Cargo { cost })
        }
        Order::Launch { kind, to } => {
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
            let permille = superpower.map_or(1000, |s| s.launch_cost_permille());
            let cost = kind
                .cost()
                .saturating_add(&launch_cost.scaled_permille(permille));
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
    let (bonus, stock) = match state.players.get(pi) {
        Some(pl) => (pl.superpower.build_turns_bonus(), pl.stock),
        None => return,
    };
    let charge = |cost: &Stock| stock.checked_sub(cost).filter(|s| s.covers(&Stock::ZERO));
    let outcome: Option<Stock> = match p.what {
        Accepted::Build { cost, .. } | Accepted::Cargo { cost } | Accepted::Launch { cost, .. } => {
            charge(&cost)
        }
        Accepted::Demolish { .. } => Some(stock),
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
        Accepted::Build { kind, coord, .. } => {
            let base = buildings::build_turns(kind);
            let turns = if base == 0 {
                0
            } else {
                base.saturating_sub(bonus).max(1)
            };
            state.structures.insert(
                coord,
                Structure {
                    kind,
                    owner: p.player,
                    coord,
                    build_left: turns,
                },
            );
            applied.push(Event::ConstructionStarted {
                player: p.player,
                kind,
                coord,
            });
        }
        Accepted::Demolish { coord } => {
            if let Some(s) = state.structures.remove(&coord) {
                let refund =
                    buildings::cost(s.kind).scaled_permille(1000 / rules::DEMOLISH_REFUND_DIVISOR);
                new_stock = new_stock.saturating_add_capped(&refund, rules::STOCK_CAP);
                applied.push(Event::StructureDemolished {
                    player: p.player,
                    kind: s.kind,
                    coord,
                });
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
    }
    if let Some(pl) = state.players.get_mut(pi) {
        pl.stock = new_stock;
    }
}
