//! Local per-turn validation state mirroring `crates/core/src/turn.rs::Running`,
//! built strictly from `PlayerView` (no hidden `GameState`).

use std::collections::BTreeSet;

use ad2028_core::data::buildings::{self, BUILDABLE};
use ad2028_core::data::orbit::{self, OrbitalNode, SatelliteKind};
use ad2028_core::data::rules;
use ad2028_core::{HexCoord, Order, PlayerView, Stock, StructureKind};

use crate::actions::{
    action_space_size, end_turn_action, GLOBAL_LAUNCH_BASE, GLOBAL_REQUEST_CARGO, NUM_BUILD_KINDS,
    NUM_SPATIAL_CHANNELS, PHASE1_LAUNCHES,
};

/// Tracks orders queued by the RL agent during the current turn, enforcing the
/// exact snapshot validation rules of `crates/core/src/turn.rs::validate`.
#[derive(Clone, Debug)]
pub struct TurnPlan {
    pub stock: Stock,
    pub targeted: BTreeSet<HexCoord>,
    pub demolished: BTreeSet<HexCoord>,
    pub cargo_pending: usize,
    pub mass_driver_left: u32,
    pub launchpad_left: u32,
    pub launchers_total: u32,
    pub has_factory: bool,
    pub has_shipyard: bool,
    /// Per-hex flags indexed like `view.tiles`.
    pub in_range: Vec<bool>,
    pub occupied: Vec<bool>,
    pub own_demolishable: Vec<bool>,
    /// Turn-start occupied orbital slots per `OrbitalNode::code()`.
    pub occupied_slots: [u32; OrbitalNode::ALL.len()],
    /// Launches queued this turn per `OrbitalNode::code()`.
    pub queued_launches: [u32; OrbitalNode::ALL.len()],
    /// Queued builds per `BUILDABLE` index this turn.
    pub queued_builds_by_kind: [u32; NUM_BUILD_KINDS],
    /// Queued `ShipyardModule` launches to `LunarOrbit` or `L2` this turn.
    pub queued_shipyard_modules: u32,
    /// Orders accumulated so far this turn.
    pub orders: Vec<Order>,
}

impl TurnPlan {
    /// Initialises a fresh turn plan from `view` (turn-start snapshot).
    pub fn from_view(view: &PlayerView) -> Self {
        let h = view.tiles.len();
        let mut in_range = vec![false; h];
        let mut occupied = vec![false; h];
        let mut own_demolishable = vec![false; h];

        let mut md_ops: u32 = 0;
        let mut lp_ops: u32 = 0;
        let mut has_factory = false;
        let mut has_shipyard = false;

        for s in &view.structures {
            if let Some(idx) = view.index_of(s.coord) {
                occupied[idx] = true;
                if s.owner == view.viewer {
                    if s.kind != StructureKind::Base {
                        own_demolishable[idx] = true;
                    }
                    for c in s.coord.spiral(rules::BUILD_MAX_RANGE) {
                        if let Some(ri) = view.index_of(c) {
                            in_range[ri] = true;
                        }
                    }
                    if s.operational() {
                        match s.kind {
                            StructureKind::MassDriver => md_ops = md_ops.saturating_add(1),
                            StructureKind::Launchpad => lp_ops = lp_ops.saturating_add(1),
                            StructureKind::Factory => has_factory = true,
                            StructureKind::Shipyard => has_shipyard = true,
                            _ => {}
                        }
                    }
                }
            }
        }

        let mass_driver_left = md_ops.saturating_mul(orbit::MASS_DRIVER_CAPACITY);
        let launchpad_left = lp_ops.saturating_mul(orbit::LAUNCHPAD_CAPACITY);
        let launchers_total = mass_driver_left.saturating_add(launchpad_left);

        let mut occupied_slots = [0u32; OrbitalNode::ALL.len()];
        for (_, sat) in &view.satellites {
            let code = sat.node.code() as usize;
            if let Some(slot) = occupied_slots.get_mut(code) {
                *slot = slot.saturating_add(1);
            }
        }

        Self {
            stock: view.own.stock,
            targeted: BTreeSet::new(),
            demolished: BTreeSet::new(),
            cargo_pending: view.own.cargo_due.len(),
            mass_driver_left,
            launchpad_left,
            launchers_total,
            has_factory,
            has_shipyard,
            in_range,
            occupied,
            own_demolishable,
            occupied_slots,
            queued_launches: [0; OrbitalNode::ALL.len()],
            queued_builds_by_kind: [0; NUM_BUILD_KINDS],
            queued_shipyard_modules: 0,
            orders: Vec::with_capacity(rules::MAX_ORDERS_PER_TURN),
        }
    }

    /// Cost of the next launch (Mass Driver slots are consumed before Launchpad slots).
    fn next_launch_cost(&self, view: &PlayerView, kind: SatelliteKind) -> Option<(Stock, bool)> {
        let (base, use_md) = if self.mass_driver_left > 0 {
            (orbit::MASS_DRIVER_COST, true)
        } else if self.launchpad_left > 0 {
            (orbit::LAUNCHPAD_COST, false)
        } else {
            return None;
        };
        let extra = base.scaled_permille(view.own.superpower.launch_cost_permille());
        Some((kind.cost().saturating_add(&extra), use_md))
    }

