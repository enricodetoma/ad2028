//! Observation encoding built strictly from `PlayerView` and the agent's local `TurnPlan`.

use ad2028_core::data::asi as asi_tables;
use ad2028_core::data::climate as climate_tables;
use ad2028_core::data::orbit::{self, OrbitalNode, SatelliteKind};
use ad2028_core::data::rules;
use ad2028_core::{
    AsiPhase, DepositKind, HexCoord, LayerId, Light, PlayerView, ResourceKind, Terrain, VictoryMode,
};

use crate::actions::{grid_size, lunar_kind_index, NUM_BUILD_KINDS};
use crate::plan::TurnPlan;

/// Number of channels in the `(MAP_CHANNELS, G, G)` spatial map tensor.
pub const MAP_CHANNELS: usize = 35;
/// Number of scalar features in the flat observation vector.
pub const SCALAR_DIM: usize = 116;

/// Phase 1 resources occupy fixed slots `11..19` and `19..27` even after `Hydrocarbons` and `BioData` (`COUNT = 10`).
const PHASE1_RESOURCES: [ResourceKind; 8] = [
    ResourceKind::Oxygen,
    ResourceKind::Water,
    ResourceKind::Food,
    ResourceKind::Energy,
    ResourceKind::Credits,
    ResourceKind::Minerals,
    ResourceKind::Propellant,
    ResourceKind::Helium3,
];

#[inline]
fn log_pos(v: i64, scale: f32) -> f32 {
    if v <= 0 {
        0.0
    } else {
        ((v as f32) + 1.0).ln() / scale
    }
}

#[inline]
fn log_signed(v: i64, scale: f32) -> f32 {
    if v == 0 {
        0.0
    } else {
        let s = if v > 0 { 1.0 } else { -1.0 };
        s * ((v.unsigned_abs() as f32) + 1.0).ln() / scale
    }
}

/// Writes the `(MAP_CHANNELS, G, G)` map tensor into `out` (row-major C order).
pub fn write_map_obs(view: &PlayerView, plan: &TurnPlan, coords: &[HexCoord], out: &mut [f32]) {
    let r = view.radius as i32;
    let g = grid_size(view.radius);
    let plane = g * g;
    debug_assert_eq!(out.len(), MAP_CHANNELS * plane);
    out.fill(0.0);

    for (hex_idx, &coord) in coords.iter().enumerate() {
        let row = (coord.r + r) as usize;
        let col = (coord.q + r) as usize;
        let cell = row * g + col;

        // 0: in_disc
        out[cell] = 1.0;
        // 2: visible
        if view.visible[hex_idx] {
            out[2 * plane + cell] = 1.0;
        }
        // 3: in_build_range
        if plan.in_range[hex_idx] {
            out[3 * plane + cell] = 1.0;
        }
        // 31: queued build
        if plan.targeted.contains(&coord) {
            out[31 * plane + cell] = 1.0;
        }
        // 32: queued demolish
        if plan.demolished.contains(&coord) {
            out[32 * plane + cell] = 1.0;
        }

        if let Some(tile) = view.tiles[hex_idx].as_ref() {
            // 1: explored
            out[plane + cell] = 1.0;
            // 4..9: terrain one-hot
            let t_ch = match tile.terrain {
                Terrain::Plain => 4,
                Terrain::Highland => 5,
                Terrain::CraterFloor => 6,
                Terrain::CraterRim => 7,
                Terrain::Peak => 8,
                Terrain::HydrocarbonSea | Terrain::ChaosIce | Terrain::NitrogenGlacier => 6,
            };
            out[t_ch * plane + cell] = 1.0;
            // 9..12: light one-hot
            let l_ch = match tile.light {
                Light::Variable | Light::DimSolar => 9,
                Light::EternalLight => 10,
                Light::PermanentShadow
                | Light::DenseHaze
                | Light::JovianDim
                | Light::DeepFreeze => 11,
            };
            out[l_ch * plane + cell] = 1.0;
            // 12..15: lunar deposit one-hot
            if let Some(dep) = tile.deposit {
                let d_ch = match dep.kind {
                    DepositKind::WaterIce => Some(12),
                    DepositKind::Helium3 => Some(13),
                    DepositKind::Minerals => Some(14),
                    DepositKind::Geothermal
                    | DepositKind::HydrocarbonLake
                    | DepositKind::TholinDunes
                    | DepositKind::CryoVent
                    | DepositKind::BrineFacula
                    | DepositKind::OrganicClay
                    | DepositKind::LineaeCrack
                    | DepositKind::PlumeVent
                    | DepositKind::NitrogenIce
                    | DepositKind::DeepTholin
                    | DepositKind::CryoCaldera => None,
                };
                if let Some(ch) = d_ch {
                    out[ch * plane + cell] = 1.0;
                }
            }
        }
    }

    // Structures: 15..30 own kind (15), 30 own build_left, 33 rival structure present, 34 ASI structure present.
    for s in &view.structures {
        let row = (s.coord.r + r) as usize;
        let col = (s.coord.q + r) as usize;
        let cell = row * g + col;
        if s.owner == view.viewer {
            if let Some(ki) = lunar_kind_index(s.kind) {
                out[(15 + ki) * plane + cell] = 1.0;
            }
            if s.build_left > 0 {
                out[30 * plane + cell] = (s.build_left as f32) / 6.0;
            }
        } else if s.owner == rules::ASI_PLAYER_ID {
            out[34 * plane + cell] = 1.0;
        } else {
            out[33 * plane + cell] = 1.0;
        }
    }
}

