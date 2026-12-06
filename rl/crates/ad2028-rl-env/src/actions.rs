//! Discrete action space encoding for Phase 1 + ASI crisis actions.
//!
//! Layout for a lunar disc with `H = 3 * R * (R + 1) + 1` hexes:
//! - `0 .. 14 * H`: `Build { kind: BUILDABLE[ch], coord: coords[hex] }`
//! - `14 * H .. 15 * H`: `Demolish { coord: coords[hex] }`
//! - `15 * H + 0`: `Launch { kind: SolarShade, to: L1 }`
//! - `15 * H + 1`: `Launch { kind: RelayPower, to: L1 }`
//! - `15 * H + 2`: `Launch { kind: ShipyardModule, to: LunarOrbit }`
//! - `15 * H + 3`: `Launch { kind: ShipyardModule, to: L2 }`
//! - `15 * H + 4`: `Launch { kind: InterceptorSat, to: LunarOrbit }`
//! - `15 * H + 5`: `RequestCargo`
//! - `15 * H + 6`: `EndTurn`
//! - `15 * H + 7`: contextual `CutComms` (highest-priority open compromised link)
//! - `15 * H + 8`: contextual `InterceptProbe` (most urgent incoming ASI probe)
//! - `15 * H + 9`: contextual `StrikeAsiBase` (highest-priority captured ASI base)

use ad2028_core::data::buildings::BUILDABLE;
use ad2028_core::data::orbit::{OrbitalNode, SatelliteKind};
use ad2028_core::{HexCoord, Order, PlayerView, StructureKind};

use crate::plan::TurnPlan;

/// Number of lunar buildable structure kinds (`buildings::BUILDABLE.len()`).
pub const NUM_BUILD_KINDS: usize = 14;
/// Spatial action channels per hex: 14 `Build` kinds + 1 `Demolish`.
pub const NUM_SPATIAL_CHANNELS: usize = NUM_BUILD_KINDS + 1;
/// Global (non-hex) actions: 5 launches + `RequestCargo` + `EndTurn` + 3 contextual ASI actions.
pub const NUM_GLOBAL_ACTIONS: usize = 10;

/// Meaningful Phase 1 + ASI `(SatelliteKind, OrbitalNode)` launch pairs.
pub const PHASE1_LAUNCHES: [(SatelliteKind, OrbitalNode); 5] = [
    (SatelliteKind::SolarShade, OrbitalNode::L1),
    (SatelliteKind::RelayPower, OrbitalNode::L1),
    (SatelliteKind::ShipyardModule, OrbitalNode::LunarOrbit),
    (SatelliteKind::ShipyardModule, OrbitalNode::L2),
    (SatelliteKind::InterceptorSat, OrbitalNode::LunarOrbit),
];

/// Global action offsets after `NUM_SPATIAL_CHANNELS * num_hexes`.
pub const GLOBAL_LAUNCH_BASE: usize = 0;
pub const GLOBAL_REQUEST_CARGO: usize = 5;
pub const GLOBAL_END_TURN: usize = 6;
pub const GLOBAL_CUT_COMMS: usize = 7;
pub const GLOBAL_INTERCEPT_PROBE: usize = 8;
pub const GLOBAL_STRIKE_ASI: usize = 9;

/// Number of hexes in a disc of radius `r`.
pub const fn num_hexes(radius: u32) -> usize {
    let r = radius as usize;
    3 * r * (r + 1) + 1
}

/// Grid side length `(2 * radius + 1)` for axial-to-square tensor padding.
pub const fn grid_size(radius: u32) -> usize {
    2 * (radius as usize) + 1
}

/// Total flat discrete action count for a map of `radius`.
pub const fn action_space_size(radius: u32) -> usize {
    NUM_SPATIAL_CHANNELS * num_hexes(radius) + NUM_GLOBAL_ACTIONS
}

/// Decoded agent action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentAction {
    /// Submit a game `Order` into the current turn's batch.
    Order(Order),
    /// Submit the accumulated batch and advance the turn.
    EndTurn,
}

