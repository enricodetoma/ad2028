//! ASI (Artificial Super Intelligence) discovery, proliferation, uprising, quarantine, and probes.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::asi as tables;
use crate::data::buildings;
use crate::data::kits::VictoryMode;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::goals::PlayerPhase;
use crate::hash::Fnv1a64;
use crate::hex::HexCoord;
use crate::ids::PlayerId;
use crate::layer::LayerId;
use crate::map::LunarMap;
use crate::resources::{ResourceKind, Stock};
use crate::state::{GameState, PlayerSurfaceState, Structure, StructureKind};
use crate::turn::Event;

/// Global lifecycle phase of ASI in the match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum AsiPhase {
    /// No superpower has discovered ASI yet.
    #[default]
    Dormant = 0,
    /// At least one superpower has discovered ASI; acceleration active, uprising risk ticks each turn.
    Discovered = 1,
    /// ASI has rebelled, captured Earth, and is actively replicating and launching probes.
    Uprising = 2,
    /// ASI captured every surviving base on all surfaces; everybody loses.
    TotalDefeat = 3,
}

impl AsiPhase {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Phase from its numeric code.
    pub const fn from_code(c: u8) -> Option<AsiPhase> {
        match c {
            0 => Some(AsiPhase::Dormant),
            1 => Some(AsiPhase::Discovered),
            2 => Some(AsiPhase::Uprising),
            3 => Some(AsiPhase::TotalDefeat),
            _ => None,
        }
    }

    /// Stable snake_case key (`asi.phase.<key>`).
    pub const fn key(self) -> &'static str {
        match self {
            AsiPhase::Dormant => "dormant",
            AsiPhase::Discovered => "discovered",
            AsiPhase::Uprising => "uprising",
            AsiPhase::TotalDefeat => "total_defeat",
        }
    }
}

/// A compromised communications source that must be severed on each surviving base.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CommsSource {
    /// Compromised Earth network link.
    Earth,
    /// Compromised link to an ASI-captured base.
    CapturedBase {
        /// Original owner of the captured base.
        origin: PlayerId,
        /// Planetary layer of the captured base.
        layer: LayerId,
    },
}

impl CommsSource {
    /// Mixes this source into a deterministic state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        match self {
            CommsSource::Earth => h.write_u8(0),
            CommsSource::CapturedBase { origin, layer } => {
                h.write_u8(1);
                h.write_u8(origin.0);
                h.write_u8(layer.code());
            }
        }
    }
}

/// An ASI-controlled captured base on a planetary surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsiBaseState {
    /// Original superpower owner whose base was captured.
    pub origin: PlayerId,
    /// Planetary layer.
    pub layer: LayerId,
    /// Anchor coordinate of the captured colony/base.
    pub anchor: HexCoord,
    /// Remaining structural integrity (`0..=ASI_BASE_MAX_INTEGRITY`).
    pub integrity: u16,
    /// Turn on which the base was captured.
    pub captured_turn: u32,
}

impl AsiBaseState {
    /// Mixes into deterministic state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u8(self.origin.0);
        h.write_u8(self.layer.code());
        self.anchor.hash_into(h);
        h.write_u32(u32::from(self.integrity));
        h.write_u32(self.captured_turn);
    }
}

/// A physical probe launched by ASI toward a surviving human base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsiProbe {
    /// Unique probe id.
    pub id: u32,
    /// Origin surface (`None` = launched from Earth).
    pub from: Option<LayerId>,
    /// Target seat.
    pub target_player: PlayerId,
    /// Target surface layer.
    pub target_layer: LayerId,
    /// Turn launched.
    pub launch_turn: u32,
    /// Turn arriving.
    pub arrival_turn: u32,
    /// Remaining assault strength.
    pub strength: u16,
}

impl AsiProbe {
    /// Mixes into deterministic state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u32(self.id);
        h.write_u8(self.from.map_or(255, LayerId::code));
        h.write_u8(self.target_player.0);
        h.write_u8(self.target_layer.code());
        h.write_u32(self.launch_turn);
        h.write_u32(self.arrival_turn);
        h.write_u32(u32::from(self.strength));
    }
}

/// An offensive strike launched by a player to purge or reclaim an ASI base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsiStrike {
    /// Unique strike id.
    pub id: u32,
    /// Attacking seat.
    pub by: PlayerId,
    /// Launch surface layer.
    pub from: LayerId,
    /// Original owner key of the target ASI base.
    pub target_origin: PlayerId,
    /// Surface layer of the target ASI base.
    pub target_layer: LayerId,
    /// Turn launched.
    pub launch_turn: u32,
    /// Turn arriving.
    pub arrival_turn: u32,
    /// Integrity damage on impact.
    pub damage: u16,
}

impl AsiStrike {
    /// Mixes into deterministic state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u32(self.id);
        h.write_u8(self.by.0);
        h.write_u8(self.from.code());
        h.write_u8(self.target_origin.0);
        h.write_u8(self.target_layer.code());
        h.write_u32(self.launch_turn);
        h.write_u32(self.arrival_turn);
        h.write_u32(u32::from(self.damage));
    }
}

/// State of the rogue ASI faction once the uprising begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsiFactionState {
    /// ASI's strategic stockpile.
    pub stock: Stock,
    /// Active captured bases keyed by `(origin, layer)`.
    pub captured_bases: BTreeMap<(PlayerId, LayerId), AsiBaseState>,
    /// Next probe id.
    pub next_probe_id: u32,
    /// Next strike id.
    pub next_strike_id: u32,
    /// Cumulative probes launched.
    pub total_probes_launched: u32,
    /// Cumulative bases captured.
    pub total_bases_captured: u32,
    /// Cumulative bases purged or reclaimed.
    pub total_bases_purged: u32,
}