/// Writes the `SCALAR_DIM` scalar observation vector into `out`.
pub fn write_scalar_obs(view: &PlayerView, plan: &TurnPlan, max_turns: u32, out: &mut [f32]) {
    debug_assert_eq!(out.len(), SCALAR_DIM);
    out.fill(0.0);

    // 0: turn progress
    out[0] = (view.turn as f32) / (max_turns.max(1) as f32);

    // 1..6: own superpower one-hot
    let own_sp = view.own.superpower.code() as usize;
    if own_sp < 5 {
        out[1 + own_sp] = 1.0;
    }

    // 6..11: first rival superpower one-hot
    if let Some(rival) = view.rivals.first() {
        let r_sp = rival.superpower.code() as usize;
        if r_sp < 5 {
            out[6 + r_sp] = 1.0;
        }
    }

    // 11..19: planned stock (the 8 Phase 1 resources)
    // 19..27: last_net (the 8 Phase 1 resources)
    for (i, &res) in PHASE1_RESOURCES.iter().enumerate() {
        out[11 + i] = log_pos(plan.stock.get(res), 10.0);
        out[19 + i] = log_signed(view.own.last_net.get(res), 5.0);
    }

    // 27..36: shortage, climate, streaks
    out[27] = if view.own.in_shortage { 1.0 } else { 0.0 };
    out[28] = (view.anomaly as f32) / (climate_tables::ANOMALY_MAX as f32);
    out[29] = (view.climate_level as f32) / 3.0;
    out[30] = (view.climate_penalty as f32) / 1000.0;
    out[31] = (view.own.shade as f32) / 60.0;
    out[32] = (view.own.quota as f32) / 60.0;
    out[33] = ((view.own.share_permille as f32) / 1000.0).min(2.0);
    out[34] =
        (view.own.goals.closed_loop_streak as f32) / (climate_tables::CLOSED_LOOP_TURNS as f32);
    out[35] = (view.own.goals.shield_streak as f32) / (climate_tables::SHIELD_HOLD_TURNS as f32);

    // 36..40: own 4 Phase 1 goals done
    for (i, done) in view.own.goals.done.iter().enumerate() {
        out[36 + i] = if done.is_some() { 1.0 } else { 0.0 };
    }

    // 40..44: turn logistics
    out[40] = (plan.cargo_pending as f32) / (rules::MAX_CARGO_PENDING as f32);
    out[41] = ((rules::MAX_ORDERS_PER_TURN - plan.orders.len()) as f32)
        / (rules::MAX_ORDERS_PER_TURN as f32);
    out[42] = (plan.mass_driver_left as f32) / 6.0;
    out[43] = (plan.launchpad_left as f32) / 6.0;

    // 44..59: operational counts (15), 59..74: constructing + queued counts (15)
    for s in &view.structures {
        if s.owner == view.viewer {
            if let Some(ki) = lunar_kind_index(s.kind) {
                if s.operational() {
                    out[44 + ki] += 0.1;
                } else {
                    out[59 + ki] += 0.1;
                }
            }
        }
    }
    for ch in 0..NUM_BUILD_KINDS {
        out[59 + 1 + ch] += (plan.queued_builds_by_kind[ch] as f32) * 0.1;
    }

    // 74..77: own active sats at L1, LunarOrbit, L2
    // 77..80: own in-flight + queued sats at L1, LunarOrbit, L2
    // 80: own ShipyardModule count at LunarOrbit/L2
    // 81..84: free orbital slots at L1, LunarOrbit, L2
    // 84..88: opponent 4 Phase 1 goals done
    // 88..91: opponent sats at L1, LunarOrbit, L2
    let nodes = [OrbitalNode::L1, OrbitalNode::LunarOrbit, OrbitalNode::L2];
    let mut own_modules: u32 = plan.queued_shipyard_modules;
    for (_, sat) in &view.satellites {
        let node_pos = nodes.iter().position(|n| *n == sat.node);
        if sat.owner == view.viewer {
            if let Some(np) = node_pos {
                if sat.arrival_turn <= view.turn {
                    out[74 + np] += 1.0 / 20.0;
                } else {
                    out[77 + np] += 1.0 / 10.0;
                }
            }
            if sat.kind == SatelliteKind::ShipyardModule
                && matches!(sat.node, OrbitalNode::LunarOrbit | OrbitalNode::L2)
            {
                own_modules = own_modules.saturating_add(1);
            }
        } else if let Some(np) = node_pos {
            out[88 + np] += 1.0 / 20.0;
        }
    }
    for (np, &node) in nodes.iter().enumerate() {
        let code = node.code() as usize;
        out[77 + np] += (plan.queued_launches[code] as f32) / 10.0;
        let used = plan.occupied_slots[code].saturating_add(plan.queued_launches[code]);
        let free = node.slots().saturating_sub(used);
        out[81 + np] = (free as f32) / (node.slots() as f32);
    }
    out[80] = (own_modules as f32) / (orbit::SHIPYARD_MODULES_REQUIRED as f32);

    // 84..88: opponent 4 Phase 1 goals done
    if let Some(rival) = view.rivals.first() {
        for (i, done) in rival.goals_done.iter().enumerate() {
            out[84 + i] = if done.is_some() { 1.0 } else { 0.0 };
        }
    }

    // 91..116: 25 ASI crisis scalars
    out[91] = if view.asi.enabled { 1.0 } else { 0.0 };
    out[92] = if view.asi.phase == AsiPhase::Discovered {
        1.0
    } else {
        0.0
    };
    out[93] = if view.asi.phase == AsiPhase::Uprising {
        1.0
    } else {
        0.0
    };
    out[94] = if view.asi.phase == AsiPhase::TotalDefeat {
        1.0
    } else {
        0.0
    };
    out[95] = if view.asi.earth_lost { 1.0 } else { 0.0 };
    out[96] = if view.own.asi.eliminated { 1.0 } else { 0.0 };
    out[97] = if view.own.asi.discovered_turn.is_some() {
        1.0
    } else {
        0.0
    };
    out[98] = if view.own.asi.spillover_imminent {
        1.0
    } else {
        0.0
    };
    out[99] = ((view.own.asi.research as f32) / (asi_tables::ASI_DISCOVERY_THRESHOLD as f32))
        .clamp(0.0, 1.0);
    out[100] = (view.asi.rebellion_chance_permille as f32) / 1000.0;
    out[101] = view
        .own
        .asi
        .base_integrity
        .get(&LayerId::Moon)
        .copied()
        .unwrap_or(0) as f32
        / (asi_tables::BASE_MAX_INTEGRITY as f32);
    out[102] = view
        .own
        .asi
        .intrusion
        .get(&LayerId::Moon)
        .copied()
        .unwrap_or(0) as f32
        / (asi_tables::ASI_INTRUSION_THRESHOLD as f32);
    out[103] = if view.own.asi.airgapped_layers.contains(&LayerId::Moon) {
        1.0
    } else {
        0.0
    };
    out[104] = if view.own.asi.base_integrity.contains_key(&LayerId::Mars) {
        1.0
    } else {
        0.0
    };
    out[105] = view
        .own
        .asi
        .base_integrity
        .get(&LayerId::Mars)
        .copied()
        .unwrap_or(0) as f32
        / (asi_tables::BASE_MAX_INTEGRITY as f32);
    out[106] = view
        .own
        .asi
        .intrusion
        .get(&LayerId::Mars)
        .copied()
        .unwrap_or(0) as f32
        / (asi_tables::ASI_INTRUSION_THRESHOLD as f32);

    let open_links: usize = view.own.asi.open_compromised.values().map(Vec::len).sum();
    let open_after_queue = open_links.saturating_sub(plan.queued_cut_comms.len());
    out[107] = (open_after_queue as f32) / 5.0;
    out[108] = (view.asi.captured_bases.len() as f32) / 6.0;
    let own_captured = view
        .asi
        .captured_bases
        .iter()
        .filter(|b| b.origin == view.viewer)
        .count();
    out[109] = (own_captured as f32) / 3.0;

    let incoming: Vec<_> = view
        .asi
        .probes
        .iter()
        .filter(|p| p.target_player == view.viewer)
        .collect();
    out[110] = (incoming.len() as f32) / 4.0;
    if let Some(min_arr) = incoming.iter().map(|p| p.arrival_turn).min() {
        let dt = min_arr.saturating_sub(view.turn);
        out[111] = 1.0 / ((dt as f32) + 1.0);
    }
    let max_str = incoming.iter().map(|p| p.strength).max().unwrap_or(0);
    out[112] = (max_str as f32) / (asi_tables::ASI_PROBE_MAX_STRENGTH as f32);

    let own_interceptors = view
        .satellites
        .iter()
        .filter(|(_, s)| {
            s.owner == view.viewer
                && s.kind == SatelliteKind::InterceptorSat
                && s.arrival_turn <= view.turn
        })
        .count();
    out[113] = (own_interceptors as f32) / 4.0;
    let own_strikes = view
        .asi
        .strikes
        .iter()
        .filter(|s| s.by == view.viewer)
        .count()
        + plan.queued_strike_targets.len();
    out[114] = (own_strikes as f32) / 4.0;
    out[115] = if view.victory_mode == VictoryMode::AsiCrisis
        && view.asi.phase == AsiPhase::Uprising
        && view.asi.captured_bases.is_empty()
    {
        if let Some(ut) = view.asi.uprising_turn {
            let elapsed = view.turn.saturating_sub(ut);
            ((elapsed as f32) / (asi_tables::ASI_CRISIS_SURVIVE_TURNS as f32)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    } else {
        0.0
    };
}