    /// Fills `mask` (length `action_space_size(view.radius)`) with exact legal-action flags.
    pub fn write_mask(&self, view: &PlayerView, coords: &[HexCoord], mask: &mut [bool]) {
        let h = coords.len();
        debug_assert_eq!(mask.len(), action_space_size(view.radius));
        mask.fill(false);

        let end_idx = end_turn_action(h);
        mask[end_idx] = true;

        if self.orders.len() >= rules::MAX_ORDERS_PER_TURN {
            return;
        }

        let sp = view.own.superpower;

        // 1. Build(kind, hex)
        for (ch, &kind) in BUILDABLE.iter().enumerate() {
            let cost = buildings::cost(kind).scaled_permille(sp.build_cost_permille());
            if !self.stock.covers(&cost) {
                continue;
            }
            let base = ch * h;
            for (hex_idx, &coord) in coords.iter().enumerate() {
                if !self.in_range[hex_idx] || self.occupied[hex_idx] {
                    continue;
                }
                if self.targeted.contains(&coord) {
                    continue;
                }
                if let Some(tile) = view.tiles[hex_idx].as_ref() {
                    if buildings::allowed_on(kind, tile) {
                        mask[base + hex_idx] = true;
                    }
                }
            }
        }

        // 2. Demolish(hex)
        let demolish_base = NUM_BUILD_KINDS * h;
        for (hex_idx, &coord) in coords.iter().enumerate() {
            if self.own_demolishable[hex_idx] && !self.demolished.contains(&coord) {
                mask[demolish_base + hex_idx] = true;
            }
        }

        // 3. Launch(kind, node)
        let spatial_total = NUM_SPATIAL_CHANNELS * h;
        if self.launchers_total > 0 && self.has_factory {
            for (g, &(kind, node)) in PHASE1_LAUNCHES.iter().enumerate() {
                if kind == SatelliteKind::ShipyardModule && !self.has_shipyard {
                    continue;
                }
                let code = node.code() as usize;
                if self.occupied_slots[code].saturating_add(self.queued_launches[code])
                    >= node.slots()
                {
                    continue;
                }
                if let Some((cost, _)) = self.next_launch_cost(view, kind) {
                    if self.stock.covers(&cost) {
                        mask[spatial_total + GLOBAL_LAUNCH_BASE + g] = true;
                    }
                }
            }
        }

        // 4. RequestCargo
        if self.cargo_pending < rules::MAX_CARGO_PENDING {
            let cost = rules::CARGO_COST.scaled_permille(sp.cargo_cost_permille());
            if self.stock.covers(&cost) {
                mask[spatial_total + GLOBAL_REQUEST_CARGO] = true;
            }
        }
    }

    /// Commits a validated `Order` into the local plan. Returns `false` if illegal.
    pub fn apply_order(&mut self, view: &PlayerView, order: Order) -> bool {
        if self.orders.len() >= rules::MAX_ORDERS_PER_TURN {
            return false;
        }
        let sp = view.own.superpower;
        match order {
            Order::Build { kind, coord } => {
                let Some(ch) = BUILDABLE.iter().position(|k| *k == kind) else {
                    return false;
                };
                let Some(hex_idx) = view.index_of(coord) else {
                    return false;
                };
                if !self.in_range[hex_idx]
                    || self.occupied[hex_idx]
                    || self.targeted.contains(&coord)
                {
                    return false;
                }
                let Some(tile) = view.tiles[hex_idx].as_ref() else {
                    return false;
                };
                if !buildings::allowed_on(kind, tile) {
                    return false;
                }
                let cost = buildings::cost(kind).scaled_permille(sp.build_cost_permille());
                // `Stock::checked_sub` only fails on overflow: check affordability like the mask.
                if !self.stock.covers(&cost) {
                    return false;
                }
                let Some(left) = self.stock.checked_sub(&cost) else {
                    return false;
                };
                self.stock = left;
                self.targeted.insert(coord);
                self.queued_builds_by_kind[ch] = self.queued_builds_by_kind[ch].saturating_add(1);
                self.orders.push(order);
                true
            }
            Order::Demolish { coord } => {
                let Some(hex_idx) = view.index_of(coord) else {
                    return false;
                };
                if !self.own_demolishable[hex_idx] || !self.demolished.insert(coord) {
                    return false;
                }
                self.orders.push(order);
                true
            }
            Order::Launch { kind, to } => {
                if self.launchers_total == 0 || !self.has_factory {
                    return false;
                }
                if kind == SatelliteKind::ShipyardModule && !self.has_shipyard {
                    return false;
                }
                let code = to.code() as usize;
                if self.occupied_slots[code].saturating_add(self.queued_launches[code]) >= to.slots()
                {
                    return false;
                }
                let Some((cost, use_md)) = self.next_launch_cost(view, kind) else {
                    return false;
                };
                // `Stock::checked_sub` only fails on overflow: check affordability like the mask.
                if !self.stock.covers(&cost) {
                    return false;
                }
                let Some(left) = self.stock.checked_sub(&cost) else {
                    return false;
                };
                self.stock = left;
                if use_md {
                    self.mass_driver_left -= 1;
                } else {
                    self.launchpad_left -= 1;
                }
                self.queued_launches[code] = self.queued_launches[code].saturating_add(1);
                if kind == SatelliteKind::ShipyardModule
                    && matches!(to, OrbitalNode::LunarOrbit | OrbitalNode::L2)
                {
                    self.queued_shipyard_modules = self.queued_shipyard_modules.saturating_add(1);
                }
                self.orders.push(order);
                true
            }
            Order::RequestCargo => {
                if self.cargo_pending >= rules::MAX_CARGO_PENDING {
                    return false;
                }
                let cost = rules::CARGO_COST.scaled_permille(sp.cargo_cost_permille());
                // `Stock::checked_sub` only fails on overflow: check affordability like the mask.
                if !self.stock.covers(&cost) {
                    return false;
                }
                let Some(left) = self.stock.checked_sub(&cost) else {
                    return false;
                };
                self.stock = left;
                self.cargo_pending += 1;
                self.orders.push(order);
                true
            }
            _ => false,
        }
    }
}