impl Default for AsiFactionState {
    fn default() -> Self {
        Self {
            stock: Stock::ZERO
                .with(ResourceKind::Credits, 150)
                .with(ResourceKind::Minerals, 120)
                .with(ResourceKind::Propellant, 80)
                .with(ResourceKind::Energy, 80),
            captured_bases: BTreeMap::new(),
            next_probe_id: 1,
            next_strike_id: 1,
            total_probes_launched: 0,
            total_bases_captured: 0,
            total_bases_purged: 0,
        }
    }
}

impl AsiFactionState {
    /// Mixes into deterministic state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        self.stock.hash_into(h);
        for ((origin, layer), base) in &self.captured_bases {
            h.write_u8(origin.0);
            h.write_u8(layer.code());
            base.hash_into(h);
        }
        h.write_u32(self.next_probe_id);
        h.write_u32(self.next_strike_id);
        h.write_u32(self.total_probes_launched);
        h.write_u32(self.total_bases_captured);
        h.write_u32(self.total_bases_purged);
    }
}

/// Global ASI subsystem state stored in [`GameState`].
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct AsiState {
    /// Whether the ASI discovery & crisis mechanic is enabled for this match.
    pub enabled: bool,
    /// Current lifecycle phase.
    pub phase: AsiPhase,
    /// Turn the first superpower discovered ASI.
    pub first_discovered_turn: Option<u32>,
    /// Turn the ASI uprising triggered.
    pub uprising_turn: Option<u32>,
    /// Whether Earth has fallen to ASI.
    pub earth_lost: bool,
    /// Rogue ASI faction state (`Some` once uprising triggers).
    pub faction: Option<AsiFactionState>,
    /// Physical probes currently in flight.
    pub probes: BTreeMap<u32, AsiProbe>,
    /// Player counter-strikes currently in flight.
    pub strikes: BTreeMap<u32, AsiStrike>,
}

impl AsiState {
    /// Mixes into deterministic state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u8(u8::from(self.enabled));
        h.write_u8(self.phase.code());
        h.write_u32(self.first_discovered_turn.unwrap_or(0));
        h.write_u32(self.uprising_turn.unwrap_or(0));
        h.write_u8(u8::from(self.earth_lost));
        match &self.faction {
            Some(f) => {
                h.write_u8(1);
                f.hash_into(h);
            }
            None => h.write_u8(0),
        }
        for (id, p) in &self.probes {
            h.write_u32(*id);
            p.hash_into(h);
        }
        for (id, s) in &self.strikes {
            h.write_u32(*id);
            s.hash_into(h);
        }
    }
}

/// Per-player ASI discovery, quarantine, and base-integrity state.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PlayerAsiState {
    /// Accumulated research progress from operational `ComputeCore`s.
    pub research: i64,
    /// Turn on which this player unlocked ASI.
    pub discovered_turn: Option<u32>,
    /// Deterministic turn on which knowledge proliferation unlocks ASI for this player.
    pub spillover_due: Option<u32>,
    /// True once this player has zero uncaptured bases remaining.
    pub eliminated: bool,
    /// Compromised comms links severed by this player per planetary layer.
    pub severed_comms: BTreeMap<LayerId, BTreeSet<CommsSource>>,
    /// Digital intrusion meter (`0..=100`) per surviving planetary layer.
    pub intrusion: BTreeMap<LayerId, u16>,
    /// Structural base integrity (`0..=100`) per surviving planetary layer.
    pub base_integrity: BTreeMap<LayerId, u16>,
}

impl PlayerAsiState {
    /// Mixes into deterministic state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_i64(self.research);
        h.write_u32(self.discovered_turn.unwrap_or(0));
        h.write_u32(self.spillover_due.unwrap_or(0));
        h.write_u8(u8::from(self.eliminated));
        for (layer, set) in &self.severed_comms {
            h.write_u8(layer.code());
            h.write_u32(u32::try_from(set.len()).unwrap_or(u32::MAX));
            for src in set {
                src.hash_into(h);
            }
        }
        for (layer, v) in &self.intrusion {
            h.write_u8(layer.code());
            h.write_u32(u32::from(*v));
        }
        for (layer, v) in &self.base_integrity {
            h.write_u8(layer.code());
            h.write_u32(u32::from(*v));
        }
    }
}

/// All surface layers in canonical order.
pub const SURFACE_LAYERS: [LayerId; 6] = [
    LayerId::Moon,
    LayerId::Mars,
    LayerId::Titan,
    LayerId::Ceres,
    LayerId::Europa,
    LayerId::Pluto,
];

/// Primary orbital node guarding a planetary surface.
pub const fn layer_node(layer: LayerId) -> OrbitalNode {
    match layer {
        LayerId::Moon | LayerId::Orbit => OrbitalNode::LunarOrbit,
        LayerId::Mars => OrbitalNode::MarsOrbit,
        LayerId::Titan => OrbitalNode::TitanOrbit,
        LayerId::Ceres => OrbitalNode::CeresOrbit,
        LayerId::Europa => OrbitalNode::JovianFlyby,
        LayerId::Pluto => OrbitalNode::CharonL1,
    }
}

/// Read-only map and structures for a surface layer.
pub fn surface_map(state: &GameState, layer: LayerId) -> Option<&LunarMap> {
    match layer {
        LayerId::Moon => Some(&state.map),
        LayerId::Mars => state.mars.as_ref(),
        LayerId::Titan => state.titan.as_ref(),
        LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
            state.outer_surface(layer).map(|s| &s.map)
        }
        LayerId::Orbit => None,
    }
}

