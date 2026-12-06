//! The whole single-player/host game loop behind one handle: JSON messages tagged by `type`
//! (snake_case, `AGENTS.md` §4.3). No rules live here; this is conversion only.
//!
//! * `view(player)` is the **only** way the client sees the game (a filtered `PlayerView`);
//! * AI seats are filled by `ad2028-ai` from their own `PlayerView` when `resolve()` runs;
//! * errors are stable code strings (`game.*`, `save.*`), never text.

use std::collections::BTreeMap;

use ad2028_ai::{decide, AiParams};
use ad2028_core::data::asi as asi_tables;
use ad2028_core::data::buildings;
use ad2028_core::data::ceres_climate;
use ad2028_core::data::climate as climate_tables;
use ad2028_core::data::europa_climate;
use ad2028_core::data::mars_climate;
use ad2028_core::data::orbit;
use ad2028_core::data::rules;
use ad2028_core::data::titan_climate;
use ad2028_core::{
    visible_events, AstrobiologyPillar, AstrobiologyProgress, CeresGoalId, CeresHazard,
    CommsSource, EuropaCycle, EuropaGoalId, Event, Game, GameSetup, GoalId, HexCoord,
    InterstellarTech, LayerId, MarsGoalId, OrbitalNode, Order, PlayerId, PlayerOuterView,
    PlayerView, ResourceKind, SatelliteKind, ScenarioKit, Stock, Submission, Superpower,
    TitanGoalId, TreatyKind, VictoryMode,
};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// Wire protocol version carried by every message; peers must match.
pub const PROTOCOL_VERSION: u32 = 6;

/// Who controls a seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seat {
    Human,
    Ai(Level),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Easy,
    Normal,
    Hard,
}

impl Level {
    fn key(self) -> &'static str {
        match self {
            Level::Easy => "easy",
            Level::Normal => "normal",
            Level::Hard => "hard",
        }
    }

    fn params(self, seed: u64) -> AiParams {
        match self {
            Level::Easy => AiParams::easy(seed),
            Level::Normal => AiParams::normal(seed),
            Level::Hard => AiParams::hard(seed),
        }
    }
}

/// A stable error code (`game.*`, `save.*`, `map_gen.*`, `protocol.*`).
type Code = &'static str;

fn js(code: Code) -> JsValue {
    JsValue::from_str(code)
}

fn stock_json(s: &Stock) -> Value {
    let mut m = serde_json::Map::new();
    for (k, v) in s.iter() {
        m.insert(k.key().to_string(), json!(v));
    }
    Value::Object(m)
}

fn find_key<T: Copy>(all: &[T], key: &str, f: impl Fn(T) -> &'static str) -> Option<T> {
    all.iter().copied().find(|x| f(*x) == key)
}

fn hex_of(v: &Value) -> Option<HexCoord> {
    let q = i32::try_from(v.get("q")?.as_i64()?).ok()?;
    let r = i32::try_from(v.get("r")?.as_i64()?).ok()?;
    Some(HexCoord::new(q, r))
}

fn player_of(v: &Value, key: &str) -> Option<PlayerId> {
    Some(PlayerId(u8::try_from(v.get(key)?.as_u64()?).ok()?))
}

fn comms_source_from_json(v: &Value) -> Option<CommsSource> {
    match v.get("kind")?.as_str()? {
        "earth" => Some(CommsSource::Earth),
        "captured_base" => Some(CommsSource::CapturedBase {
            origin: player_of(v, "origin")?,
            layer: find_key(&LayerId::ALL, v.get("layer")?.as_str()?, |l| l.key())?,
        }),
        _ => None,
    }
}

fn comms_source_to_json(src: &CommsSource) -> Value {
    match src {
        CommsSource::Earth => json!({"kind": "earth"}),
        CommsSource::CapturedBase { origin, layer } => {
            json!({"kind": "captured_base", "origin": origin.0, "layer": layer.key()})
        }
    }
}

/// Parses one order object; `None` for anything malformed.
fn order_from_json(v: &Value) -> Option<Order> {
    match v.get("type")?.as_str()? {
        "build" => Some(Order::Build {
            kind: find_key(&buildings::ALL, v.get("kind")?.as_str()?, |k| k.key())?,
            coord: hex_of(v)?,
        }),
        "demolish" => Some(Order::Demolish { coord: hex_of(v)? }),
        "demolish_mars" => Some(Order::DemolishMars { coord: hex_of(v)? }),
        "demolish_titan" => Some(Order::DemolishTitan { coord: hex_of(v)? }),
        "request_cargo" => Some(Order::RequestCargo),
        "send_mars_supply" => Some(Order::SendMarsSupply),
        "send_titan_supply" => Some(Order::SendTitanSupply),
        "launch_colony_ship" => Some(Order::LaunchColonyShip),
        "launch_titan_expedition" => Some(Order::LaunchTitanExpedition),
        "build_mars" => Some(Order::BuildMars {
            kind: find_key(&buildings::ALL, v.get("kind")?.as_str()?, |k| k.key())?,
            coord: hex_of(v)?,
        }),
        "build_titan" => Some(Order::BuildTitan {
            kind: find_key(&buildings::ALL, v.get("kind")?.as_str()?, |k| k.key())?,
            coord: hex_of(v)?,
        }),
        "build_surface" => Some(Order::BuildSurface {
            layer: find_key(&LayerId::ALL, v.get("layer")?.as_str()?, |l| l.key())?,
            kind: find_key(&buildings::ALL, v.get("kind")?.as_str()?, |k| k.key())?,
            coord: hex_of(v)?,
        }),
        "demolish_surface" => Some(Order::DemolishSurface {
            layer: find_key(&LayerId::ALL, v.get("layer")?.as_str()?, |l| l.key())?,
            coord: hex_of(v)?,
        }),
        "launch_expedition" => Some(Order::LaunchExpedition {
            target: find_key(&LayerId::ALL, v.get("target")?.as_str()?, |l| l.key())?,
        }),
        "send_supply" => Some(Order::SendSupply {
            target: find_key(&LayerId::ALL, v.get("target")?.as_str()?, |l| l.key())?,
        }),
        "launch_interstellar_expedition" => Some(Order::LaunchInterstellarExpedition),
        "propose_treaty" => Some(Order::ProposeTreaty {
            to: player_of(v, "to")?,
            kind: match v.get("kind")?.as_str()? {
                "peace" => TreatyKind::Peace,
                "alliance" => TreatyKind::Alliance,
                _ => return None,
            },
        }),
        "accept_treaty" => Some(Order::AcceptTreaty {
            from: player_of(v, "from")?,
        }),
        "declare_war" => Some(Order::DeclareWar {
            on: player_of(v, "on")?,
        }),
        "sabotage" => Some(Order::Sabotage {
            satellite: u32::try_from(v.get("satellite")?.as_u64()?).ok()?,
        }),
        "gift_credits" => Some(Order::GiftCredits {
            to: player_of(v, "to")?,
            amount: v.get("amount")?.as_i64()?,
        }),
        "launch" => Some(Order::Launch {
            kind: find_key(&SatelliteKind::ALL, v.get("kind")?.as_str()?, |k| k.key())?,
            to: find_key(&OrbitalNode::ALL, v.get("to")?.as_str()?, |k| k.key())?,
        }),
        "cut_comms" => Some(Order::CutComms {
            layer: find_key(&LayerId::ALL, v.get("layer")?.as_str()?, |l| l.key())?,
            source: comms_source_from_json(v.get("source")?)?,
        }),
        "intercept_probe" => Some(Order::InterceptProbe {
            probe_id: u32::try_from(v.get("probe_id")?.as_u64()?).ok()?,
        }),
        "strike_asi_base" => Some(Order::StrikeAsiBase {
            layer: find_key(&LayerId::ALL, v.get("layer")?.as_str()?, |l| l.key())?,
            origin: player_of(v, "origin")?,
        }),
        _ => None,
    }
}

fn orders_from_json(text: &str) -> Option<Vec<Order>> {
    let v: Value = serde_json::from_str(text).ok()?;
    v.as_array()?.iter().map(order_from_json).collect()
}