/// Decodes a flat action index into a fixed [`AgentAction`] (non-contextual actions).
pub fn decode_action(action: usize, coords: &[HexCoord]) -> Option<AgentAction> {
    let h = coords.len();
    let spatial_total = NUM_SPATIAL_CHANNELS * h;
    if action < spatial_total {
        let ch = action / h;
        let hex_idx = action % h;
        let coord = *coords.get(hex_idx)?;
        if ch < NUM_BUILD_KINDS {
            let kind = *BUILDABLE.get(ch)?;
            Some(AgentAction::Order(Order::Build { kind, coord }))
        } else {
            Some(AgentAction::Order(Order::Demolish { coord }))
        }
    } else {
        let g = action - spatial_total;
        match g {
            0..=4 => {
                let (kind, to) = PHASE1_LAUNCHES[g];
                Some(AgentAction::Order(Order::Launch { kind, to }))
            }
            GLOBAL_REQUEST_CARGO => Some(AgentAction::Order(Order::RequestCargo)),
            GLOBAL_END_TURN => Some(AgentAction::EndTurn),
            _ => None,
        }
    }
}

/// Decodes any flat action index, resolving contextual ASI actions deterministically from `view`/`plan`.
pub fn decode_action_for_view(
    action: usize,
    view: &PlayerView,
    plan: &TurnPlan,
    coords: &[HexCoord],
) -> Option<AgentAction> {
    if let Some(a) = decode_action(action, coords) {
        return Some(a);
    }
    let spatial_total = NUM_SPATIAL_CHANNELS * coords.len();
    if action < spatial_total {
        return None;
    }
    match action - spatial_total {
        GLOBAL_CUT_COMMS => plan.next_cut_comms_order(view).map(AgentAction::Order),
        GLOBAL_INTERCEPT_PROBE => plan.next_intercept_order(view).map(AgentAction::Order),
        GLOBAL_STRIKE_ASI => plan
            .next_strike_order(view)
            .map(|(o, _)| AgentAction::Order(o)),
        _ => None,
    }
}

/// Encodes an [`Order`] into a flat action index, if representable in the action space.
pub fn encode_order(
    order: &Order,
    num_hexes: usize,
    index_of: impl Fn(HexCoord) -> Option<usize>,
) -> Option<usize> {
    let spatial_total = NUM_SPATIAL_CHANNELS * num_hexes;
    match *order {
        Order::Build { kind, coord } => {
            let ch = BUILDABLE.iter().position(|k| *k == kind)?;
            let hex_idx = index_of(coord)?;
            Some(ch * num_hexes + hex_idx)
        }
        Order::Demolish { coord } => {
            let hex_idx = index_of(coord)?;
            Some(NUM_BUILD_KINDS * num_hexes + hex_idx)
        }
        Order::Launch { kind, to } => {
            let g = PHASE1_LAUNCHES
                .iter()
                .position(|&(k, n)| k == kind && n == to)?;
            Some(spatial_total + GLOBAL_LAUNCH_BASE + g)
        }
        Order::RequestCargo => Some(spatial_total + GLOBAL_REQUEST_CARGO),
        Order::CutComms { .. } => Some(spatial_total + GLOBAL_CUT_COMMS),
        Order::InterceptProbe { .. } => Some(spatial_total + GLOBAL_INTERCEPT_PROBE),
        Order::StrikeAsiBase { .. } => Some(spatial_total + GLOBAL_STRIKE_ASI),
        _ => None,
    }
}

/// Flat index of `EndTurn`.
pub const fn end_turn_action(num_hexes: usize) -> usize {
    NUM_SPATIAL_CHANNELS * num_hexes + GLOBAL_END_TURN
}

/// Maps a `StructureKind` (Base + 14 lunar buildables) to `0..15`.
pub fn lunar_kind_index(kind: StructureKind) -> Option<usize> {
    if kind == StructureKind::Base {
        return Some(0);
    }
    BUILDABLE.iter().position(|k| *k == kind).map(|i| i + 1)
}