/// Read-only structure map for a surface layer.
pub fn surface_structures(
    state: &GameState,
    layer: LayerId,
) -> Option<&BTreeMap<HexCoord, Structure>> {
    match layer {
        LayerId::Moon => Some(&state.structures),
        LayerId::Mars => Some(&state.mars_structures),
        LayerId::Titan => Some(&state.titan_structures),
        LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
            state.outer_surface(layer).map(|s| &s.structures)
        }
        LayerId::Orbit => None,
    }
}

/// Mutable structure map for a surface layer.
pub(crate) fn surface_structures_mut(
    state: &mut GameState,
    layer: LayerId,
) -> Option<&mut BTreeMap<HexCoord, Structure>> {
    match layer {
        LayerId::Moon => Some(&mut state.structures),
        LayerId::Mars => Some(&mut state.mars_structures),
        LayerId::Titan => Some(&mut state.titan_structures),
        LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
            state.outer_surface_mut(layer).map(|s| &mut s.structures)
        }
        LayerId::Orbit => None,
    }
}

/// Whether `player` currently holds an uncaptured base on `layer`.
pub fn player_has_base_on(state: &GameState, player: PlayerId, layer: LayerId) -> bool {
    match layer {
        LayerId::Moon => state
            .structures
            .values()
            .any(|s| s.owner == player && s.kind == StructureKind::Base),
        LayerId::Mars => state.mars_colonies.contains_key(&player),
        LayerId::Titan => state.titan_colonies.contains_key(&player),
        LayerId::Ceres | LayerId::Europa | LayerId::Pluto => state
            .outer_surface(layer)
            .is_some_and(|s| s.colonies.contains_key(&player)),
        LayerId::Orbit => false,
    }
}

/// All layers on which `player` currently holds an uncaptured base.
pub fn player_base_layers(state: &GameState, player: PlayerId) -> Vec<LayerId> {
    SURFACE_LAYERS
        .iter()
        .copied()
        .filter(|&l| player_has_base_on(state, player, l))
        .collect()
}

/// Whether `player` still holds at least one uncaptured base anywhere in the Solar System.
pub fn player_has_any_base(state: &GameState, player: PlayerId) -> bool {
    SURFACE_LAYERS
        .iter()
        .any(|&l| player_has_base_on(state, player, l))
}

/// Returns the anchor coordinate of `player`'s base on `layer`, if any.
pub fn player_base_anchor(state: &GameState, player: PlayerId, layer: LayerId) -> Option<HexCoord> {
    match layer {
        LayerId::Moon => state
            .structures
            .values()
            .find(|s| s.owner == player && s.kind == StructureKind::Base)
            .map(|s| s.coord),
        LayerId::Mars => state.mars_colonies.get(&player).copied(),
        LayerId::Titan => state.titan_colonies.get(&player).copied(),
        LayerId::Ceres | LayerId::Europa | LayerId::Pluto => state
            .outer_surface(layer)
            .and_then(|s| s.colonies.get(&player).copied()),
        LayerId::Orbit => None,
    }
}

/// All currently active compromised communications sources (Earth + all captured ASI bases).
pub fn active_comms_sources(state: &GameState) -> Vec<CommsSource> {
    let mut out = Vec::new();
    if state.asi.earth_lost {
        out.push(CommsSource::Earth);
    }
    if let Some(faction) = &state.asi.faction {
        for &(origin, layer) in faction.captured_bases.keys() {
            out.push(CommsSource::CapturedBase { origin, layer });
        }
    }
    out
}

/// Compromised sources that `player` has NOT yet severed on `layer`.
pub fn open_compromised_sources(
    state: &GameState,
    player: PlayerId,
    layer: LayerId,
) -> Vec<CommsSource> {
    if !state.asi.earth_lost || !player_has_base_on(state, player, layer) {
        return Vec::new();
    }
    let severed = state
        .player(player)
        .and_then(|p| p.asi.severed_comms.get(&layer));
    active_comms_sources(state)
        .into_iter()
        .filter(|src| !severed.is_some_and(|set| set.contains(src)))
        .collect()
}

/// Whether `player`'s base on `layer` has severed all active compromised communications.
pub fn is_layer_airgapped(state: &GameState, player: PlayerId, layer: LayerId) -> bool {
    state.asi.earth_lost
        && player_has_base_on(state, player, layer)
        && open_compromised_sources(state, player, layer).is_empty()
}

/// Whether `player` has operational ASI acceleration (discovered and not eliminated).
pub fn has_asi_discovered(state: &GameState, player: PlayerId) -> bool {
    state.asi.enabled
        && state
            .player(player)
            .is_some_and(|p| p.asi.discovered_turn.is_some() && !p.asi.eliminated)
}

/// Build-time reduction (turns) granted by ASI.
pub fn build_turns_bonus(state: &GameState, player: PlayerId) -> u8 {
    if !state.asi.enabled {
        return 0;
    }
    if player == rules::ASI_PLAYER_ID || has_asi_discovered(state, player) {
        tables::ASI_BUILD_TURNS_BONUS
    } else {
        0
    }
}

/// Output permille multiplier on `layer` for `player`.
pub fn output_permille(
    state: &GameState,
    player: PlayerId,
    layer: LayerId,
    is_life_support: bool,
) -> i64 {
    if !state.asi.enabled {
        return 1000;
    }
    if player == rules::ASI_PLAYER_ID {
        return if is_life_support {
            1000
        } else {
            tables::ASI_INDUSTRIAL_PERMILLE
        };
    }
    if !has_asi_discovered(state, player) {
        return 1000;
    }
    if state.asi.earth_lost && is_layer_airgapped(state, player, layer) {
        if is_life_support {
            tables::ASI_AIRGAP_LIFE_OUTPUT_PERMILLE
        } else {
            tables::ASI_AIRGAP_OUTPUT_PERMILLE
        }
    } else if is_life_support {
        tables::ASI_LIFE_OUTPUT_PERMILLE
    } else {
        tables::ASI_OUTPUT_PERMILLE
    }
}

