//! Local per-turn validation state mirroring `crates/core/src/turn.rs::Running`,
//! built strictly from `PlayerView` (no hidden `GameState`).

use std::collections::{BTreeMap, BTreeSet};

use ad2028_core::data::asi as asi_tables;
use ad2028_core::data::buildings::{self, BUILDABLE};
use ad2028_core::data::orbit::{self, OrbitalNode, SatelliteKind};
use ad2028_core::data::rules;
use ad2028_core::{
    AsiPhase, CommsSource, HexCoord, LayerId, Order, PlayerId, PlayerView, Stock, StructureKind,
};

use crate::actions::{
    action_space_size, end_turn_action, GLOBAL_CUT_COMMS, GLOBAL_INTERCEPT_PROBE,
    GLOBAL_LAUNCH_BASE, GLOBAL_REQUEST_CARGO, GLOBAL_STRIKE_ASI, NUM_BUILD_KINDS,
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
    pub mars_launchers_left: u32,
    pub titan_spaceports_left: u32,
    pub ceres_drydocks_left: u32,
    pub europa_launchpads_left: u32,
    pub charon_launchers_left: u32,
    pub any_launchers_total: u32,
    pub has_factory: bool,
    pub has_shipyard: bool,
    pub asi_enabled: bool,
    pub asi_phase: AsiPhase,
    pub earth_lost: bool,
    pub eliminated: bool,
    pub ship_cost_permille: i64,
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
    /// Compromised comms links already severed this turn.
    pub queued_cut_comms: BTreeSet<(LayerId, CommsSource)>,
    /// Cumulative active interception damage queued this turn per probe id.
    pub queued_probe_intercept: BTreeMap<u32, u16>,
    /// ASI captured bases already targeted by a strike this turn.
    pub queued_strike_targets: BTreeSet<(PlayerId, LayerId)>,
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

        let mars_launchers_left = view.mars.as_ref().map_or(0, |m| {
            m.structures
                .iter()
                .filter(|s| {
                    s.owner == view.viewer
                        && s.kind == StructureKind::MarsLaunchpad
                        && s.operational()
                })
                .count() as u32
        });
        let titan_spaceports_left = view.titan.as_ref().map_or(0, |t| {
            (t.structures
                .iter()
                .filter(|s| {
                    s.owner == view.viewer
                        && s.kind == StructureKind::TitanSpaceport
                        && s.operational()
                })
                .count() as u32)
                .saturating_mul(orbit::TITAN_SPACEPORT_CAPACITY)
        });
        let ceres_drydocks_left = view.outer_surfaces.get(&LayerId::Ceres).map_or(0, |c| {
            (c.structures
                .iter()
                .filter(|s| {
                    s.owner == view.viewer
                        && s.kind == StructureKind::BeltDrydock
                        && s.operational()
                })
                .count() as u32)
                .saturating_mul(orbit::BELT_DRYDOCK_CAPACITY)
        });
        let europa_launchpads_left = view.outer_surfaces.get(&LayerId::Europa).map_or(0, |e| {
            (e.structures
                .iter()
                .filter(|s| {
                    s.owner == view.viewer
                        && s.kind == StructureKind::JovianLaunchpad
                        && s.operational()
                })
                .count() as u32)
                .saturating_mul(orbit::JOVIAN_LAUNCHPAD_CAPACITY)
        });
        let charon_launchers_left = view.outer_surfaces.get(&LayerId::Pluto).map_or(0, |p| {
            p.structures
                .iter()
                .filter(|s| {
                    s.owner == view.viewer
                        && s.kind == StructureKind::KuiperBeacon
                        && s.operational()
                })
                .count() as u32
        });
        let any_launchers_total = launchers_total
            .saturating_add(mars_launchers_left)
            .saturating_add(titan_spaceports_left)
            .saturating_add(ceres_drydocks_left)
            .saturating_add(europa_launchpads_left)
            .saturating_add(charon_launchers_left);

        let mut occupied_slots = [0u32; OrbitalNode::ALL.len()];
        for (_, sat) in &view.satellites {
            let code = sat.node.code() as usize;
            if let Some(slot) = occupied_slots.get_mut(code) {
                *slot = slot.saturating_add(1);
            }
        }

        let ship_cost_permille = if view.asi.enabled
            && view.own.asi.discovered_turn.is_some()
            && !view.own.asi.eliminated
        {
            asi_tables::ASI_SHIP_COST_PERMILLE
        } else {
            1000
        };

        Self {
            stock: view.own.stock,
            targeted: BTreeSet::new(),
            demolished: BTreeSet::new(),
            cargo_pending: view.own.cargo_due.len(),
            mass_driver_left,
            launchpad_left,
            launchers_total,
            mars_launchers_left,
            titan_spaceports_left,
            ceres_drydocks_left,
            europa_launchpads_left,
            charon_launchers_left,
            any_launchers_total,
            has_factory,
            has_shipyard,
            asi_enabled: view.asi.enabled,
            asi_phase: view.asi.phase,
            earth_lost: view.asi.earth_lost,
            eliminated: view.own.asi.eliminated,
            ship_cost_permille,
            in_range,
            occupied,
            own_demolishable,
            occupied_slots,
            queued_launches: [0; OrbitalNode::ALL.len()],
            queued_builds_by_kind: [0; NUM_BUILD_KINDS],
            queued_shipyard_modules: 0,
            queued_cut_comms: BTreeSet::new(),
            queued_probe_intercept: BTreeMap::new(),
            queued_strike_targets: BTreeSet::new(),
            orders: Vec::with_capacity(rules::MAX_ORDERS_PER_TURN),
        }
    }

    fn has_any_launcher_left(&self) -> bool {
        self.mass_driver_left > 0
            || self.launchpad_left > 0
            || self.mars_launchers_left > 0
            || self.titan_spaceports_left > 0
            || self.ceres_drydocks_left > 0
            || self.europa_launchpads_left > 0
            || self.charon_launchers_left > 0
    }

    fn peek_any_launcher(&self, prefer: Option<LayerId>) -> Option<LayerId> {
        if self.any_launchers_total == 0 {
            return None;
        }
        let has_on = |layer: LayerId| -> bool {
            match layer {
                LayerId::Moon => self.mass_driver_left > 0 || self.launchpad_left > 0,
                LayerId::Mars => self.mars_launchers_left > 0,
                LayerId::Titan => self.titan_spaceports_left > 0,
                LayerId::Ceres => self.ceres_drydocks_left > 0,
                LayerId::Europa => self.europa_launchpads_left > 0,
                LayerId::Pluto => self.charon_launchers_left > 0,
                LayerId::Orbit => false,
            }
        };
        if let Some(p) = prefer {
            if has_on(p) {
                return Some(p);
            }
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
        .find(|&l| has_on(l))
    }

    fn consume_any_launcher(&mut self, prefer: Option<LayerId>) -> Option<LayerId> {
        let from = self.peek_any_launcher(prefer)?;
        match from {
            LayerId::Moon => {
                if self.mass_driver_left > 0 {
                    self.mass_driver_left -= 1;
                } else {
                    self.launchpad_left -= 1;
                }
            }
            LayerId::Mars => self.mars_launchers_left -= 1,
            LayerId::Titan => self.titan_spaceports_left -= 1,
            LayerId::Ceres => self.ceres_drydocks_left -= 1,
            LayerId::Europa => self.europa_launchpads_left -= 1,
            LayerId::Pluto => self.charon_launchers_left -= 1,
            LayerId::Orbit => return None,
        }
        Some(from)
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
        let sat_cost = kind.cost().scaled_permille(self.ship_cost_permille);
        let extra = base.scaled_permille(view.own.superpower.launch_cost_permille());
        Some((sat_cost.saturating_add(&extra), use_md))
    }

    /// Next deterministic `CutComms` target (first un-severed compromised link).
    pub fn next_cut_comms_order(&self, view: &PlayerView) -> Option<Order> {
        if !self.asi_enabled || self.asi_phase != AsiPhase::Uprising || self.eliminated {
            return None;
        }
        for (layer, sources) in &view.own.asi.open_compromised {
            for &source in sources {
                if !self.queued_cut_comms.contains(&(*layer, source)) {
                    return Some(Order::CutComms {
                        layer: *layer,
                        source,
                    });
                }
            }
        }
        None
    }

    /// Next deterministic `InterceptProbe` target (earliest / strongest incoming threat).
    pub fn next_intercept_order(&self, view: &PlayerView) -> Option<Order> {
        if !self.asi_enabled
            || self.asi_phase != AsiPhase::Uprising
            || self.eliminated
            || !self.has_any_launcher_left()
            || !self.stock.covers(&asi_tables::INTERCEPT_COST)
        {
            return None;
        }
        let mut threats: Vec<_> = view
            .asi
            .probes
            .iter()
            .filter(|p| {
                let prev = self.queued_probe_intercept.get(&p.id).copied().unwrap_or(0);
                p.strength > prev && view.own.asi.base_integrity.contains_key(&p.target_layer)
            })
            .collect();
        threats.sort_by_key(|p| {
            (
                p.target_player != view.viewer,
                p.arrival_turn,
                std::cmp::Reverse(p.strength),
                p.id,
            )
        });
        threats
            .first()
            .map(|p| Order::InterceptProbe { probe_id: p.id })
    }

    /// Next deterministic `StrikeAsiBase` target and its exact strike cost.
    pub fn next_strike_order(&self, view: &PlayerView) -> Option<(Order, Stock)> {
        if !self.asi_enabled
            || self.asi_phase != AsiPhase::Uprising
            || self.eliminated
            || !self.has_any_launcher_left()
        {
            return None;
        }
        let mut targets: Vec<_> = view
            .asi
            .captured_bases
            .iter()
            .filter(|b| !self.queued_strike_targets.contains(&(b.origin, b.layer)))
            .collect();
        targets.sort_by_key(|b| {
            let no_base_here = !view.own.asi.base_integrity.contains_key(&b.layer);
            let same_layer_launcher = self.peek_any_launcher(Some(b.layer)) == Some(b.layer);
            (
                !no_base_here,
                b.integrity,
                !same_layer_launcher,
                b.layer.code(),
                b.origin,
            )
        });
        for target in targets {
            let Some(from) = self.peek_any_launcher(Some(target.layer)) else {
                break;
            };
            let cost = if from == target.layer {
                asi_tables::ASI_STRIKE_COST
            } else {
                asi_tables::ASI_STRIKE_COST.scaled_permille(asi_tables::ASI_STRIKE_REMOTE_PERMILLE)
            };
            if self.stock.covers(&cost) {
                return Some((
                    Order::StrikeAsiBase {
                        layer: target.layer,
                        origin: target.origin,
                    },
                    cost,
                ));
            }
        }
        None
    }

    /// Fills `mask` (length `action_space_size(view.radius)`) with exact legal-action flags.
    pub fn write_mask(&self, view: &PlayerView, coords: &[HexCoord], mask: &mut [bool]) {
        let h = coords.len();
        debug_assert_eq!(mask.len(), action_space_size(view.radius));
        mask.fill(false);

        let end_idx = end_turn_action(h);
        mask[end_idx] = true;

        if self.eliminated
            || self.asi_phase == AsiPhase::TotalDefeat
            || self.orders.len() >= rules::MAX_ORDERS_PER_TURN
        {
            return;
        }

        let sp = view.own.superpower;

        // 1. Build(kind, hex)
        for (ch, &kind) in BUILDABLE.iter().enumerate() {
            if buildings::is_asi_structure(kind) && !self.asi_enabled {
                continue;
            }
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
                if kind == SatelliteKind::InterceptorSat && !self.asi_enabled {
                    continue;
                }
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
        if !self.earth_lost && self.cargo_pending < rules::MAX_CARGO_PENDING {
            let cost = rules::CARGO_COST.scaled_permille(sp.cargo_cost_permille());
            if self.stock.covers(&cost) {
                mask[spatial_total + GLOBAL_REQUEST_CARGO] = true;
            }
        }

        // 5. Contextual ASI actions
        if self.next_cut_comms_order(view).is_some() {
            mask[spatial_total + GLOBAL_CUT_COMMS] = true;
        }
        if self.next_intercept_order(view).is_some() {
            mask[spatial_total + GLOBAL_INTERCEPT_PROBE] = true;
        }
        if self.next_strike_order(view).is_some() {
            mask[spatial_total + GLOBAL_STRIKE_ASI] = true;
        }
    }

    /// Validates `order` against this turn plan and updates the snapshot if legal.
    pub fn apply_order(&mut self, view: &PlayerView, order: Order) -> bool {
        if self.eliminated
            || self.asi_phase == AsiPhase::TotalDefeat
            || self.orders.len() >= rules::MAX_ORDERS_PER_TURN
        {
            return false;
        }
        let sp = view.own.superpower;
        match order {
            Order::Build { kind, coord } => {
                if buildings::is_asi_structure(kind) && !self.asi_enabled {
                    return false;
                }
                let Some(ch) = BUILDABLE.iter().position(|k| *k == kind) else {
                    return false;
                };
                let Some(idx) = view.index_of(coord) else {
                    return false;
                };
                if !self.in_range[idx] || self.occupied[idx] || self.targeted.contains(&coord) {
                    return false;
                }
                let Some(tile) = view.tiles[idx].as_ref() else {
                    return false;
                };
                if !buildings::allowed_on(kind, tile) {
                    return false;
                }
                let cost = buildings::cost(kind).scaled_permille(sp.build_cost_permille());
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
                let Some(idx) = view.index_of(coord) else {
                    return false;
                };
                if !self.own_demolishable[idx] || !self.demolished.insert(coord) {
                    return false;
                }
                self.orders.push(order);
                true
            }
            Order::Launch { kind, to } => {
                if kind == SatelliteKind::InterceptorSat && !self.asi_enabled {
                    return false;
                }
                if self.launchers_total == 0 || !self.has_factory {
                    return false;
                }
                if kind == SatelliteKind::ShipyardModule && !self.has_shipyard {
                    return false;
                }
                let code = to.code() as usize;
                if self.occupied_slots[code].saturating_add(self.queued_launches[code])
                    >= to.slots()
                {
                    return false;
                }
                let Some((cost, use_md)) = self.next_launch_cost(view, kind) else {
                    return false;
                };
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
                if self.earth_lost || self.cargo_pending >= rules::MAX_CARGO_PENDING {
                    return false;
                }
                let cost = rules::CARGO_COST.scaled_permille(sp.cargo_cost_permille());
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
            Order::CutComms { layer, source } => {
                if !self.asi_enabled || self.asi_phase != AsiPhase::Uprising {
                    return false;
                }
                let valid = view
                    .own
                    .asi
                    .open_compromised
                    .get(&layer)
                    .is_some_and(|list| list.contains(&source));
                if !valid || !self.queued_cut_comms.insert((layer, source)) {
                    return false;
                }
                self.orders.push(order);
                true
            }
            Order::InterceptProbe { probe_id } => {
                if !self.asi_enabled || self.asi_phase != AsiPhase::Uprising {
                    return false;
                }
                let Some(probe) = view.asi.probes.iter().find(|p| p.id == probe_id) else {
                    return false;
                };
                let prev = self
                    .queued_probe_intercept
                    .get(&probe_id)
                    .copied()
                    .unwrap_or(0);
                if probe.strength <= prev {
                    return false;
                }
                if !self.stock.covers(&asi_tables::INTERCEPT_COST) {
                    return false;
                }
                if self
                    .consume_any_launcher(Some(probe.target_layer))
                    .is_none()
                {
                    return false;
                }
                let Some(left) = self.stock.checked_sub(&asi_tables::INTERCEPT_COST) else {
                    return false;
                };
                self.stock = left;
                self.queued_probe_intercept
                    .insert(probe_id, prev.saturating_add(asi_tables::INTERCEPT_DAMAGE));
                self.orders.push(order);
                true
            }
            Order::StrikeAsiBase { layer, origin } => {
                if !self.asi_enabled || self.asi_phase != AsiPhase::Uprising {
                    return false;
                }
                if !view
                    .asi
                    .captured_bases
                    .iter()
                    .any(|b| b.layer == layer && b.origin == origin)
                {
                    return false;
                }
                if self.queued_strike_targets.contains(&(origin, layer)) {
                    return false;
                }
                let Some(from) = self.peek_any_launcher(Some(layer)) else {
                    return false;
                };
                let cost = if from == layer {
                    asi_tables::ASI_STRIKE_COST
                } else {
                    asi_tables::ASI_STRIKE_COST
                        .scaled_permille(asi_tables::ASI_STRIKE_REMOTE_PERMILLE)
                };
                if !self.stock.covers(&cost) {
                    return false;
                }
                let Some(left) = self.stock.checked_sub(&cost) else {
                    return false;
                };
                self.consume_any_launcher(Some(layer));
                self.queued_strike_targets.insert((origin, layer));
                self.stock = left;
                self.orders.push(order);
                true
            }
            _ => false,
        }
    }
}