#[cfg(test)]
fn order_to_json(o: &Order) -> Value {
    match o {
        Order::Build { kind, coord } => {
            json!({"type":"build","kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Order::Demolish { coord } => json!({"type":"demolish","q":coord.q,"r":coord.r}),
        Order::DemolishMars { coord } => json!({"type":"demolish_mars","q":coord.q,"r":coord.r}),
        Order::DemolishTitan { coord } => json!({"type":"demolish_titan","q":coord.q,"r":coord.r}),
        Order::RequestCargo => json!({"type":"request_cargo"}),
        Order::SendMarsSupply => json!({"type":"send_mars_supply"}),
        Order::SendTitanSupply => json!({"type":"send_titan_supply"}),
        Order::LaunchColonyShip => json!({"type":"launch_colony_ship"}),
        Order::LaunchTitanExpedition => json!({"type":"launch_titan_expedition"}),
        Order::BuildMars { kind, coord } => {
            json!({"type":"build_mars","kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Order::BuildTitan { kind, coord } => {
            json!({"type":"build_titan","kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Order::BuildSurface { layer, kind, coord } => {
            json!({"type":"build_surface","layer":layer.key(),"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Order::DemolishSurface { layer, coord } => {
            json!({"type":"demolish_surface","layer":layer.key(),"q":coord.q,"r":coord.r})
        }
        Order::LaunchExpedition { target } => {
            json!({"type":"launch_expedition","target":target.key()})
        }
        Order::SendSupply { target } => {
            json!({"type":"send_supply","target":target.key()})
        }
        Order::LaunchInterstellarExpedition => {
            json!({"type":"launch_interstellar_expedition"})
        }
        Order::Launch { kind, to } => json!({"type":"launch","kind":kind.key(),"to":to.key()}),
        Order::ProposeTreaty { to, kind } => {
            json!({"type":"propose_treaty","to":to.0,"kind":kind.key()})
        }
        Order::AcceptTreaty { from } => json!({"type":"accept_treaty","from":from.0}),
        Order::DeclareWar { on } => json!({"type":"declare_war","on":on.0}),
        Order::Sabotage { satellite } => json!({"type":"sabotage","satellite":satellite}),
        Order::GiftCredits { to, amount } => {
            json!({"type":"gift_credits","to":to.0,"amount":amount})
        }
        Order::CutComms { layer, source } => {
            json!({"type":"cut_comms","layer":layer.key(),"source":comms_source_to_json(source)})
        }
        Order::InterceptProbe { probe_id } => {
            json!({"type":"intercept_probe","probe_id":probe_id})
        }
        Order::StrikeAsiBase { layer, origin } => {
            json!({"type":"strike_asi_base","layer":layer.key(),"origin":origin.0})
        }
    }
}

fn event_to_json(e: &Event) -> Value {
    match e {
        Event::OrderRejected {
            player,
            index,
            reason,
        } => json!({"type":"order_rejected","player":player.0,"index":index,"reason":reason.key()}),
        Event::HexContested { coord, contenders } => json!({
            "type":"hex_contested","q":coord.q,"r":coord.r,
            "contenders":contenders.iter().map(|p| p.0).collect::<Vec<_>>()}),
        Event::MarsHexContested { coord, contenders } => json!({
            "type":"mars_hex_contested","q":coord.q,"r":coord.r,
            "contenders":contenders.iter().map(|p| p.0).collect::<Vec<_>>()}),
        Event::SlotContested { node, contenders } => json!({
            "type":"slot_contested","node":node.key(),
            "contenders":contenders.iter().map(|p| p.0).collect::<Vec<_>>()}),
        Event::ConstructionStarted {
            player,
            kind,
            coord,
        } => {
            json!({"type":"construction_started","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::ConstructionCompleted {
            player,
            kind,
            coord,
        } => {
            json!({"type":"construction_completed","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::StructureDemolished {
            player,
            kind,
            coord,
        } => {
            json!({"type":"structure_demolished","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::CargoRequested { player, due } => {
            json!({"type":"cargo_requested","player":player.0,"due":due})
        }
        Event::CargoDelivered { player, permille } => {
            json!({"type":"cargo_delivered","player":player.0,"permille":permille})
        }
        Event::SatelliteLaunched {
            player,
            id,
            kind,
            node,
            arrival,
        } => {
            json!({"type":"satellite_launched","player":player.0,"id":id,"kind":kind.key(),"node":node.key(),"arrival":arrival})
        }
        Event::SatelliteArrived {
            player,
            id,
            kind,
            node,
        } => {
            json!({"type":"satellite_arrived","player":player.0,"id":id,"kind":kind.key(),"node":node.key()})
        }
        Event::LifeSupportShortage { player, resource } => {
            json!({"type":"life_support_shortage","player":player.0,"resource":resource.key()})
        }
        Event::MarsLifeSupportShortage { player, resource } => {
            json!({"type":"mars_life_support_shortage","player":player.0,"resource":resource.key()})
        }
        Event::ClimateThreshold { level, severity } => {
            json!({"type":"climate_threshold","level":level,"severity":severity})
        }
        Event::ClimateEased { level } => json!({"type":"climate_eased","level":level}),
        Event::GoalCompleted { player, goal } => {
            json!({"type":"goal_completed","player":player.0,"goal":goal.key()})
        }
        Event::Phase1Completed { player } => json!({"type":"phase1_completed","player":player.0}),
        Event::MartianPioneer { player } => json!({"type":"martian_pioneer","player":player.0}),
        Event::TreatyProposed { from, to, kind } => {
            json!({"type":"treaty_proposed","from":from.0,"to":to.0,"kind":kind.key()})
        }
        Event::TreatyConcluded { a, b, kind } => {
            json!({"type":"treaty_concluded","a":a.0,"b":b.0,"kind":kind.key()})
        }
        Event::WarDeclared { by, on } => json!({"type":"war_declared","by":by.0,"on":on.0}),
        Event::SatelliteDestroyed {
            by,
            owner,
            id,
            node,
        } => {
            json!({"type":"satellite_destroyed","by":by.0,"owner":owner.0,"id":id,"node":node.key()})
        }
        Event::GiftSent { from, to, amount } => {
            json!({"type":"gift_sent","from":from.0,"to":to.0,"amount":amount})
        }
        Event::MarsTransitStarted { player, arrival } => {
            json!({"type":"mars_transit_started","player":player.0,"arrival":arrival})
        }
        Event::MarsArrived { player } => json!({"type":"mars_arrived","player":player.0}),
        Event::MarsConstructionStarted {
            player,
            kind,
            coord,
        } => {
            json!({"type":"mars_construction_started","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::MarsConstructionCompleted {
            player,
            kind,
            coord,
        } => {
            json!({"type":"mars_construction_completed","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::MarsStructureDemolished {
            player,
            kind,
            coord,
        } => {
            json!({"type":"mars_structure_demolished","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::MarsSupplyRequested { player, due } => {
            json!({"type":"mars_supply_requested","player":player.0,"due":due})
        }
        Event::MarsSupplyDelivered { player } => {
            json!({"type":"mars_supply_delivered","player":player.0})
        }
        Event::MarsDustStormStarted { level, duration } => {
            json!({"type":"mars_dust_storm_started","level":level.key(),"duration":duration})
        }
        Event::MarsDustStormEnded => json!({"type":"mars_dust_storm_ended"}),
        Event::MarsAtmosphereMilestone { level } => {
            json!({"type":"mars_atmosphere_milestone","level":level})
        }
        Event::MarsGoalCompleted { player, goal } => {
            json!({"type":"mars_goal_completed","player":player.0,"goal":goal.key()})
        }
        Event::MarsFootholdEstablished { player } => {
            json!({"type":"mars_foothold_established","player":player.0})
        }
        Event::Phase2Completed { player } => {
            json!({"type":"phase2_completed","player":player.0})
        }
        Event::MarsCampaignWon { player } => {
            json!({"type":"mars_campaign_won","player":player.0})
        }
        Event::TitanHexContested { coord, contenders } => json!({
            "type":"titan_hex_contested","q":coord.q,"r":coord.r,
            "contenders":contenders.iter().map(|p| p.0).collect::<Vec<_>>()}),
        Event::TitanLifeSupportShortage { player, resource } => {
            json!({"type":"titan_life_support_shortage","player":player.0,"resource":resource.key()})
        }
        Event::TitanConstructionStarted {
            player,
            kind,
            coord,
        } => {
            json!({"type":"titan_construction_started","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::TitanConstructionCompleted {
            player,
            kind,
            coord,
        } => {
            json!({"type":"titan_construction_completed","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::TitanStructureDemolished {
            player,
            kind,
            coord,
        } => {
            json!({"type":"titan_structure_demolished","player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::TitanSupplyRequested { player, due } => {
            json!({"type":"titan_supply_requested","player":player.0,"due":due})
        }
        Event::TitanSupplyDelivered { player } => {
            json!({"type":"titan_supply_delivered","player":player.0})
        }
        Event::TitanWeatherChanged { weather, duration } => {
            json!({"type":"titan_weather_changed","weather":weather.key(),"duration":duration})
        }
        Event::TitanOceanMilestone { level } => {
            json!({"type":"titan_ocean_milestone","level":level})
        }
        Event::TitanGoalCompleted { player, goal } => {
            json!({"type":"titan_goal_completed","player":player.0,"goal":goal.key()})
        }
        Event::TitanFootholdEstablished { player } => {
            json!({"type":"titan_foothold_established","player":player.0})
        }
        Event::Phase3Completed { player } => {
            json!({"type":"phase3_completed","player":player.0})
        }
        Event::SaturnianPioneer { player } => {
            json!({"type":"saturnian_pioneer","player":player.0})
        }
        Event::TitanCampaignWon { player } => {
            json!({"type":"titan_campaign_won","player":player.0})
        }
        Event::TitanTransitStarted { player, arrival } => {
            json!({"type":"titan_transit_started","player":player.0,"arrival":arrival})
        }
        Event::TitanArrived { player } => json!({"type":"titan_arrived","player":player.0}),
        Event::ReactorHe3Starved { player, layer } => {
            json!({"type":"reactor_he3_starved","player":player.0,"layer":layer.key()})
        }
        Event::AstrobiologyDiscovery {
            player,
            pillar,
            tech,
        } => {
            json!({"type":"astrobiology_discovery","player":player.0,"pillar":pillar.key(),"tech":tech.key()})
        }
        Event::SurfaceConstructionStarted {
            layer,
            player,
            kind,
            coord,
        } => {
            json!({"type":"surface_construction_started","layer":layer.key(),"player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::SurfaceConstructionCompleted {
            layer,
            player,
            kind,
            coord,
        } => {
            json!({"type":"surface_construction_completed","layer":layer.key(),"player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::SurfaceStructureDemolished {
            layer,
            player,
            kind,
            coord,
        } => {
            json!({"type":"surface_structure_demolished","layer":layer.key(),"player":player.0,"kind":kind.key(),"q":coord.q,"r":coord.r})
        }
        Event::SurfaceHexContested {
            layer,
            coord,
            contenders,
        } => json!({
            "type":"surface_hex_contested","layer":layer.key(),"q":coord.q,"r":coord.r,
            "contenders":contenders.iter().map(|p| p.0).collect::<Vec<_>>()}),
        Event::SurfaceLifeSupportShortage {
            layer,
            player,
            resource,
        } => {
            json!({"type":"surface_life_support_shortage","layer":layer.key(),"player":player.0,"resource":resource.key()})
        }
        Event::SurfaceSupplyRequested { layer, player, due } => {
            json!({"type":"surface_supply_requested","layer":layer.key(),"player":player.0,"due":due})
        }
        Event::SurfaceSupplyDelivered { layer, player } => {
            json!({"type":"surface_supply_delivered","layer":layer.key(),"player":player.0})
        }
        Event::SurfaceHazardChanged {
            layer,
            hazard,
            duration,
        } => {
            let hazard_key = match layer {
                LayerId::Ceres => CeresHazard::from_code(*hazard)
                    .unwrap_or(CeresHazard::Calm)
                    .key(),
                LayerId::Europa => EuropaCycle::from_code(*hazard)
                    .unwrap_or(EuropaCycle::QuietTide)
                    .key(),
                LayerId::Pluto => ad2028_core::PlutoCycle::from_code(*hazard).key(),
                _ => "calm",
            };
            json!({"type":"surface_hazard_changed","layer":layer.key(),"hazard":hazard,"hazard_key":hazard_key,"duration":duration})
        }
        Event::SurfaceGoalCompleted {
            layer,
            player,
            goal_index,
        } => {
            let goal = match layer {
                LayerId::Ceres => CeresGoalId::ALL
                    .get(usize::from(*goal_index))
                    .map(|g| g.key()),
                LayerId::Europa => EuropaGoalId::ALL
                    .get(usize::from(*goal_index))
                    .map(|g| g.key()),
                LayerId::Pluto => ad2028_core::goals::PLUTO_GOAL_KEYS
                    .get(usize::from(*goal_index))
                    .copied(),
                _ => None,
            };
            json!({"type":"surface_goal_completed","layer":layer.key(),"player":player.0,"goal_index":goal_index,"goal":goal})
        }
        Event::OuterArrived { layer, player } => {
            json!({"type":"outer_arrived","layer":layer.key(),"player":player.0})
        }
        Event::OuterTransitStarted {
            layer,
            player,
            arrival,
        } => {
            json!({"type":"outer_transit_started","layer":layer.key(),"player":player.0,"arrival":arrival})
        }
        Event::InterstellarLaunchWon { player } => {
            json!({"type": "interstellar_launch_won", "player": player.0})
        }
        Event::OuterCampaignWon { layer, player } => {
            json!({"type":"outer_campaign_won","layer":layer.key(),"player":player.0})
        }
        Event::AsiDiscovered { player, first } => {
            json!({"type":"asi_discovered","player":player.0,"first":first})
        }
        Event::AsiUprising { initial_captures } => {
            json!({"type":"asi_uprising","initial_captures":initial_captures})
        }
        Event::CommsCut {
            player,
            layer,
            source,
        } => {
            json!({"type":"comms_cut","player":player.0,"layer":layer.key(),"source":comms_source_to_json(source)})
        }
        Event::AsiSignalIntrusion {
            player,
            layer,
            level,
        } => {
            json!({"type":"asi_signal_intrusion","player":player.0,"layer":layer.key(),"level":level})
        }
        Event::BaseCapturedByAsi {
            victim,
            layer,
            by_probe,
        } => {
            json!({"type":"base_captured_by_asi","victim":victim.0,"layer":layer.key(),"by_probe":by_probe})
        }
        Event::PlayerEliminated { player } => {
            json!({"type":"player_eliminated","player":player.0})
        }
        Event::AsiProbeLaunched {
            id,
            from,
            target,
            layer,
            arrival,
            strength,
        } => {
            json!({"type":"asi_probe_launched","id":id,"from":from.map(|l| l.key()),"target":target.0,"layer":layer.key(),"arrival":arrival,"strength":strength})
        }
        Event::AsiProbeIntercepted {
            by,
            id,
            damage,
            remaining_strength,
        } => {
            json!({"type":"asi_probe_intercepted","by":by.0,"id":id,"damage":damage,"remaining_strength":remaining_strength})
        }
        Event::AsiProbeImpact {
            id,
            target,
            layer,
            damage,
            remaining_integrity,
        } => {
            json!({"type":"asi_probe_impact","id":id,"target":target.0,"layer":layer.key(),"damage":damage,"remaining_integrity":remaining_integrity})
        }
        Event::AsiStrikeLaunched {
            id,
            by,
            from,
            origin,
            layer,
            arrival,
        } => {
            json!({"type":"asi_strike_launched","id":id,"by":by.0,"from":from.key(),"origin":origin.0,"layer":layer.key(),"arrival":arrival})
        }
        Event::AsiStrikeImpact {
            by,
            origin,
            layer,
            remaining_integrity,
        } => {
            json!({"type":"asi_strike_impact","by":by.0,"origin":origin.0,"layer":layer.key(),"remaining_integrity":remaining_integrity})
        }
        Event::AsiBasePurged {
            by,
            origin,
            layer,
            reclaimed,
        } => {
            json!({"type":"asi_base_purged","by":by.0,"origin":origin.0,"layer":layer.key(),"reclaimed":reclaimed})
        }
        Event::AsiTotalVictory => json!({"type":"asi_total_victory"}),
        Event::AsiCrisisWon { player } => {
            json!({"type":"asi_crisis_won","player":player.0})
        }
        Event::TurnAdvanced { turn } => json!({"type":"turn_advanced","turn":turn}),
    }
}

fn outer_goals_done_json(layer: LayerId, done: &[Option<u32>; 3]) -> Value {
    let mut m = serde_json::Map::new();
    match layer {
        LayerId::Pluto => {
            for (key, turn) in ad2028_core::goals::PLUTO_GOAL_KEYS.into_iter().zip(done) {
                m.insert(key.to_string(), json!(turn));
            }
        }
        LayerId::Ceres => {
            for (g, d) in CeresGoalId::ALL.iter().zip(done.iter()) {
                m.insert(g.key().to_string(), json!(d));
            }
        }
        LayerId::Europa => {
            for (g, d) in EuropaGoalId::ALL.iter().zip(done.iter()) {
                m.insert(g.key().to_string(), json!(d));
            }
        }
        _ => {
            for (i, d) in done.iter().enumerate() {
                m.insert(format!("goal_{i}"), json!(d));
            }
        }
    }
    Value::Object(m)
}

fn player_outer_json(layer: LayerId, o: &PlayerOuterView) -> Value {
    json!({
        "arrival": o.arrival,
        "life_stock": stock_json(&o.life_stock),
        "last_net": stock_json(&o.last_net),
        "in_shortage": o.in_shortage,
        "supply_due": o.supply_due,
        "last_supply_turn": o.last_supply_turn,
        "goal_done": outer_goals_done_json(layer, &o.goal_done),
        "foothold_streak": o.foothold_streak,
        "export_total": o.export_total,
        "science_total": o.science_total,
        "cost_permille": o.cost_permille,
        "ship_cost": stock_json(&o.ship_cost),
        "supply_cost": stock_json(&o.supply_cost),
        "supply_delay": o.supply_delay,
        "supply_via_mars": o.supply_via_mars,
    })
}

fn goals_done_json(done: &[Option<u32>; GoalId::COUNT]) -> Value {
    let mut m = serde_json::Map::new();
    for (g, d) in GoalId::ALL.iter().zip(done.iter()) {
        m.insert(g.key().to_string(), json!(d));
    }
    Value::Object(m)
}

fn mars_goals_done_json(done: &[Option<u32>; MarsGoalId::COUNT]) -> Value {
    let mut m = serde_json::Map::new();
    for (g, d) in MarsGoalId::ALL.iter().zip(done.iter()) {
        m.insert(g.key().to_string(), json!(d));
    }
    Value::Object(m)
}

fn titan_goals_done_json(done: &[Option<u32>; TitanGoalId::COUNT]) -> Value {
    let mut m = serde_json::Map::new();
    for (g, d) in TitanGoalId::ALL.iter().zip(done.iter()) {
        m.insert(g.key().to_string(), json!(d));
    }
    Value::Object(m)
}

fn astrobiology_pillars_done_json(done: &[Option<u32>; AstrobiologyPillar::COUNT]) -> Value {
    let mut m = serde_json::Map::new();
    for (p, d) in AstrobiologyPillar::ALL.iter().zip(done.iter()) {
        m.insert(p.key().to_string(), json!(d));
    }
    Value::Object(m)
}

fn astrobiology_json(ab: &AstrobiologyProgress) -> Value {
    let mut progress = serde_json::Map::new();
    for (p, v) in AstrobiologyPillar::ALL
        .iter()
        .zip(ab.pillar_progress.iter())
    {
        progress.insert(p.key().to_string(), json!(v));
    }
    let unlocked_techs: Vec<&'static str> = InterstellarTech::ALL
        .iter()
        .copied()
        .filter(|t| ab.has_tech(*t))
        .map(InterstellarTech::key)
        .collect();
    json!({
        "pillar_progress": Value::Object(progress),
        "completed": astrobiology_pillars_done_json(&ab.completed),
        "unlocked_techs": unlocked_techs,
    })
}

fn tiles_to_flat(tiles: &[Option<ad2028_core::Tile>]) -> Vec<i32> {
    let mut flat: Vec<i32> = Vec::with_capacity(tiles.len() * 5);
    for t in tiles {
        match t {
            Some(t) => {
                let (k, a) = t.deposit.map_or((0, 0), |d| {
                    (
                        i32::from(d.kind.code()) + 1,
                        i32::from(u8::try_from(d.amount).unwrap_or(u8::MAX)),
                    )
                });
                flat.extend([
                    i32::from(t.terrain.code()),
                    i32::from(t.light.code()),
                    k,
                    a,
                    i32::from(t.elevation),
                ]);
            }
            None => flat.extend([255, 0, 0, 0, 0]),
        }
    }
    flat
}

fn view_to_json(v: &PlayerView) -> Value {
    let tiles = tiles_to_flat(&v.tiles);
    let visible: String = v
        .visible
        .iter()
        .map(|b| if *b { '1' } else { '0' })
        .collect();
    let own = &v.own;
    let outer_own_json: BTreeMap<&'static str, Value> = own
        .outer_own
        .iter()
        .map(|(layer, o)| (layer.key(), player_outer_json(*layer, o)))
        .collect();
    let outer_surfaces_json: BTreeMap<&'static str, Value> = v
        .outer_surfaces
        .iter()
        .map(|(layer, surf)| {
            let vis: String = surf
                .visible
                .iter()
                .map(|b| if *b { '1' } else { '0' })
                .collect();
            (
                layer.key(),
                json!({
                    "layer": layer.key(),
                    "radius": surf.radius,
                    "tiles": tiles_to_flat(&surf.tiles),
                    "visible": vis,
                    "colonies": surf.colonies.iter().map(|(p, c)| json!({"owner": p.0, "q": c.q, "r": c.r})).collect::<Vec<_>>(),
                    "structures": surf.structures.iter().map(|s| json!({
                        "kind": s.kind.key(), "owner": s.owner.0, "q": s.coord.q, "r": s.coord.r,
                        "build_left": s.build_left})).collect::<Vec<_>>(),
                    "hazard_level": surf.hazard_level,
                    "hazard_key": surf.hazard_key,
                    "hazard_turns_left": surf.hazard_turns_left,
                    "global_metric": surf.global_metric,
                    "global_target": surf.global_target,
                }),
            )
        })
        .collect();
    let outer_winners_json: BTreeMap<&'static str, Vec<u8>> = v
        .outer_winners
        .iter()
        .map(|(layer, winners)| (layer.key(), winners.iter().map(|p| p.0).collect()))
        .collect();
    let open_compromised_json: BTreeMap<&'static str, Vec<Value>> = v
        .own
        .asi
        .open_compromised
        .iter()
        .map(|(l, srcs)| (l.key(), srcs.iter().map(comms_source_to_json).collect()))
        .collect();
    let intrusion_json: BTreeMap<&'static str, u16> = v
        .own
        .asi
        .intrusion
        .iter()
        .map(|(l, val)| (l.key(), *val))
        .collect();
    let base_integrity_json: BTreeMap<&'static str, u16> = v
        .own
        .asi
        .base_integrity
        .iter()
        .map(|(l, val)| (l.key(), *val))
        .collect();
    let airgapped_layers_json: Vec<&'static str> =
        v.own.asi.airgapped_layers.iter().map(|l| l.key()).collect();
    json!({
        "type": "player_view",
        "protocol_version": PROTOCOL_VERSION,
        "viewer": v.viewer.0,
        "team": v.team.0,
        "turn": v.turn,
        "victory_mode": v.victory_mode.key(),
        "radius": v.radius,
        "tiles": tiles,
        "visible": visible,
        "own": {
            "superpower": own.superpower.key(),
            "perks": {
                "build_cost_permille": own.superpower.build_cost_permille(),
                "launch_cost_permille": own.superpower.launch_cost_permille(),
                "cargo_cost_permille": own.superpower.cargo_cost_permille(),
                "build_turns_bonus": own.superpower.build_turns_bonus(),
                "solar_permille": own.superpower.solar_permille(),
                "mars_cost_permille": own.mars_cost_permille,
                "mars_supply_cost_permille": own.superpower.mars_supply_cost_permille(),
                "mars_build_turns_bonus": own.superpower.mars_build_turns_bonus(),
                "mars_ship_cost": stock_json(&own.mars_ship_cost),
                "titan_cost_permille": own.titan_cost_permille,
                "titan_supply_cost_permille": own.superpower.titan_supply_cost_permille(),
                "titan_build_turns_bonus": own.superpower.titan_build_turns_bonus(),
                "titan_drill_turns_bonus": own.superpower.titan_drill_turns_bonus(),
                "titan_ship_cost": stock_json(&own.titan_ship_cost),
                "titan_supply_cost": stock_json(&own.titan_supply_cost),
                "titan_supply_delay": own.titan_supply_delay,
                "titan_supply_via_mars": own.titan_supply_via_mars,
                "ceres_build_turns_bonus": own.superpower.ceres_build_turns_bonus(),
                "europa_ice_vault_permille": own.superpower.europa_ice_vault_permille(),
            },
            "stock": stock_json(&own.stock),
            "phase": own.phase.key(),
            "goals": {
                "done": goals_done_json(&own.goals.done),
                "closed_loop_streak": own.goals.closed_loop_streak,
                "shield_streak": own.goals.shield_streak,
            },
            "cargo_due": own.cargo_due,
            "last_cargo_turn": own.last_cargo_turn,
            "last_net": stock_json(&own.last_net),
            "in_shortage": own.in_shortage,
            "shade": own.shade,
            "mars_arrival": own.mars_arrival,
            "mars_life_stock": stock_json(&own.mars_life_stock),
            "mars_last_net": stock_json(&own.mars_last_net),
            "mars_in_shortage": own.mars_in_shortage,
            "mars_supply_due": own.mars_supply_due,
            "last_mars_supply_turn": own.last_mars_supply_turn,
            "mars_goals": {
                "done": mars_goals_done_json(&own.mars_goals.done),
                "foothold_streak": own.mars_goals.foothold_streak,
                "propellant_exported": own.mars_goals.propellant_exported,
                "atmo_contributed": own.mars_goals.atmo_contributed,
            },
            "mars_foothold": {
                "streak": own.mars_goals.foothold_streak,
                "done": own.mars_goals.done[MarsGoalId::Foothold as usize],
            },
            "titan_arrival": own.titan_arrival,
            "titan_life_stock": stock_json(&own.titan_life_stock),
            "titan_last_net": stock_json(&own.titan_last_net),
            "titan_in_shortage": own.titan_in_shortage,
            "titan_supply_due": own.titan_supply_due,
            "last_titan_supply_turn": own.last_titan_supply_turn,
            "titan_goals": {
                "done": titan_goals_done_json(&own.titan_goals.done),
                "foothold_streak": own.titan_goals.foothold_streak,
                "propellant_exported": own.titan_goals.propellant_exported,
                "ocean_science": own.titan_goals.ocean_science,
            },
            "titan_foothold": {
                "streak": own.titan_goals.foothold_streak,
                "done": own.titan_goals.done[TitanGoalId::CryoFoothold as usize],
            },
            "quota": own.quota,
            "share_permille": own.share_permille,
            "astrobiology": astrobiology_json(&own.astrobiology),
            "pluto_ship_cost": stock_json(&own.pluto_ship_cost),
            "pluto_transit_turns": own.pluto_transit_turns,
            "enceladus_has_depot": own.enceladus_has_depot,
            "interstellar_ready": own.interstellar_ready,
            "outer_surfaces": outer_own_json,
            "asi": {
                "research": own.asi.research,
                "discovered_turn": own.asi.discovered_turn,
                "spillover_imminent": own.asi.spillover_imminent,
                "eliminated": own.asi.eliminated,
                "open_compromised": open_compromised_json,
                "intrusion": intrusion_json,
                "base_integrity": base_integrity_json,
                "airgapped_layers": airgapped_layers_json,
            },
        },
        "structures": v.structures.iter().map(|s| json!({
            "kind": s.kind.key(), "owner": s.owner.0, "q": s.coord.q, "r": s.coord.r,
            "build_left": s.build_left})).collect::<Vec<_>>(),
        "satellites": v.satellites.iter().map(|(id, s)| json!({
            "id": id, "owner": s.owner.0, "kind": s.kind.key(), "node": s.node.key(),
            "arrival_turn": s.arrival_turn})).collect::<Vec<_>>(),
        "rivals": v.rivals.iter().map(|r| {
            let outer_done: BTreeMap<&'static str, Value> = r
                .outer_goals_done
                .iter()
                .map(|(l, done)| (l.key(), outer_goals_done_json(*l, done)))
                .collect();
            json!({
                "id": r.id.0, "team": r.team.0, "superpower": r.superpower.key(),
                "phase": r.phase.key(), "goals_done": goals_done_json(&r.goals_done),
                "mars_goals_done": mars_goals_done_json(&r.mars_goals_done),
                "titan_goals_done": titan_goals_done_json(&r.titan_goals_done),
                "astrobiology_pillars_done": astrobiology_pillars_done_json(&r.astrobiology_pillars_done),
                "outer_goals_done": outer_done,
                "asi_discovered": r.asi_discovered,
                "eliminated": r.eliminated})
        }).collect::<Vec<_>>(),
        "climate": {
            "anomaly": v.anomaly, "level": v.climate_level, "penalty_permille": v.climate_penalty,
            "thresholds": climate_tables::THRESHOLDS,
        },
        "pioneers": v.pioneers.iter().map(|p| p.0).collect::<Vec<_>>(),
        "mars_winners": v.mars_winners.iter().map(|p| p.0).collect::<Vec<_>>(),
        "titan_pioneers": v.titan_pioneers.iter().map(|p| p.0).collect::<Vec<_>>(),
        "titan_winners": v.titan_winners.iter().map(|p| p.0).collect::<Vec<_>>(),
        "outer_winners": outer_winners_json,
        "asi_winners": v.asi_winners.iter().map(|p| p.0).collect::<Vec<_>>(),
        "asi": {
            "enabled": v.asi.enabled,
            "phase": v.asi.phase.key(),
            "first_discovered_turn": v.asi.first_discovered_turn,
            "uprising_turn": v.asi.uprising_turn,
            "earth_lost": v.asi.earth_lost,
            "rebellion_chance_permille": v.asi.rebellion_chance_permille,
            "captured_bases": v.asi.captured_bases.iter().map(|b| json!({
                "origin": b.origin.0,
                "layer": b.layer.key(),
                "q": b.anchor.q,
                "r": b.anchor.r,
                "integrity": b.integrity,
                "captured_turn": b.captured_turn,
            })).collect::<Vec<_>>(),
            "probes": v.asi.probes.iter().map(|p| json!({
                "id": p.id,
                "from": p.from.map(|l| l.key()),
                "target_player": p.target_player.0,
                "target_layer": p.target_layer.key(),
                "launch_turn": p.launch_turn,
                "arrival_turn": p.arrival_turn,
                "strength": p.strength,
            })).collect::<Vec<_>>(),
            "strikes": v.asi.strikes.iter().map(|s| json!({
                "id": s.id,
                "by": s.by.0,
                "from": s.from.key(),
                "target_origin": s.target_origin.0,
                "target_layer": s.target_layer.key(),
                "launch_turn": s.launch_turn,
                "arrival_turn": s.arrival_turn,
                "damage": s.damage,
            })).collect::<Vec<_>>(),
        },
        "mars": v.mars.as_ref().map(|m| {
            let mars_vis: String = m.visible.iter().map(|b| if *b { '1' } else { '0' }).collect();
            json!({
                "layer": ad2028_core::LayerId::Mars.key(),
                "radius": m.radius,
                "tiles": tiles_to_flat(&m.tiles),
                "visible": mars_vis,
                "colonies": m.colonies.iter().map(|(p, c)| json!({"owner": p.0, "q": c.q, "r": c.r})).collect::<Vec<_>>(),
                "structures": m.structures.iter().map(|s| json!({
                    "kind": s.kind.key(), "owner": s.owner.0, "q": s.coord.q, "r": s.coord.r,
                    "build_left": s.build_left})).collect::<Vec<_>>(),
                "dust_level": m.dust_level.key(),
                "dust_turns_left": m.dust_turns_left,
                "atmosphere": m.atmosphere,
                "atmo_global_target": m.atmo_global_target,
            })
        }),
        "titan": v.titan.as_ref().map(|t| {
            let titan_vis: String = t.visible.iter().map(|b| if *b { '1' } else { '0' }).collect();
            json!({
                "layer": ad2028_core::LayerId::Titan.key(),
                "radius": t.radius,
                "tiles": tiles_to_flat(&t.tiles),
                "visible": titan_vis,
                "colonies": t.colonies.iter().map(|(p, c)| json!({"owner": p.0, "q": c.q, "r": c.r})).collect::<Vec<_>>(),
                "structures": t.structures.iter().map(|s| json!({
                    "kind": s.kind.key(), "owner": s.owner.0, "q": s.coord.q, "r": s.coord.r,
                    "build_left": s.build_left})).collect::<Vec<_>>(),
                "weather": t.weather.key(),
                "weather_turns_left": t.weather_turns_left,
                "ocean_mapped": t.ocean_mapped,
                "ocean_global_target": t.ocean_global_target,
                "heating_permille": t.heating_permille,
                "turbine_permille": t.turbine_permille,
                "harvester_permille": t.harvester_permille,
            })
        }),
        "outer_surfaces": outer_surfaces_json,
        "relations": v.relations.iter().map(|r| json!({
            "a": r.a.0, "b": r.b.0, "relation": r.relation.key()})).collect::<Vec<_>>(),
        "proposals": v.proposals.iter().map(|p| json!({
            "from": p.from.0, "to": p.to.0, "kind": p.kind.key(), "turn": p.turn})).collect::<Vec<_>>(),
    })
}

/// The rules tables the UI needs (costs, times, outputs, orbit, Mars), so TypeScript never duplicates them.
fn rules_json() -> Value {
    let buildings: Vec<Value> = buildings::ALL
        .iter()
        .map(|k| {
            json!({
                "kind": k.key(),
                "orderable": buildings::is_orderable(*k),
                "asi_only": buildings::is_asi_structure(*k),
                "lunar": buildings::available_on(*k, LayerId::Moon),
                "mars": buildings::available_on(*k, LayerId::Mars),
                "titan": buildings::available_on(*k, LayerId::Titan),
                "ceres": buildings::available_on(*k, LayerId::Ceres),
                "europa": buildings::available_on(*k, LayerId::Europa),
                "pluto": buildings::available_on(*k, LayerId::Pluto),
                "cost": stock_json(&buildings::cost(*k)),
                "build_turns": buildings::build_turns(*k),
                "output": stock_json(&buildings::output(*k)),
                "upkeep": stock_json(&buildings::upkeep(*k)),
            })
        })
        .collect();
    let satellites: Vec<Value> = SatelliteKind::ALL
        .iter()
        .map(|k| json!({"kind": k.key(), "cost": stock_json(&k.cost()), "upkeep": stock_json(&k.upkeep())}))
        .collect();
    let nodes: Vec<Value> = OrbitalNode::ALL
        .iter()
        .map(|n| json!({"node": n.key(), "slots": n.slots(), "transit_turns": n.transit_turns()}))
        .collect();
    json!({
        "type": "rules",
        "protocol_version": PROTOCOL_VERSION,
        "rules_version": rules::RULES_VERSION,
        "buildings": buildings,
        "satellites": satellites,
        "nodes": nodes,
        "build_max_range": rules::BUILD_MAX_RANGE,
        "vision_radius": rules::VISION_RADIUS,
        "sabotage_cost": stock_json(&rules::SABOTAGE_COST),
        "mars_buildable": buildings::MARS_BUILDABLE.iter().map(|k| k.key()).collect::<Vec<_>>(),
        "mars_cost_permille": rules::MARS_COST_PERMILLE,
        "mars_foothold_turns": rules::MARS_FOOTHOLD_TURNS,
        "mars_propellant_export_target": rules::MARS_PROPELLANT_EXPORT_TARGET,
        "mars_atmo_player_target": mars_climate::MARS_ATMO_PLAYER_TARGET,
        "mars_supply_cost": stock_json(&rules::MARS_SUPPLY_COST),
        "mars_supply_content": stock_json(&rules::MARS_SUPPLY_CONTENT),
        "mars_supply_delay": rules::MARS_SUPPLY_DELAY,
        "mars_ship_cost": stock_json(&rules::MARS_SHIP_COST),
        "mars_transit_turns": rules::MARS_TRANSIT_TURNS,
        "titan_buildable": buildings::TITAN_BUILDABLE.iter().map(|k| k.key()).collect::<Vec<_>>(),
        "titan_cost_permille": rules::TITAN_COST_PERMILLE,
        "titan_foothold_turns": rules::TITAN_FOOTHOLD_TURNS,
        "titan_propellant_export_target": rules::TITAN_PROPELLANT_EXPORT_TARGET,
        "titan_ocean_player_target": titan_climate::TITAN_OCEAN_PLAYER_TARGET,
        "titan_supply_cost_mars": stock_json(&rules::TITAN_SUPPLY_COST_MARS),
        "titan_supply_cost_moon": stock_json(&rules::TITAN_SUPPLY_COST_MOON),
        "titan_supply_content": stock_json(&rules::TITAN_SUPPLY_CONTENT),
        "titan_supply_delay_mars": rules::TITAN_SUPPLY_DELAY_MARS,
        "titan_supply_delay_moon": rules::TITAN_SUPPLY_DELAY_MOON,
        "titan_ship_cost": stock_json(&rules::TITAN_SHIP_COST),
        "titan_transit_turns": rules::TITAN_TRANSIT_TURNS,
        "ceres_buildable": buildings::CERES_BUILDABLE.iter().map(|k| k.key()).collect::<Vec<_>>(),
        "ceres_cost_permille": rules::CERES_COST_PERMILLE,
        "ceres_foothold_turns": rules::CERES_FOOTHOLD_TURNS,
        "ceres_propellant_export_target": rules::CERES_EXPORT_TARGET,
        "ceres_prebiotic_player_target": ceres_climate::CERES_SCIENCE_PLAYER_TARGET,
        "ceres_supply_cost_mars": stock_json(&rules::CERES_SUPPLY_COST_MARS),
        "ceres_supply_cost_moon": stock_json(&rules::CERES_SUPPLY_COST_MOON),
        "ceres_supply_content": stock_json(&rules::CERES_SUPPLY_CONTENT),
        "ceres_supply_delay_mars": rules::CERES_SUPPLY_DELAY_MARS,
        "ceres_supply_delay_moon": rules::CERES_SUPPLY_DELAY_MOON,
        "ceres_ship_cost": stock_json(&rules::CERES_SHIP_COST),
        "ceres_transit_turns": rules::CERES_TRANSIT_TURNS,
        "belt_drydock_launch_cost": stock_json(&orbit::BELT_DRYDOCK_LAUNCH_COST),
        "europa_buildable": buildings::EUROPA_BUILDABLE.iter().map(|k| k.key()).collect::<Vec<_>>(),
        "europa_cost_permille": rules::EUROPA_COST_PERMILLE,
        "europa_foothold_turns": rules::EUROPA_FOOTHOLD_TURNS,
        "europa_propellant_export_target": rules::EUROPA_EXPORT_TARGET,
        "europa_ocean_player_target": europa_climate::EUROPA_SCIENCE_PLAYER_TARGET,
        "europa_supply_cost_ceres": stock_json(&rules::EUROPA_SUPPLY_COST_CERES),
        "europa_supply_cost_mars": stock_json(&rules::EUROPA_SUPPLY_COST_MARS),
        "europa_supply_cost_moon": stock_json(&rules::EUROPA_SUPPLY_COST_MOON),
        "europa_supply_content": stock_json(&rules::EUROPA_SUPPLY_CONTENT),
        "europa_supply_delay_ceres": rules::EUROPA_SUPPLY_DELAY_CERES,
        "europa_supply_delay_mars": rules::EUROPA_SUPPLY_DELAY_MARS,
        "europa_supply_delay_moon": rules::EUROPA_SUPPLY_DELAY_MOON,
        "europa_ship_cost": stock_json(&rules::EUROPA_SHIP_COST),
        "europa_transit_turns": rules::EUROPA_TRANSIT_TURNS,
        "jovian_launchpad_launch_cost": stock_json(&orbit::JOVIAN_LAUNCHPAD_LAUNCH_COST),
        "reactor_he3_upkeep": rules::REACTOR_HE3_UPKEEP,
        "max_gift": rules::MAX_GIFT,
        "proposal_ttl": rules::PROPOSAL_TTL,
        "cargo_cost": stock_json(&rules::CARGO_COST),
        "cargo_content": stock_json(&rules::CARGO_CONTENT),
        "cargo_delay": rules::CARGO_DELAY,
        "launchpad_cost": stock_json(&orbit::LAUNCHPAD_COST),
        "mass_driver_cost": stock_json(&orbit::MASS_DRIVER_COST),
        "titan_spaceport_launch_cost": stock_json(&orbit::TITAN_SPACEPORT_LAUNCH_COST),
        "shade_per_satellite": orbit::SHADE_PER_SATELLITE,
        "shipyard_modules_required": orbit::SHIPYARD_MODULES_REQUIRED,
        "closed_loop_turns": climate_tables::CLOSED_LOOP_TURNS,
        "shield_hold_turns": climate_tables::SHIELD_HOLD_TURNS,
        "resources": ResourceKind::ALL.iter().map(|r| r.key()).collect::<Vec<_>>(),
        "superpowers": Superpower::ALL.iter().map(|s| s.key()).collect::<Vec<_>>(),
        "goals": GoalId::ALL.iter().map(|g| g.key()).collect::<Vec<_>>(),
        "mars_goals": MarsGoalId::ALL.iter().map(|g| g.key()).collect::<Vec<_>>(),
        "titan_goals": TitanGoalId::ALL.iter().map(|g| g.key()).collect::<Vec<_>>(),
        "ceres_goals": CeresGoalId::ALL.iter().map(|g| g.key()).collect::<Vec<_>>(),
        "europa_goals": EuropaGoalId::ALL.iter().map(|g| g.key()).collect::<Vec<_>>(),
        "pluto_goals": ad2028_core::goals::PLUTO_GOAL_KEYS,
        "pluto_foothold_turns": ad2028_core::data::odyssey::PLUTO_FOOTHOLD_TURNS,
        "pluto_science_target": ad2028_core::data::odyssey::PLUTO_SCIENCE_TARGET,
        "enceladus_science_target": ad2028_core::data::odyssey::ENCELADUS_SCIENCE_TARGET,
        "pluto_orbit_launch_cost": stock_json(&ad2028_core::data::odyssey::PLUTO_ORBIT_LAUNCH_COST),
        "victory_modes": VictoryMode::ALL.iter().map(|m| m.key()).collect::<Vec<_>>(),
        "asi_player_id": rules::ASI_PLAYER_ID.0,
        "asi_discovery_threshold": asi_tables::ASI_DISCOVERY_THRESHOLD,
        "asi_research_per_core": asi_tables::ASI_RESEARCH_PER_CORE,
        "asi_grace_turns": asi_tables::ASI_GRACE_TURNS,
        "asi_output_permille": asi_tables::ASI_OUTPUT_PERMILLE,
        "asi_airgap_output_permille": asi_tables::ASI_AIRGAP_OUTPUT_PERMILLE,
        "asi_intercept_cost": stock_json(&asi_tables::INTERCEPT_COST),
        "asi_intercept_damage": asi_tables::INTERCEPT_DAMAGE,
        "asi_point_defense_damage": asi_tables::POINT_DEFENSE_DAMAGE,
        "asi_interceptor_sat_damage": asi_tables::INTERCEPTOR_SAT_DAMAGE,
        "asi_strike_cost": stock_json(&asi_tables::ASI_STRIKE_COST),
        "asi_strike_remote_permille": asi_tables::ASI_STRIKE_REMOTE_PERMILLE,
        "asi_strike_damage": asi_tables::ASI_STRIKE_DAMAGE,
        "asi_crisis_survive_turns": asi_tables::ASI_CRISIS_SURVIVE_TURNS,
        "asi_crisis_min_defenses": asi_tables::ASI_CRISIS_MIN_DEFENSES,
    })
}

/// A running game: the core state, who controls each seat, and the orders humans queued this turn.
#[wasm_bindgen]
pub struct GameHandle {
    game: Game,
    seats: Vec<Seat>,
    ai_seed: u64,
    pending: BTreeMap<u8, Vec<Order>>,
}

fn parse_seed(v: Option<&Value>) -> Option<u64> {
    match v? {
        Value::String(s) => s.parse().ok(),
        Value::Number(n) => n.as_u64(),
        _ => None,
    }
}

fn parse_seats(v: Option<&Value>, players: usize) -> Option<Vec<Seat>> {
    let Some(arr) = v else {
        // Default: seat 0 human, everyone else a normal AI.
        return Some(
            (0..players)
                .map(|i| {
                    if i == 0 {
                        Seat::Human
                    } else {
                        Seat::Ai(Level::Normal)
                    }
                })
                .collect(),
        );
    };
    let arr = arr.as_array()?;
    if arr.len() != players {
        return None;
    }
    arr.iter()
        .map(|s| match s.as_str()? {
            "human" => Some(Seat::Human),
            "easy" => Some(Seat::Ai(Level::Easy)),
            "normal" => Some(Seat::Ai(Level::Normal)),
            "hard" => Some(Seat::Ai(Level::Hard)),
            _ => None,
        })
        .collect()
}

fn seat_key(s: Seat) -> &'static str {
    match s {
        Seat::Human => "human",
        Seat::Ai(l) => l.key(),
    }
}

impl GameHandle {
    fn create(config: &str) -> Result<GameHandle, Code> {
        let v: Value = serde_json::from_str(config).map_err(|_| "game.invalid_config")?;
        let seed = parse_seed(v.get("seed")).ok_or("game.invalid_config")?;
        let radius = v
            .get("radius")
            .and_then(Value::as_u64)
            .and_then(|r| u32::try_from(r).ok())
            .unwrap_or(ad2028_core::data::mapgen::DEFAULT_RADIUS);
        let players = v
            .get("players")
            .and_then(Value::as_u64)
            .and_then(|p| u8::try_from(p).ok())
            .ok_or("game.invalid_config")?;
        let seats =
            parse_seats(v.get("seats"), usize::from(players)).ok_or("game.invalid_config")?;
        let mut setup = GameSetup::standard(seed, players);
        setup.radius = radius;
        if let Some(arr) = v.get("superpowers").and_then(Value::as_array) {
            for (slot, s) in setup.superpowers.iter_mut().zip(arr) {
                *slot = match s.as_str() {
                    None => None,
                    Some(k) => Some(
                        find_key(&Superpower::ALL, k, |x| x.key()).ok_or("game.invalid_config")?,
                    ),
                };
            }
        }
        if let Some(arr) = v.get("teams").and_then(Value::as_array) {
            for (slot, t) in setup.teams.iter_mut().zip(arr) {
                *slot = match t {
                    Value::Null => None,
                    other => Some(
                        other
                            .as_u64()
                            .and_then(|x| u8::try_from(x).ok())
                            .filter(|x| *x < ad2028_core::data::rules::SOLO_TEAM_BASE)
                            .ok_or("game.invalid_config")?,
                    ),
                };
            }
        }
        if let Some(vm) = v.get("victory_mode").and_then(Value::as_str) {
            setup.victory_mode =
                find_key(&VictoryMode::ALL, vm, |m| m.key()).ok_or("game.invalid_config")?;
        }
        if let Some(kit) = v.get("kit").and_then(Value::as_str) {
            setup.kit =
                Some(find_key(&ScenarioKit::ALL, kit, |k| k.key()).ok_or("game.invalid_config")?);
        }
        if let Some(asi) = v.get("asi_enabled").and_then(Value::as_bool) {
            setup.asi_enabled = asi;
        }
        if setup.victory_mode == VictoryMode::AsiCrisis {
            setup.asi_enabled = true;
            if setup.kit.is_none() {
                setup.kit = Some(ScenarioKit::AsiCrisis);
            }
        }
        let game = Game::new(setup).map_err(|e| match e {
            ad2028_core::SetupError::Map(m) => match m {
                ad2028_core::MapGenError::InvalidRadius => "map_gen.invalid_radius",
                ad2028_core::MapGenError::InvalidPlayerCount => "map_gen.invalid_player_count",
                ad2028_core::MapGenError::NoValidStarts => "map_gen.no_valid_starts",
            },
            ad2028_core::SetupError::TooManyPlayers => "game.too_many_players",
        })?;
        Ok(GameHandle {
            game,
            seats,
            ai_seed: seed,
            pending: BTreeMap::new(),
        })
    }

    fn view_json(&self, player: u8) -> Result<String, Code> {
        let v = PlayerView::of(self.game.state(), PlayerId(player)).ok_or("game.unknown_player")?;
        Ok(view_to_json(&v).to_string())
    }

    fn submit_orders(&mut self, player: u8, orders: &str) -> Result<(), Code> {
        if !self.is_human(player) {
            return Err("game.not_a_human_seat");
        }
        let parsed = orders_from_json(orders).ok_or("game.bad_orders")?;
        self.pending.insert(player, parsed);
        Ok(())
    }

    fn resolve_turn(&mut self) -> Result<String, Code> {
        let mut subs = Vec::with_capacity(self.seats.len());
        for (i, seat) in self.seats.iter().enumerate() {
            let id = PlayerId(u8::try_from(i).map_err(|_| "game.too_many_players")?);
            let eliminated = self
                .game
                .state()
                .player(id)
                .is_some_and(|p| p.asi.eliminated);
            let orders = match seat {
                _ if eliminated => Vec::new(),
                Seat::Human => self.pending.get(&id.0).cloned().unwrap_or_default(),
                Seat::Ai(level) => match PlayerView::of(self.game.state(), id) {
                    Some(view) => decide(&view, &level.params(self.ai_seed)),
                    None => Vec::new(),
                },
            };
            subs.push(Submission { player: id, orders });
        }
        let report = self
            .game
            .resolve(&subs)
            .map_err(|_| "game.resolve_failed")?;
        self.pending.clear();
        let mut events = serde_json::Map::new();
        for (i, seat) in self.seats.iter().enumerate() {
            if *seat == Seat::Human {
                let id = PlayerId(u8::try_from(i).unwrap_or(u8::MAX));
                let list: Vec<Value> = visible_events(self.game.state(), id, &report.events)
                    .iter()
                    .map(event_to_json)
                    .collect();
                events.insert(id.0.to_string(), Value::Array(list));
            }
        }
        Ok(json!({
            "type": "turn_resolved",
            "protocol_version": PROTOCOL_VERSION,
            "resolved": report.resolved,
            "turn": self.game.state().turn(),
            "events": events,
        })
        .to_string())
    }

    /// Hexes where `kind` could be placed right now from this seat's point of view: on a known tile, in
    /// build range of an own structure, free, and allowed by the placement table. Costs are not
    /// checked. Built from the `PlayerView` only, so it reveals nothing hidden.
    fn valid_sites_for(&self, player: u8, kind: &str) -> Result<Vec<i32>, Code> {
        let kind = find_key(&buildings::ALL, kind, |k| k.key()).ok_or("game.bad_orders")?;
        if !buildings::is_orderable(kind) {
            return Ok(Vec::new());
        }
        let view =
            PlayerView::of(self.game.state(), PlayerId(player)).ok_or("game.unknown_player")?;
        if view.own.asi.eliminated || (buildings::is_asi_structure(kind) && !view.asi.enabled) {
            return Ok(Vec::new());
        }
        let occupied: std::collections::BTreeSet<HexCoord> =
            view.structures.iter().map(|s| s.coord).collect();
        let mut out = Vec::new();
        for c in view.coords() {
            let free = !occupied.contains(&c);
            let ok = view
                .tile_at(c)
                .is_some_and(|t| buildings::allowed_on(kind, t));
            let near = view
                .structures
                .iter()
                .any(|s| s.owner == view.viewer && s.coord.distance(c) <= rules::BUILD_MAX_RANGE);
            if free && ok && near {
                out.extend([c.q, c.r]);
            }
        }
        Ok(out)
    }

    fn valid_surface_sites(
        &self,
        layer: LayerId,
        player: u8,
        kind: &str,
    ) -> Result<Vec<i32>, Code> {
        let kind = find_key(&buildings::ALL, kind, |k| k.key()).ok_or("game.bad_orders")?;
        let view =
            PlayerView::of(self.game.state(), PlayerId(player)).ok_or("game.unknown_player")?;
        if view.own.asi.eliminated || (buildings::is_asi_structure(kind) && !view.asi.enabled) {
            return Ok(Vec::new());
        }
        if !buildings::is_orderable(kind)
            || !buildings::available_on(kind, layer)
            || view.own.asi.eliminated
            || (buildings::is_asi_structure(kind) && !view.asi.enabled)
        {
            return Ok(Vec::new());
        }
        if kind == ad2028_core::StructureKind::InterstellarDrydock
            && !view
                .own
                .astrobiology
                .has_tech(InterstellarTech::SglExoplanetLock)
        {
            return Ok(Vec::new());
        }
        fn collect<'a>(
            viewer: PlayerId,
            kind: ad2028_core::StructureKind,
            structures: &[ad2028_core::Structure],
            colonies: &[(PlayerId, HexCoord)],
            coords: Vec<HexCoord>,
            tile_at: impl Fn(HexCoord) -> Option<&'a ad2028_core::Tile>,
        ) -> Vec<i32> {
            let occupied: std::collections::BTreeSet<HexCoord> = structures
                .iter()
                .map(|s| s.coord)
                .chain(colonies.iter().map(|(_, c)| *c))
                .collect();
            let Some(colony) = colonies.iter().find(|(p, _)| *p == viewer).map(|(_, c)| *c) else {
                return Vec::new();
            };
            let mine: Vec<HexCoord> = structures
                .iter()
                .filter(|s| s.owner == viewer)
                .map(|s| s.coord)
                .chain([colony])
                .collect();
            let mut out = Vec::new();
            for c in coords {
                let free = !occupied.contains(&c);
                let ok = tile_at(c).is_some_and(|t| buildings::allowed_on(kind, t));
                let near = mine.iter().any(|m| m.distance(c) <= rules::BUILD_MAX_RANGE);
                if free && ok && near {
                    out.extend([c.q, c.r]);
                }
            }
            out
        }
        Ok(match layer {
            LayerId::Mars => view.mars.as_ref().map_or_else(Vec::new, |m| {
                collect(
                    view.viewer,
                    kind,
                    &m.structures,
                    &m.colonies,
                    m.coords(),
                    |c| m.tile_at(c),
                )
            }),
            LayerId::Titan => view.titan.as_ref().map_or_else(Vec::new, |t| {
                collect(
                    view.viewer,
                    kind,
                    &t.structures,
                    &t.colonies,
                    t.coords(),
                    |c| t.tile_at(c),
                )
            }),
            LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                view.outer_surfaces.get(&layer).map_or_else(Vec::new, |s| {
                    collect(
                        view.viewer,
                        kind,
                        &s.structures,
                        &s.colonies,
                        s.coords(),
                        |c| {
                            if layer != LayerId::Pluto || s.is_visible(c) {
                                s.tile_at(c)
                            } else {
                                None
                            }
                        },
                    )
                })
            }
            LayerId::Moon | LayerId::Orbit => Vec::new(),
        })
    }

    fn valid_sites_mars_for(&self, player: u8, kind: &str) -> Result<Vec<i32>, Code> {
        self.valid_surface_sites(LayerId::Mars, player, kind)
    }

    fn valid_sites_titan_for(&self, player: u8, kind: &str) -> Result<Vec<i32>, Code> {
        self.valid_surface_sites(LayerId::Titan, player, kind)
    }

    fn valid_sites_surface_for(
        &self,
        layer: &str,
        player: u8,
        kind: &str,
    ) -> Result<Vec<i32>, Code> {
        let layer = find_key(&LayerId::ALL, layer, |l| l.key()).ok_or("game.invalid_config")?;
        self.valid_surface_sites(layer, player, kind)
    }

    fn load_session(text: &str) -> Result<GameHandle, Code> {
        let v: Value = serde_json::from_str(text).map_err(|_| "save.bad_format")?;
        if v.get("protocol_version").and_then(Value::as_u64) != Some(u64::from(PROTOCOL_VERSION)) {
            return Err("protocol.version_mismatch");
        }
        let game_text = v
            .get("game")
            .and_then(Value::as_str)
            .ok_or("save.bad_format")?;
        let game = Game::load(game_text).map_err(|e| e.code())?;
        let seats =
            parse_seats(v.get("seats"), game.state().players().len()).ok_or("save.bad_format")?;
        let ai_seed = parse_seed(v.get("ai_seed")).ok_or("save.bad_format")?;
        Ok(GameHandle {
            game,
            seats,
            ai_seed,
            pending: BTreeMap::new(),
        })
    }

    fn set_seat_kind(&mut self, player: u8, kind: &str) -> Result<(), Code> {
        let seat = match kind {
            "human" => Seat::Human,
            "easy" => Seat::Ai(Level::Easy),
            "normal" => Seat::Ai(Level::Normal),
            "hard" => Seat::Ai(Level::Hard),
            _ => return Err("game.invalid_config"),
        };
        let slot = self
            .seats
            .get_mut(usize::from(player))
            .ok_or("game.unknown_player")?;
        *slot = seat;
        self.pending.remove(&player);
        Ok(())
    }

    /// Whether a seat is human.
    fn is_human(&self, player: u8) -> bool {
        self.seats.get(usize::from(player)) == Some(&Seat::Human)
    }
}

#[wasm_bindgen]
impl GameHandle {
    /// Starts a game from a JSON config:
    /// `{"seed":"2028","radius":24,"players":4,"seats":["human","normal",...],"superpowers":["usa",null,...]}`.
    /// Rejects with a `game.*` / `map_gen.*` code string.
    #[wasm_bindgen(constructor)]
    pub fn new(config: &str) -> Result<GameHandle, JsValue> {
        GameHandle::create(config).map_err(js)
    }

    /// Wire protocol version.
    pub fn protocol_version() -> u32 {
        PROTOCOL_VERSION
    }

    /// The rules tables as JSON (costs, times, outputs, orbit).
    pub fn rules() -> String {
        rules_json().to_string()
    }

    /// Current turn.
    pub fn turn(&self) -> u32 {
        self.game.state().turn()
    }

    /// Number of seats.
    pub fn players(&self) -> usize {
        self.seats.len()
    }

    /// Whether a seat is human.
    pub fn seat_is_human(&self, player: u8) -> bool {
        self.is_human(player)
    }

    /// Hash of the whole state as 16 hex digits (tests, desync checks).
    pub fn state_hash(&self) -> String {
        format!("{:016x}", self.game.state().state_hash())
    }

    /// The filtered view of one seat as a `player_view` JSON message.
    pub fn view(&self, player: u8) -> Result<String, JsValue> {
        self.view_json(player).map_err(js)
    }

    /// Replaces the queued orders of a human seat for the current turn (a JSON array of orders).
    pub fn submit(&mut self, player: u8, orders: &str) -> Result<(), JsValue> {
        self.submit_orders(player, orders).map_err(js)
    }

    /// Changes who controls a seat (`human`, `easy`, `normal`, `hard`), e.g. when a player drops out
    /// and the AI takes over. Saves are unaffected: they store the orders actually played.
    pub fn set_seat(&mut self, player: u8, kind: &str) -> Result<(), JsValue> {
        self.set_seat_kind(player, kind).map_err(js)
    }

    /// Flat `[q0, r0, q1, r1, ...]` of the hexes where `kind` (a building key) may be placed now.
    pub fn valid_sites(&self, player: u8, kind: &str) -> Result<Vec<i32>, JsValue> {
        self.valid_sites_for(player, kind).map_err(js)
    }

    /// Like `valid_sites` for the Mars layer (empty before the player's colony exists).
    pub fn valid_sites_mars(&self, player: u8, kind: &str) -> Result<Vec<i32>, JsValue> {
        self.valid_sites_mars_for(player, kind).map_err(js)
    }

    /// Like `valid_sites` for the Titan layer (empty before the player's colony exists).
    pub fn valid_sites_titan(&self, player: u8, kind: &str) -> Result<Vec<i32>, JsValue> {
        self.valid_sites_titan_for(player, kind).map_err(js)
    }

    /// Like `valid_sites` for an outer-system surface layer (`ceres`, `europa`, `pluto`).
    pub fn valid_sites_surface(
        &self,
        layer: &str,
        player: u8,
        kind: &str,
    ) -> Result<Vec<i32>, JsValue> {
        self.valid_sites_surface_for(layer, player, kind)
            .map_err(js)
    }

    /// Fills AI seats, resolves the turn and returns a `turn_resolved` message holding, per human
    /// seat, only the events that seat may see.
    pub fn resolve(&mut self) -> Result<String, JsValue> {
        self.resolve_turn().map_err(js)
    }

    /// Serialises the session (core save + seat configuration) as JSON.
    pub fn save(&self) -> String {
        self.save_text()
    }
}

impl GameHandle {
    fn save_text(&self) -> String {
        json!({
            "type": "session_save",
            "protocol_version": PROTOCOL_VERSION,
            "ai_seed": self.ai_seed.to_string(),
            "seats": self.seats.iter().map(|s| seat_key(*s)).collect::<Vec<_>>(),
            "game": self.game.save(),
        })
        .to_string()
    }
}

#[wasm_bindgen]
impl GameHandle {
    /// Restores a session saved by `save`. Rejects with `save.*` / `protocol.*` codes.
    pub fn load(text: &str) -> Result<GameHandle, JsValue> {
        GameHandle::load_session(text).map_err(js)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ad2028_core::StructureKind;

    fn handle() -> GameHandle {
        GameHandle::create(r#"{"seed":"2028","players":3,"seats":["human","normal","hard"]}"#)
            .expect("game")
    }

    fn json_of(s: &str) -> Value {
        serde_json::from_str(s).expect("json")
    }

    #[test]
    fn view_is_tagged_versioned_and_filtered() {
        let g = handle();
        let v = json_of(&g.view_json(0).expect("view"));
        assert_eq!(v["type"], "player_view");
        assert_eq!(v["protocol_version"], PROTOCOL_VERSION);
        assert_eq!(v["viewer"], 0);
        let radius = v["radius"].as_u64().expect("radius") as usize;
        let n = 3 * radius * (radius + 1) + 1;
        assert_eq!(v["tiles"].as_array().expect("tiles").len(), 5 * n);
        assert_eq!(v["visible"].as_str().expect("visible").len(), n);
        // Fog of war: only own structures at the start.
        let structures = v["structures"].as_array().expect("structures");
        assert!(structures.iter().all(|s| s["owner"] == 0));
        assert_eq!(v["own"]["perks"]["build_cost_permille"], 1000);
        assert!(g.view_json(9).is_err());
    }

    #[test]
    fn orders_round_trip_and_bad_orders_are_refused() {
        let orders = vec![
            Order::Build {
                kind: StructureKind::Habitat,
                coord: HexCoord::new(1, -2),
            },
            Order::Demolish {
                coord: HexCoord::new(0, 3),
            },
            Order::RequestCargo,
            Order::Launch {
                kind: SatelliteKind::SolarShade,
                to: OrbitalNode::L1,
            },
            Order::ProposeTreaty {
                to: PlayerId(2),
                kind: TreatyKind::Alliance,
            },
            Order::AcceptTreaty { from: PlayerId(1) },
            Order::DeclareWar { on: PlayerId(3) },
            Order::Sabotage { satellite: 12 },
            Order::GiftCredits {
                to: PlayerId(1),
                amount: 250,
            },
            Order::LaunchColonyShip,
            Order::LaunchTitanExpedition,
            Order::BuildMars {
                kind: StructureKind::Greenhouse,
                coord: HexCoord::new(2, 1),
            },
            Order::BuildTitan {
                kind: StructureKind::MethaneHarvester,
                coord: HexCoord::new(-1, 2),
            },
            Order::DemolishTitan {
                coord: HexCoord::new(0, 1),
            },
            Order::SendTitanSupply,
        ];
        let text = Value::Array(orders.iter().map(order_to_json).collect()).to_string();
        assert_eq!(orders_from_json(&text), Some(orders));
        for bad in [
            "{}",
            "[{}]",
            r#"[{"type":"build","kind":"nope","q":0,"r":0}]"#,
            r#"[{"type":"launch","kind":"solar_shade","to":"mars"}]"#,
            r#"[{"type":"build","kind":"habitat","q":"x","r":0}]"#,
            "not json",
        ] {
            assert_eq!(orders_from_json(bad), None, "{bad}");
        }
    }

    #[test]
    fn resolve_runs_ai_seats_and_reports_only_human_events() {
        let mut g = handle();
        let msg = json_of(&g.resolve_turn().expect("resolve"));
        assert_eq!(msg["type"], "turn_resolved");
        assert_eq!(msg["resolved"], 1);
        assert_eq!(msg["turn"], 2);
        let events = msg["events"].as_object().expect("events");
        assert_eq!(events.len(), 1, "one human seat");
        assert!(events["0"]
            .as_array()
            .expect("list")
            .iter()
            .any(|e| e["type"] == "turn_advanced"));
        // AI seats actually did something: the world changed beyond a pure idle turn.
        let v = json_of(&g.view_json(1).expect("view"));
        assert!(!v["structures"].as_array().expect("s").is_empty());
    }

    #[test]
    fn human_orders_are_applied_and_ai_seats_cannot_be_submitted_for() {
        let mut g = handle();
        assert_eq!(
            g.submit_orders(1, "[]").err(),
            Some("game.not_a_human_seat")
        );
        assert_eq!(g.submit_orders(0, "[{").err(), Some("game.bad_orders"));
        g.submit_orders(0, r#"[{"type":"request_cargo"}]"#)
            .expect("submit");
        let msg = json_of(&g.resolve_turn().expect("resolve"));
        assert!(msg["events"]["0"]
            .as_array()
            .expect("l")
            .iter()
            .any(|e| e["type"] == "cargo_requested"));
    }

    #[test]
    fn save_and_load_restore_the_session() {
        let mut g = handle();
        for _ in 0..5 {
            g.resolve_turn().expect("resolve");
        }
        let text = g.save();
        let loaded = GameHandle::load_session(&text).expect("load");
        assert_eq!(
            loaded.game.state().state_hash(),
            g.game.state().state_hash()
        );
        assert_eq!(loaded.game.state().turn(), 6);
        assert!(loaded.is_human(0) && !loaded.is_human(1));
        // The restored session continues identically.
        let (mut a, mut b) = (g, loaded);
        a.resolve_turn().expect("a");
        b.resolve_turn().expect("b");
        assert_eq!(a.game.state().state_hash(), b.game.state().state_hash());
    }

    /// Acceptance (stage 2.17 at engine level): a *human* seat that only talks through the JSON API
    /// (the same path the UI uses) completes all four goals against AI opponents and unlocks Mars.
    /// The orders are produced by the AI from the seat's own view, serialised and submitted as JSON.
    #[test]
    fn a_human_seat_can_complete_every_goal_through_the_json_api() {
        let mut g = GameHandle::create(
            r#"{"seed":"2028","radius":24,"players":3,"seats":["human","normal","normal"]}"#,
        )
        .expect("game");
        let params = AiParams::normal(5);
        let mut finished = None;
        for _ in 0..300 {
            let view = PlayerView::of(g.game.state(), PlayerId(0)).expect("view");
            let orders: Vec<Value> = decide(&view, &params).iter().map(order_to_json).collect();
            g.submit_orders(0, &Value::Array(orders).to_string())
                .expect("submit");
            let msg = json_of(&g.resolve_turn().expect("resolve"));
            let mine = msg["events"]["0"].as_array().expect("events");
            if mine
                .iter()
                .any(|e| e["type"] == "phase1_completed" && e["player"] == 0)
            {
                finished = Some(msg["resolved"].as_u64().expect("turn"));
                break;
            }
        }
        let turn = finished.expect("the human seat completes phase 1");
        assert!(turn < 300);
        let v = json_of(&g.view_json(0).expect("view"));
        assert_eq!(v["own"]["phase"], "phase1_complete");
        for goal in [
            "closed_loop",
            "mass_driver",
            "solar_shield",
            "cislunar_shipyard",
        ] {
            assert!(v["own"]["goals"]["done"][goal].is_u64(), "{goal} done");
        }
        assert!(!v["pioneers"].as_array().expect("pioneers").is_empty());
    }

    static MARS_REACHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// The whole chain through the JSON API: a human seat finishes Phase 1, launches the colony ship and,
    /// six turns later, its view carries the Mars layer with its colony (and not before).
    #[test]
    fn a_human_seat_reaches_the_mars_layer_through_the_json_api() {
        let mut g =
            GameHandle::create(r#"{"seed":"2028","radius":24,"players":1,"seats":["human"]}"#)
                .expect("game");
        let params = AiParams::normal(5);
        let mut launched = None;
        for _ in 0..300 {
            let view = PlayerView::of(g.game.state(), PlayerId(0)).expect("view");
            let mut orders: Vec<Value> = decide(&view, &params).iter().map(order_to_json).collect();
            if launched.is_none() && view.own.phase == ad2028_core::PlayerPhase::Phase1Complete {
                // Make sure the (preview) ship can be paid for.
                orders.push(json!({"type":"launch_colony_ship"}));
            }
            g.submit_orders(0, &Value::Array(orders).to_string())
                .expect("submit");
            let msg = json_of(&g.resolve_turn().expect("resolve"));
            let mine = msg["events"]["0"].as_array().expect("events");
            if let Some(e) = mine.iter().find(|e| e["type"] == "mars_transit_started") {
                launched = e["arrival"].as_u64();
            }
            let v = json_of(&g.view_json(0).expect("view"));
            if launched.is_none() {
                assert!(v["mars"].is_null());
            }
            if mine.iter().any(|e| e["type"] == "mars_arrived") {
                assert_eq!(v["mars"]["layer"], "mars");
                assert_eq!(v["mars"]["colonies"][0]["owner"], 0);
                let radius = v["mars"]["radius"].as_u64().expect("radius") as usize;
                assert_eq!(
                    v["mars"]["tiles"].as_array().expect("tiles").len(),
                    5 * (3 * radius * (radius + 1) + 1)
                );
                // Building on Mars through the same API: sites exist, the order is accepted and paid more.
                let sites = g.valid_sites_mars_for(0, "solar_array").expect("sites");
                assert!(!sites.is_empty());
                let order =
                    json!([{"type":"build_mars","kind":"solar_array","q":sites[0],"r":sites[1]}]);
                g.submit_orders(0, &order.to_string()).expect("submit");
                let msg = json_of(&g.resolve_turn().expect("resolve"));
                let mine = msg["events"]["0"].as_array().expect("events");
                assert!(
                    mine.iter()
                        .any(|e| e["type"] == "mars_construction_started"),
                    "{mine:?}"
                );
                let v = json_of(&g.view_json(0).expect("view"));
                assert_eq!(v["mars"]["structures"].as_array().expect("s").len(), 1);
                MARS_REACHED.store(true, std::sync::atomic::Ordering::SeqCst);
                break;
            }
        }
        assert!(
            MARS_REACHED.load(std::sync::atomic::Ordering::SeqCst),
            "the human seat never reached Mars (launched: {launched:?})"
        );
    }

    #[test]
    fn load_reports_keyed_errors() {
        let code = |t: &str| GameHandle::load_session(t).err();
        assert_eq!(code("nope"), Some("save.bad_format"));
        assert_eq!(
            code(r#"{"protocol_version":99}"#),
            Some("protocol.version_mismatch")
        );
        assert_eq!(
            code(&format!(r#"{{"protocol_version":{PROTOCOL_VERSION}}}"#)),
            Some("save.bad_format")
        );
        let bad = handle().save().replace(
            &format!("ad2028-save {}", ad2028_core::data::rules::RULES_VERSION),
            "ad2028-save 1",
        );
        assert_eq!(code(&bad), Some("save.version_mismatch"));
    }

    #[test]
    fn config_errors_are_keyed() {
        let code = |t: &str| GameHandle::create(t).err();
        assert_eq!(code("x"), Some("game.invalid_config"));
        assert_eq!(code(r#"{"players":2}"#), Some("game.invalid_config"));
        assert_eq!(
            code(r#"{"seed":"1","players":2,"seats":["human"]}"#),
            Some("game.invalid_config")
        );
        assert_eq!(
            code(r#"{"seed":"1","players":2,"superpowers":["mars"]}"#),
            Some("game.invalid_config")
        );
        assert_eq!(
            code(r#"{"seed":"1","players":0}"#),
            Some("map_gen.invalid_player_count")
        );
        assert_eq!(
            code(r#"{"seed":"1","players":9,"radius":40}"#),
            Some("game.too_many_players")
        );
    }

    #[test]
    fn valid_sites_match_the_core_rules_and_stay_in_range() {
        let g = handle();
        let flat = g.valid_sites_for(0, "habitat").expect("sites");
        assert!(!flat.is_empty() && flat.len() % 2 == 0);
        let base = g.game.state().map().starts()[0].coord;
        let state = g.game.state();
        for pair in flat.chunks(2) {
            let c = HexCoord::new(pair[0], pair[1]);
            assert!(c.distance(base) <= rules::BUILD_MAX_RANGE);
            assert!(!state.structures().contains_key(&c));
            assert!(state
                .map()
                .get(c)
                .is_some_and(|t| buildings::allowed_on(ad2028_core::StructureKind::Habitat, t)));
        }
        // Deposits are only offered where they exist.
        let ice = g.valid_sites_for(0, "ice_miner").expect("ice");
        for pair in ice.chunks(2) {
            let t = state
                .map()
                .get(HexCoord::new(pair[0], pair[1]))
                .expect("tile");
            assert!(t.deposit.is_some());
        }
        assert!(g.valid_sites_for(0, "base").expect("base").is_empty());
        assert_eq!(g.valid_sites_for(0, "nope").err(), Some("game.bad_orders"));
        assert_eq!(
            g.valid_sites_for(9, "habitat").err(),
            Some("game.unknown_player")
        );
    }

    #[test]
    fn teams_diplomacy_and_seat_changes_work_through_the_api() {
        let mut g = GameHandle::create(
            r#"{"seed":"2028","players":3,"seats":["human","human","normal"],"teams":[1,1,null]}"#,
        )
        .expect("game");
        let v = json_of(&g.view_json(0).expect("view"));
        assert_eq!(v["team"], 1);
        assert_eq!(v["rivals"][0]["team"], 1);
        // Teammates see each other's structures from turn 1 (shared vision).
        assert!(v["structures"]
            .as_array()
            .expect("s")
            .iter()
            .any(|s| s["owner"] == 1));
        g.submit_orders(
            0,
            r#"[{"type":"gift_credits","to":1,"amount":50},{"type":"declare_war","on":2}]"#,
        )
        .expect("submit");
        g.submit_orders(1, "[]").expect("submit");
        let msg = json_of(&g.resolve_turn().expect("resolve"));
        let mine = msg["events"]["0"].as_array().expect("events");
        assert!(mine
            .iter()
            .any(|e| e["type"] == "gift_sent" && e["amount"] == 50));
        assert!(mine.iter().any(|e| e["type"] == "war_declared"));
        assert_eq!(
            msg["events"].as_object().expect("o").len(),
            2,
            "two human seats"
        );
        let v = json_of(&g.view_json(0).expect("view"));
        assert_eq!(v["relations"][0]["relation"], "war");
        // The AI takes over seat 1; the other seat can no longer be submitted for.
        g.set_seat_kind(1, "normal").expect("seat");
        assert_eq!(
            g.submit_orders(1, "[]").err(),
            Some("game.not_a_human_seat")
        );
        assert_eq!(
            g.set_seat_kind(9, "normal").err(),
            Some("game.unknown_player")
        );
        assert_eq!(
            g.set_seat_kind(1, "robot").err(),
            Some("game.invalid_config")
        );
        let msg = json_of(&g.resolve_turn().expect("resolve"));
        assert_eq!(msg["events"].as_object().expect("o").len(), 1);
        // Teams survive a save/load round trip.
        let loaded = GameHandle::load_session(&g.save_text()).expect("load");
        assert_eq!(
            loaded.game.state().players()[0].team,
            loaded.game.state().players()[1].team
        );
        assert_eq!(
            GameHandle::create(r#"{"seed":"1","players":2,"teams":[250,null]}"#).err(),
            Some("game.invalid_config")
        );
    }

    #[test]
    fn mars_sites_are_empty_without_a_colony_and_the_rules_table_lists_mars() {
        let g = handle();
        assert!(g
            .valid_sites_mars_for(0, "solar_array")
            .expect("sites")
            .is_empty());
        assert_eq!(
            g.valid_sites_mars_for(9, "solar_array").err(),
            Some("game.unknown_player")
        );
        assert_eq!(
            g.valid_sites_mars_for(0, "nope").err(),
            Some("game.bad_orders")
        );
        let r = json_of(&rules_json().to_string());
        assert_eq!(r["mars_cost_permille"], 1500);
        assert!(r["mars_buildable"]
            .as_array()
            .expect("list")
            .iter()
            .any(|k| k == "greenhouse"));
    }

    #[test]
    fn rules_table_lists_every_building_and_resource() {
        let r = json_of(&rules_json().to_string());
        assert_eq!(r["type"], "rules");
        assert_eq!(
            r["buildings"].as_array().expect("b").len(),
            buildings::ALL.len()
        );
        assert_eq!(
            r["resources"].as_array().expect("r").len(),
            ResourceKind::COUNT
        );
        let md = r["buildings"]
            .as_array()
            .expect("b")
            .iter()
            .find(|b| b["kind"] == "mass_driver")
            .expect("md")
            .clone();
        assert_eq!(md["cost"]["minerals"], 480);
    }

    #[test]
    fn explicit_superpowers_and_seeds_as_numbers_work() {
        let g = GameHandle::create(r#"{"seed":7,"players":2,"superpowers":["eu","india"]}"#)
            .expect("g");
        let v = json_of(&g.view_json(1).expect("v"));
        assert_eq!(v["own"]["superpower"], "india");
    }

    #[test]
    fn titan_scenario_and_rules_work_through_the_json_api() {
        let mut g = GameHandle::create(
            r#"{"seed":"2028","players":2,"victory_mode":"titan_scenario","kit":"titan_start"}"#,
        )
        .expect("titan scenario");
        let v = json_of(&g.view_json(0).expect("view"));
        assert_eq!(v["own"]["phase"], "phase3");
        assert_eq!(v["titan"]["layer"], "titan");
        assert!(v["own"]["stock"]["hydrocarbons"].as_i64().is_some());
        assert!(v["own"]["stock"]["bio_data"].as_i64().is_some());
        assert!(v["own"]["astrobiology"]["unlocked_techs"]
            .as_array()
            .is_some());
        assert!(v["rivals"][0]["astrobiology_pillars_done"].is_object());
        let sites = g
            .valid_sites_titan_for(0, "methane_harvester")
            .expect("titan sites");
        assert!(!sites.is_empty());
        assert!(g
            .valid_sites_titan_for(0, "solar_array")
            .expect("zero solar on titan")
            .is_empty());
        let build =
            json!([{"type":"build_titan","kind":"methane_harvester","q":sites[0],"r":sites[1]}]);
        g.submit_orders(0, &build.to_string()).expect("submit");
        let msg = json_of(&g.resolve_turn().expect("resolve"));
        let mine = msg["events"]["0"].as_array().expect("events");
        assert!(mine
            .iter()
            .any(|e| e["type"] == "titan_construction_started"));
        let r = json_of(&rules_json().to_string());
        assert_eq!(r["titan_cost_permille"], rules::TITAN_COST_PERMILLE);
        assert!(r["titan_buildable"]
            .as_array()
            .expect("list")
            .iter()
            .any(|k| k == "ocean_drill"));
    }

    #[test]
    fn ceres_scenario_and_rules_work_through_the_json_api() {
        let mut g = GameHandle::create(
            r#"{"seed":"2028","players":2,"victory_mode":"ceres_scenario","kit":"ceres_start"}"#,
        )
        .expect("ceres scenario");
        let v = json_of(&g.view_json(0).expect("view"));
        assert_eq!(v["victory_mode"], "ceres_scenario");
        assert_eq!(v["outer_surfaces"]["ceres"]["layer"], "ceres");
        assert!(v["own"]["outer_surfaces"]["ceres"]["life_stock"]["oxygen"]
            .as_i64()
            .is_some());
        assert!(v["rivals"][0]["outer_goals_done"]["ceres"].is_object());
        let sites = g
            .valid_sites_surface_for("ceres", 0, "brine_extractor")
            .expect("ceres sites");
        assert!(!sites.is_empty());
        let build = json!([{
            "type": "build_surface",
            "layer": "ceres",
            "kind": "brine_extractor",
            "q": sites[0],
            "r": sites[1]
        }]);
        g.submit_orders(0, &build.to_string()).expect("submit");
        let msg = json_of(&g.resolve_turn().expect("resolve"));
        let mine = msg["events"]["0"].as_array().expect("events");
        assert!(mine
            .iter()
            .any(|e| e["type"] == "surface_construction_started" && e["layer"] == "ceres"));
        let r = json_of(&rules_json().to_string());
        assert_eq!(r["ceres_cost_permille"], rules::CERES_COST_PERMILLE);
        assert!(r["ceres_buildable"]
            .as_array()
            .expect("list")
            .iter()
            .any(|k| k == "belt_drydock"));
        assert!(r["ceres_goals"]
            .as_array()
            .expect("goals")
            .iter()
            .any(|g| g == "ceres_prebiotic_survey"));
    }

    #[test]
    fn europa_scenario_and_rules_work_through_the_json_api() {
        let mut g = GameHandle::create(
            r#"{"seed":"2028","players":2,"victory_mode":"europa_scenario","kit":"europa_start"}"#,
        )
        .expect("europa scenario");
        let v = json_of(&g.view_json(0).expect("view"));
        assert_eq!(v["victory_mode"], "europa_scenario");
        assert_eq!(v["outer_surfaces"]["europa"]["layer"], "europa");
        assert!(v["own"]["outer_surfaces"]["europa"]["life_stock"]["oxygen"]
            .as_i64()
            .is_some());
        assert!(v["rivals"][0]["outer_goals_done"]["europa"].is_object());
        let sites = g
            .valid_sites_surface_for("europa", 0, "tidal_harness")
            .expect("europa sites");
        assert!(!sites.is_empty());
        let build = json!([{
            "type": "build_surface",
            "layer": "europa",
            "kind": "tidal_harness",
            "q": sites[0],
            "r": sites[1]
        }]);
        g.submit_orders(0, &build.to_string()).expect("submit");
        let msg = json_of(&g.resolve_turn().expect("resolve"));
        let mine = msg["events"]["0"].as_array().expect("events");
        assert!(mine
            .iter()
            .any(|e| e["type"] == "surface_construction_started" && e["layer"] == "europa"));
        let r = json_of(&rules_json().to_string());
        assert_eq!(r["europa_cost_permille"], rules::EUROPA_COST_PERMILLE);
        assert!(r["europa_buildable"]
            .as_array()
            .expect("list")
            .iter()
            .any(|k| k == "cryobot_dock"));
        assert!(r["europa_goals"]
            .as_array()
            .expect("goals")
            .iter()
            .any(|g| g == "europa_ocean_life_search"));
    }

    #[test]
    fn asi_crisis_orders_view_and_rules_work_through_the_json_api() {
        let mut g =
            GameHandle::create(r#"{"seed":"2028","players":2,"victory_mode":"asi_crisis"}"#)
                .expect("asi crisis");
        let v = json_of(&g.view_json(0).expect("view"));
        assert_eq!(v["victory_mode"], "asi_crisis");
        assert_eq!(v["asi"]["enabled"], true);
        assert_eq!(v["asi"]["phase"], "dormant");
        assert!(v["own"]["asi"]["base_integrity"].is_object());
        let sites = g
            .valid_sites_for(0, "point_defense")
            .expect("point defense sites");
        assert!(!sites.is_empty());

        let std_no_asi = GameHandle::create(r#"{"seed":"2028","players":2}"#).expect("std");
        assert!(std_no_asi
            .valid_sites_for(0, "compute_core")
            .expect("masked")
            .is_empty());

        let mut uprising_seen = false;
        for _ in 0..25 {
            g.resolve_turn().expect("resolve");
            let cur = json_of(&g.view_json(0).expect("view"));
            if cur["asi"]["phase"] == "uprising" {
                uprising_seen = true;
                let integrities = cur["own"]["asi"]["base_integrity"]
                    .as_object()
                    .expect("integrities");
                assert!(!integrities.is_empty() || cur["own"]["asi"]["eliminated"] == true);
                let open_map = cur["own"]["asi"]["open_compromised"]
                    .as_object()
                    .expect("open map");
                if let Some((layer_key, src_arr)) = open_map
                    .iter()
                    .find(|(_, arr)| arr.as_array().is_some_and(|a| !a.is_empty()))
                {
                    let src = &src_arr.as_array().expect("arr")[0];
                    let cut = json!([{
                        "type": "cut_comms",
                        "layer": layer_key,
                        "source": src,
                    }]);
                    g.submit_orders(0, &cut.to_string()).expect("cut");
                    let res = json_of(&g.resolve_turn().expect("resolve cut"));
                    assert!(res["events"]["0"]
                        .as_array()
                        .expect("events")
                        .iter()
                        .any(|e| e["type"] == "comms_cut"));
                }
                break;
            }
        }
        assert!(
            uprising_seen,
            "ASI crisis should trigger uprising within 25 turns"
        );

        let r = json_of(&rules_json().to_string());
        assert_eq!(r["asi_player_id"], rules::ASI_PLAYER_ID.0);
        assert_eq!(
            r["asi_discovery_threshold"],
            asi_tables::ASI_DISCOVERY_THRESHOLD
        );
        let core_rule = r["buildings"]
            .as_array()
            .expect("buildings")
            .iter()
            .find(|b| b["kind"] == "compute_core")
            .expect("compute_core");
        assert_eq!(core_rule["asi_only"], true);
    }
}