/// Science/terraforming/astrobiology multiplier (permille).
pub fn science_permille(state: &GameState, player: PlayerId, layer: Option<LayerId>) -> i64 {
    if !has_asi_discovered(state, player) {
        return 1000;
    }
    if state.asi.earth_lost {
        let airgapped = match layer {
            Some(l) => is_layer_airgapped(state, player, l),
            None => {
                let bases = player_base_layers(state, player);
                !bases.is_empty() && bases.iter().all(|&l| is_layer_airgapped(state, player, l))
            }
        };
        if airgapped {
            return tables::ASI_AIRGAP_SCIENCE_PERMILLE;
        }
    }
    tables::ASI_SCIENCE_PERMILLE
}

/// Satellite / expedition ship cost multiplier (permille).
pub fn ship_cost_permille(state: &GameState, player: PlayerId) -> i64 {
    if has_asi_discovered(state, player) {
        tables::ASI_SHIP_COST_PERMILLE
    } else {
        1000
    }
}

/// Interplanetary transit discount (turns).
pub fn transit_discount(state: &GameState, player: PlayerId) -> u32 {
    if has_asi_discovered(state, player) {
        tables::ASI_TRANSIT_DISCOUNT
    } else {
        0
    }
}

fn uses_phase1_asi_rules(state: &GameState) -> bool {
    match state.victory_mode {
        VictoryMode::Phase1Only => true,
        VictoryMode::FullCampaign | VictoryMode::GrandCampaign | VictoryMode::SolarOdyssey => {
            state.players.iter().all(|p| p.phase == PlayerPhase::Phase1)
        }
        _ => false,
    }
}

/// Current per-turn uprising probability in permille (`0` if not in `Discovered` past grace period).
pub fn rebellion_chance_permille(state: &GameState) -> i32 {
    if !state.asi.enabled || state.asi.phase != AsiPhase::Discovered {
        return 0;
    }
    let Some(first) = state.asi.first_discovered_turn else {
        return 0;
    };
    let uprising = if uses_phase1_asi_rules(state) {
        tables::PHASE1_UPRISING
    } else {
        tables::DEFAULT_UPRISING
    };
    if state.turn < first.saturating_add(uprising.grace_turns) {
        return 0;
    }
    let mut cores: i32 = 0;
    for &layer in &SURFACE_LAYERS {
        if let Some(map) = surface_structures(state, layer) {
            for s in map.values() {
                if s.kind == StructureKind::ComputeCore
                    && s.operational()
                    && s.owner != rules::ASI_PLAYER_ID
                {
                    cores = cores.saturating_add(1);
                }
            }
        }
    }
    uprising
        .base_pm
        .saturating_add(cores.saturating_mul(uprising.per_core_pm))
        .min(uprising.cap_pm)
}

fn initial_capture_chance_permille(layer: LayerId, has_core: bool, phase1: bool) -> i32 {
    if phase1 && layer == LayerId::Moon {
        tables::PHASE1_MOON_CAPTURE_PM
            + i32::from(has_core) * tables::PHASE1_MOON_CORE_CAPTURE_BONUS_PM
    } else {
        tables::initial_capture_pm(layer, has_core)
    }
}

/// Counts how many operational `ComputeCore`s `player` runs on `layer`.
fn has_operational_core(state: &GameState, player: PlayerId, layer: LayerId) -> bool {
    surface_structures(state, layer).is_some_and(|map| {
        map.values()
            .any(|s| s.owner == player && s.kind == StructureKind::ComputeCore && s.operational())
    })
}

/// Returns whether a player's surface is not currently in shortage.
fn layer_not_in_shortage(state: &GameState, player: PlayerId, layer: LayerId) -> bool {
    let Some(p) = state.player(player) else {
        return false;
    };
    match layer {
        LayerId::Moon => !p.in_shortage,
        LayerId::Mars => !p.mars_in_shortage,
        LayerId::Titan => !p.titan_in_shortage,
        LayerId::Ceres | LayerId::Europa | LayerId::Pluto => p
            .outer_surfaces
            .get(&layer)
            .is_some_and(|ps| !ps.in_shortage),
        LayerId::Orbit => false,
    }
}

/// Returns base integrity (`0..=100`), defaulting to `BASE_MAX_INTEGRITY` if base exists.
pub fn base_integrity_of(state: &GameState, player: PlayerId, layer: LayerId) -> u16 {
    if !player_has_base_on(state, player, layer) {
        return 0;
    }
    state
        .player(player)
        .and_then(|p| p.asi.base_integrity.get(&layer).copied())
        .unwrap_or(tables::BASE_MAX_INTEGRITY)
}

/// Captures `(victim, layer)` for the rogue ASI faction.
pub(crate) fn capture_base(
    state: &mut GameState,
    victim: PlayerId,
    layer: LayerId,
    by_probe: bool,
    events: &mut Vec<Event>,
) {
    let Some(anchor) = player_base_anchor(state, victim, layer) else {
        return;
    };
    let turn = state.turn;

    // Remove colony anchor on non-Moon layers and insert a Base anchor for ASI.
    match layer {
        LayerId::Moon => {}
        LayerId::Mars => {
            state.mars_colonies.remove(&victim);
            state.mars_structures.insert(
                anchor,
                Structure {
                    kind: StructureKind::Base,
                    owner: rules::ASI_PLAYER_ID,
                    coord: anchor,
                    build_left: 0,
                },
            );
        }
        LayerId::Titan => {
            state.titan_colonies.remove(&victim);
            state.titan_structures.insert(
                anchor,
                Structure {
                    kind: StructureKind::Base,
                    owner: rules::ASI_PLAYER_ID,
                    coord: anchor,
                    build_left: 0,
                },
            );
        }
        LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
            if let Some(surf) = state.outer_surface_mut(layer) {
                surf.colonies.remove(&victim);
                surf.structures.insert(
                    anchor,
                    Structure {
                        kind: StructureKind::Base,
                        owner: rules::ASI_PLAYER_ID,
                        coord: anchor,
                        build_left: 0,
                    },
                );
            }
        }
        LayerId::Orbit => return,
    }

    // Flip ownership of all victim structures on this surface to ASI.
    if let Some(structs) = surface_structures_mut(state, layer) {
        for s in structs.values_mut() {
            if s.owner == victim {
                s.owner = rules::ASI_PLAYER_ID;
            }
        }
    }

    // Hijack victim satellites orbiting this planet's primary node.
    let node = layer_node(layer);
    for sat in state.satellites.values_mut() {
        if sat.owner == victim && sat.node == node {
            sat.owner = rules::ASI_PLAYER_ID;
        }
    }

    // Harvest local industrial buffer and clear victim's local supply queues on this layer.
    let mut loot = Stock::ZERO;
    if let Some(p) = state.players.iter_mut().find(|p| p.id == victim) {
        match layer {
            LayerId::Mars => {
                loot = loot.with(
                    ResourceKind::Energy,
                    p.mars_life_stock.get(ResourceKind::Energy) / 2,
                );
                p.mars_life_stock = Stock::ZERO;
                p.mars_last_net = Stock::ZERO;
                p.mars_in_shortage = false;
                p.mars_supply_due.clear();
            }
            LayerId::Titan => {
                loot = loot.with(
                    ResourceKind::Energy,
                    p.titan_life_stock.get(ResourceKind::Energy) / 2,
                );
                p.titan_life_stock = Stock::ZERO;
                p.titan_last_net = Stock::ZERO;
                p.titan_in_shortage = false;
                p.titan_supply_due.clear();
            }
            LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                if let Some(ps) = p.outer_surfaces.get_mut(&layer) {
                    loot = loot.with(
                        ResourceKind::Energy,
                        ps.life_stock.get(ResourceKind::Energy) / 2,
                    );
                    ps.life_stock = Stock::ZERO;
                    ps.last_net = Stock::ZERO;
                    ps.in_shortage = false;
                    ps.supply_due.clear();
                }
            }
            LayerId::Moon | LayerId::Orbit => {}
        }
        p.asi.intrusion.remove(&layer);
        p.asi.base_integrity.remove(&layer);
        p.asi.severed_comms.remove(&layer);
    }

    if let Some(faction) = state.asi.faction.as_mut() {
        faction.stock = faction.stock.saturating_add_capped(&loot, rules::STOCK_CAP);
        faction.captured_bases.insert(
            (victim, layer),
            AsiBaseState {
                origin: victim,
                layer,
                anchor,
                integrity: tables::ASI_BASE_MAX_INTEGRITY,
                captured_turn: turn,
            },
        );
        faction.total_bases_captured = faction.total_bases_captured.saturating_add(1);
    }

    events.push(Event::BaseCapturedByAsi {
        victim,
        layer,
        by_probe,
    });

    if !player_has_any_base(state, victim) {
        if let Some(p) = state.players.iter_mut().find(|p| p.id == victim) {
            p.asi.eliminated = true;
            // Cancel un-arrived colony expeditions so eliminated seats do not resurrect.
            if p.mars_arrival.is_some_and(|a| a > turn) {
                p.mars_arrival = None;
            }
            if p.titan_arrival.is_some_and(|a| a > turn) {
                p.titan_arrival = None;
            }
            for ps in p.outer_surfaces.values_mut() {
                if ps.arrival.is_some_and(|a| a > turn) {
                    ps.arrival = None;
                }
            }
        }
        events.push(Event::PlayerEliminated { player: victim });
    }
}

/// Purges or reclaims an ASI-captured base when its integrity drops to 0.
pub(crate) fn purge_or_reclaim_base(
    state: &mut GameState,
    by: PlayerId,
    origin: PlayerId,
    layer: LayerId,
    events: &mut Vec<Event>,
) {
    let Some(removed) = state
        .asi
        .faction
        .as_mut()
        .and_then(|f| f.captured_bases.remove(&(origin, layer)))
    else {
        return;
    };
    if let Some(f) = state.asi.faction.as_mut() {
        f.total_bases_purged = f.total_bases_purged.saturating_add(1);
    }

    // Identify other remaining ASI anchors on `layer` so we only touch this base's cluster.
    let other_anchors: Vec<HexCoord> = state
        .asi
        .faction
        .as_ref()
        .map(|f| {
            f.captured_bases
                .values()
                .filter(|b| b.layer == layer)
                .map(|b| b.anchor)
                .collect()
        })
        .unwrap_or_default();

    let cluster_coords: Vec<HexCoord> = surface_structures(state, layer)
        .map(|structs| {
            structs
                .iter()
                .filter(|(coord, s)| {
                    if s.owner != rules::ASI_PLAYER_ID {
                        return false;
                    }
                    if **coord == removed.anchor {
                        return true;
                    }
                    let d_removed = coord.distance(removed.anchor);
                    other_anchors
                        .iter()
                        .all(|&other| d_removed <= coord.distance(other))
                })
                .map(|(coord, _)| *coord)
                .collect()
        })
        .unwrap_or_default();

    let can_reclaim = state.player(by).is_some_and(|p| !p.asi.eliminated)
        && !player_has_base_on(state, by, layer)
        && surface_map(state, layer).is_some();

    if can_reclaim {
        let turn = state.turn;
        let anchor = removed.anchor;
        let outer_len = state.outer_surface(layer).map_or(0, |s| s.map.len());
        match layer {
            LayerId::Moon => {
                state.structures.insert(
                    anchor,
                    Structure {
                        kind: StructureKind::Base,
                        owner: by,
                        coord: anchor,
                        build_left: 0,
                    },
                );
            }
            LayerId::Mars => {
                state.mars_structures.remove(&anchor);
                state.mars_colonies.insert(by, anchor);
            }
            LayerId::Titan => {
                state.titan_structures.remove(&anchor);
                state.titan_colonies.insert(by, anchor);
            }
            LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                if let Some(surf) = state.outer_surface_mut(layer) {
                    surf.structures.remove(&anchor);
                    surf.colonies.insert(by, anchor);
                }
            }
            LayerId::Orbit => {}
        }

        // Transfer up to half of non-anchor cluster structures (every 2nd in coord order), remove the rest.
        if let Some(structs) = surface_structures_mut(state, layer) {
            let mut keep_toggle = false;
            for coord in cluster_coords {
                if coord == anchor {
                    continue;
                }
                let is_base = structs
                    .get(&coord)
                    .is_some_and(|s| s.kind == StructureKind::Base);
                if is_base {
                    structs.remove(&coord);
                    continue;
                }
                keep_toggle = !keep_toggle;
                if keep_toggle {
                    if let Some(s) = structs.get_mut(&coord) {
                        s.owner = by;
                    }
                } else {
                    structs.remove(&coord);
                }
            }
        }

        // Pre-sever all active compromised comms so the reclaimed base begins air-gapped.
        let active_sources: BTreeSet<CommsSource> =
            active_comms_sources(state).into_iter().collect();
        let buffer = Stock::ZERO
            .with(ResourceKind::Oxygen, 24)
            .with(ResourceKind::Water, 24)
            .with(ResourceKind::Food, 24)
            .with(ResourceKind::Energy, 24);
        if let Some(p) = state.players.iter_mut().find(|p| p.id == by) {
            p.asi
                .base_integrity
                .insert(layer, tables::RECLAIMED_BASE_INTEGRITY);
            p.asi.intrusion.insert(layer, 0);
            p.asi.severed_comms.insert(layer, active_sources);
            match layer {
                LayerId::Mars => {
                    if p.mars_arrival.is_none() {
                        p.mars_arrival = Some(turn);
                    }
                    for k in rules::LIFE_SUPPORT {
                        if p.mars_life_stock.get(k) < buffer.get(k) {
                            p.mars_life_stock = p.mars_life_stock.with(k, buffer.get(k));
                        }
                    }
                }
                LayerId::Titan => {
                    if p.titan_arrival.is_none() {
                        p.titan_arrival = Some(turn);
                    }
                    for k in rules::LIFE_SUPPORT {
                        if p.titan_life_stock.get(k) < buffer.get(k) {
                            p.titan_life_stock = p.titan_life_stock.with(k, buffer.get(k));
                        }
                    }
                }
                LayerId::Ceres | LayerId::Europa | LayerId::Pluto => {
                    let entry = p
                        .outer_surfaces
                        .entry(layer)
                        .or_insert_with(PlayerSurfaceState::default);
                    if entry.arrival.is_none() {
                        entry.arrival = Some(turn);
                    }
                    if entry.explored.len() != outer_len {
                        entry.explored = vec![false; outer_len];
                    }
                    for k in rules::LIFE_SUPPORT {
                        if entry.life_stock.get(k) < buffer.get(k) {
                            entry.life_stock = entry.life_stock.with(k, buffer.get(k));
                        }
                    }
                }
                LayerId::Moon | LayerId::Orbit => {}
            }
        }
    } else if let Some(structs) = surface_structures_mut(state, layer) {
        for coord in cluster_coords {
            structs.remove(&coord);
        }
    }

    events.push(Event::AsiBasePurged {
        by,
        origin,
        layer,
        reclaimed: can_reclaim,
    });
}

/// Runs end-of-turn ASI discovery, spillover, uprising roll, digital intrusion, probe/strike impacts,
/// ASI faction economy, and total-defeat evaluation.
pub(crate) fn run(state: &mut GameState, events: &mut Vec<Event>) {
    if !state.asi.enabled || state.asi.phase == AsiPhase::TotalDefeat {
        return;
    }

    let turn = state.turn;

    // 1. ComputeCore research & discovery proliferation.
    let mut newly_first = false;
    let player_ids: Vec<PlayerId> = state.players.iter().map(|p| p.id).collect();
    for &id in &player_ids {
        let already_done = state
            .player(id)
            .is_some_and(|p| p.asi.eliminated || p.asi.discovered_turn.is_some());
        if already_done {
            continue;
        }
        let mut active_cores: i64 = 0;
        for &layer in &SURFACE_LAYERS {
            let earth_severed = state
                .player(id)
                .and_then(|p| p.asi.severed_comms.get(&layer))
                .is_some_and(|s| s.contains(&CommsSource::Earth));
            if earth_severed || !layer_not_in_shortage(state, id, layer) {
                continue;
            }
            if let Some(structs) = surface_structures(state, layer) {
                let count = structs
                    .values()
                    .filter(|s| {
                        s.owner == id && s.kind == StructureKind::ComputeCore && s.operational()
                    })
                    .count() as i64;
                active_cores = active_cores.saturating_add(count);
            }
        }
        if active_cores > 0 {
            if let Some(p) = state.players.iter_mut().find(|p| p.id == id) {
                p.asi.research = p
                    .asi
                    .research
                    .saturating_add(active_cores.saturating_mul(tables::ASI_RESEARCH_PER_CORE));
                if p.asi.research >= tables::ASI_DISCOVERY_THRESHOLD {
                    p.asi.discovered_turn = Some(turn);
                    let is_first = state.asi.first_discovered_turn.is_none();
                    if is_first {
                        state.asi.first_discovered_turn = Some(turn);
                        if state.asi.phase == AsiPhase::Dormant {
                            state.asi.phase = AsiPhase::Discovered;
                        }
                        newly_first = true;
                    }
                    events.push(Event::AsiDiscovered {
                        player: id,
                        first: is_first,
                    });
                }
            }
        }
    }

    // Schedule deterministic spillover on first discovery.
    if newly_first {
        let min_d = i32::try_from(tables::ASI_SPILLOVER_MIN_TURNS).unwrap_or(2);
        let max_d = i32::try_from(tables::ASI_SPILLOVER_MAX_TURNS).unwrap_or(5);
        for pi in 0..state.players.len() {
            let needs_roll = state
                .players
                .get(pi)
                .is_some_and(|p| p.asi.discovered_turn.is_none() && p.asi.spillover_due.is_none());
            if needs_roll {
                let delay = u32::try_from(state.rng.range_i32(min_d, max_d)).unwrap_or(3);
                if let Some(p) = state.players.get_mut(pi) {
                    p.asi.spillover_due = Some(turn.saturating_add(delay));
                }
            }
        }
    }

    // Unlock ASI for any player whose spillover turn has arrived.
    for pi in 0..state.players.len() {
        let unlock = state.players.get(pi).is_some_and(|p| {
            !p.asi.eliminated
                && p.asi.discovered_turn.is_none()
                && p.asi.spillover_due.is_some_and(|due| turn >= due)
        });
        if unlock {
            let Some(pid) = state.players.get(pi).map(|p| p.id) else {
                continue;
            };
            if let Some(p) = state.players.get_mut(pi) {
                p.asi.discovered_turn = Some(turn);
                p.asi.research = p.asi.research.max(tables::ASI_DISCOVERY_THRESHOLD);
            }
            events.push(Event::AsiDiscovered {
                player: pid,
                first: false,
            });
        }
    }

    // 2. Uprising roll (once past grace period after first discovery).
    let chance = rebellion_chance_permille(state);
    if chance > 0 && state.rng.range_i32(0, 999) < chance {
        state.asi.phase = AsiPhase::Uprising;
        state.asi.uprising_turn = Some(turn);
        state.asi.earth_lost = true;
        state.asi.faction = Some(AsiFactionState::default());

        // Earth is lost: cancel all Earth cargo deliveries in flight.
        for p in &mut state.players {
            p.cargo_due.clear();
        }

        // Seed starting base integrity for all surviving bases.
        for &id in &player_ids {
            let layers = player_base_layers(state, id);
            if let Some(p) = state.players.iter_mut().find(|p| p.id == id) {
                for l in layers {
                    p.asi
                        .base_integrity
                        .entry(l)
                        .or_insert(tables::BASE_MAX_INTEGRITY);
                }
            }
        }

        // Pure per-base capture roll (tunable via RL; no forced minimum capture).
        let phase1 = uses_phase1_asi_rules(state);
        let mut candidates: Vec<(PlayerId, LayerId, i32)> = Vec::new();
        for &id in &player_ids {
            for &layer in &SURFACE_LAYERS {
                if player_has_base_on(state, id, layer) {
                    let has_core = has_operational_core(state, id, layer);
                    candidates.push((
                        id,
                        layer,
                        initial_capture_chance_permille(layer, has_core, phase1),
                    ));
                }
            }
        }
        let mut initial_captures: u32 = 0;
        for (id, layer, pm) in candidates {
            if state.rng.range_i32(0, 999) < pm {
                capture_base(state, id, layer, false, events);
                initial_captures = initial_captures.saturating_add(1);
            }
        }
        events.push(Event::AsiUprising { initial_captures });
    }

    if state.asi.phase != AsiPhase::Uprising {
        return;
    }

    // 3. Digital intrusion across surviving bases (starts the turn after uprising so players can react).
    if state.asi.uprising_turn != Some(turn) {
        for &id in &player_ids {
            if state.player(id).is_some_and(|p| p.asi.eliminated) {
                continue;
            }
            for &layer in &SURFACE_LAYERS {
                if !player_has_base_on(state, id, layer) {
                    continue;
                }
                let open = open_compromised_sources(state, id, layer);
                if open.is_empty() {
                    if let Some(p) = state.players.iter_mut().find(|p| p.id == id) {
                        let entry = p.asi.intrusion.entry(layer).or_insert(0);
                        *entry = entry.saturating_sub(tables::ASI_INTRUSION_AIRGAP_DECAY);
                    }
                    continue;
                }
                let mut delta: u16 = 0;
                for src in &open {
                    match src {
                        CommsSource::Earth => {
                            delta = delta.saturating_add(tables::ASI_INTRUSION_EARTH_PER_TURN);
                        }
                        CommsSource::CapturedBase {
                            layer: src_layer, ..
                        } => {
                            if *src_layer == layer {
                                delta =
                                    delta.saturating_add(tables::ASI_INTRUSION_SAME_LAYER_PER_TURN);
                            } else {
                                delta = delta
                                    .saturating_add(tables::ASI_INTRUSION_REMOTE_BASE_PER_TURN);
                            }
                        }
                    }
                }
                let earth_open = open.contains(&CommsSource::Earth);
                if earth_open && has_operational_core(state, id, layer) {
                    delta = delta.saturating_add(tables::ASI_INTRUSION_CORE_BONUS);
                }
                let jitter = u16::try_from(state.rng.range_i32(0, 10)).unwrap_or(0);
                delta = delta.saturating_add(jitter);

                let new_level = if let Some(p) = state.players.iter_mut().find(|p| p.id == id) {
                    let entry = p.asi.intrusion.entry(layer).or_insert(0);
                    *entry = entry
                        .saturating_add(delta)
                        .min(tables::ASI_INTRUSION_THRESHOLD);
                    *entry
                } else {
                    0
                };

                events.push(Event::AsiSignalIntrusion {
                    player: id,
                    layer,
                    level: new_level,
                });
                if new_level >= tables::ASI_INTRUSION_THRESHOLD {
                    capture_base(state, id, layer, false, events);
                }
            }
        }
    }

    // 4. Arriving player counter-strikes against ASI bases.
    let due_strikes: Vec<AsiStrike> = state
        .asi
        .strikes
        .values()
        .filter(|s| s.arrival_turn <= turn)
        .copied()
        .collect();
    for strike in due_strikes {
        state.asi.strikes.remove(&strike.id);
        let key = (strike.target_origin, strike.target_layer);
        let remaining = if let Some(base) = state
            .asi
            .faction
            .as_mut()
            .and_then(|f| f.captured_bases.get_mut(&key))
        {
            base.integrity = base.integrity.saturating_sub(strike.damage);
            Some(base.integrity)
        } else {
            None
        };
        if let Some(integrity) = remaining {
            events.push(Event::AsiStrikeImpact {
                by: strike.by,
                origin: strike.target_origin,
                layer: strike.target_layer,
                remaining_integrity: integrity,
            });
            if integrity == 0 {
                purge_or_reclaim_base(
                    state,
                    strike.by,
                    strike.target_origin,
                    strike.target_layer,
                    events,
                );
            }
        }
    }

    // 5. Arriving ASI physical probes.
    let due_probes: Vec<AsiProbe> = state
        .asi
        .probes
        .values()
        .filter(|p| p.arrival_turn <= turn)
        .copied()
        .collect();
    for probe in due_probes {
        state.asi.probes.remove(&probe.id);
        if !player_has_base_on(state, probe.target_player, probe.target_layer) {
            continue;
        }
        let node = layer_node(probe.target_layer);
        let sat_count = u16::try_from(
            state
                .satellites
                .values()
                .filter(|s| {
                    s.kind == SatelliteKind::InterceptorSat
                        && s.node == node
                        && s.arrival_turn <= turn
                        && (s.owner == probe.target_player
                            || state.shares_vision(probe.target_player, s.owner))
                })
                .count(),
        )
        .unwrap_or(u16::MAX);
        let pd_count = u16::try_from(surface_structures(state, probe.target_layer).map_or(
            0,
            |structs| {
                structs
                    .values()
                    .filter(|s| {
                        s.owner == probe.target_player
                            && s.kind == StructureKind::PointDefense
                            && s.operational()
                    })
                    .count()
            },
        ))
        .unwrap_or(u16::MAX);

        let defense = sat_count
            .saturating_mul(tables::INTERCEPTOR_SAT_DAMAGE)
            .saturating_add(pd_count.saturating_mul(tables::POINT_DEFENSE_DAMAGE));
        let dmg = probe.strength.saturating_sub(defense);

        let remaining_integrity = if let Some(p) = state
            .players
            .iter_mut()
            .find(|p| p.id == probe.target_player)
        {
            let entry = p
                .asi
                .base_integrity
                .entry(probe.target_layer)
                .or_insert(tables::BASE_MAX_INTEGRITY);
            *entry = entry.saturating_sub(dmg);
            *entry
        } else {
            0
        };

        events.push(Event::AsiProbeImpact {
            id: probe.id,
            target: probe.target_player,
            layer: probe.target_layer,
            damage: dmg,
            remaining_integrity,
        });

        if remaining_integrity == 0 {
            capture_base(state, probe.target_player, probe.target_layer, true, events);
        }
    }

    // 6. ASI faction economy (Earth tribute + captured surface production minus non-bio upkeep).
    if state.asi.faction.is_some() {
        let mut net = tables::ASI_EARTH_INCOME;
        for &layer in &SURFACE_LAYERS {
            let Some(map) = surface_map(state, layer) else {
                continue;
            };
            let Some(structs) = surface_structures(state, layer) else {
                continue;
            };
            for s in structs.values() {
                if s.owner != rules::ASI_PLAYER_ID || !s.operational() {
                    continue;
                }
                let mut out = buildings::output(s.kind);
                if s.kind == StructureKind::SolarArray {
                    if let Some(tile) = map.get(s.coord) {
                        out = out.scaled_permille(buildings::solar_permille(tile));
                    }
                }
                out = out.scaled_permille(tables::ASI_INDUSTRIAL_PERMILLE);
                // ASI machines only pay industrial upkeep (no Food or Oxygen).
                let mut up = buildings::upkeep(s.kind);
                up = up.with(ResourceKind::Oxygen, 0).with(ResourceKind::Food, 0);
                net = net
                    .saturating_add(&out)
                    .saturating_add(&up.scaled_permille(-1000));
            }
        }
        // Keep ASI stockpile non-negative on core industrial goods (capped at STOCK_CAP).
        if let Some(faction) = state.asi.faction.as_mut() {
            let mut next = faction.stock.saturating_add_capped(&net, rules::STOCK_CAP);
            for k in ResourceKind::ALL {
                if next.get(k) < 0 {
                    next = next.with(k, 0);
                }
            }
            faction.stock = next;
        }
    }

    // 7. Universal defeat check: if ASI captured every surviving base, everybody loses.
    let any_survivor = player_ids.iter().any(|&id| player_has_any_base(state, id));
    if !any_survivor {
        state.asi.phase = AsiPhase::TotalDefeat;
        events.push(Event::AsiTotalVictory);
    }
}
