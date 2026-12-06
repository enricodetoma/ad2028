//! What one seat may know: [`PlayerView`] and the per-viewer event filter (fog of war).
//!
//! Guests only ever receive this (decision log 2026-11-29). Rules:
//! * a hex on Moon or Mars is *explored* once any own/allied structure has seen it (`VISION_RADIUS`);
//!   unexplored hexes are `None`, never "empty";
//! * rivals' structures/colonies are shown only on hexes the viewer currently sees;
//! * orbit is public (satellites of everyone are listed), goal completions and climate are public,
//!   streak counters and stockpiles of rivals are not;
//! * order errors never reveal hidden hexes because `BUILD_MAX_RANGE <= VISION_RADIUS` (checked at compile time).

use std::collections::BTreeMap;

use crate::asi::{
    open_compromised_sources, player_base_layers, rebellion_chance_permille, AsiBaseState,
    AsiPhase, AsiProbe, AsiStrike, CommsSource,
};
use crate::astrobiology::{AstrobiologyPillar, AstrobiologyProgress};
use crate::ceres_climate::CeresHazard;
use crate::climate::{quota, shadow_share_permille};
use crate::data::ceres_climate;
use crate::data::europa_climate;
use crate::data::kits::VictoryMode;
use crate::data::mars_climate;
use crate::data::rules;
use crate::data::superpowers::Superpower;
use crate::data::titan_climate;
use crate::diplomacy::{Proposal, Relation};
use crate::europa_climate::EuropaCycle;
use crate::goals::{
    GoalId, GoalProgress, MarsGoalId, MarsGoalProgress, PlayerPhase, TitanGoalId, TitanGoalProgress,
};
use crate::hex::HexCoord;
use crate::ids::{PlayerId, TeamId};
use crate::layer::LayerId;
use crate::map::{LunarMap, Tile};
use crate::mars_climate::DustLevel;
use crate::resources::Stock;
use crate::state::{GameState, Satellite, Structure, StructureKind};
use crate::titan_climate::TitanWeather;
use crate::turn::{
    effective_ceres_cost_permille, effective_ceres_ship_cost, effective_ceres_supply,
    effective_europa_cost_permille, effective_europa_ship_cost, effective_europa_supply,
    effective_mars_cost_permille, effective_mars_ship_cost, effective_titan_cost_permille,
    effective_titan_ship_cost, effective_titan_supply, Event,
};

/// The viewer's own private data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnView {
    /// Chosen superpower.
    pub superpower: Superpower,
    /// Strategic and lunar stockpile.
    pub stock: Stock,
    /// Campaign phase.
    pub phase: PlayerPhase,
    /// Full Phase 1 goal progress.
    pub goals: GoalProgress,
    /// Earth cargo delivery turns in flight.
    pub cargo_due: Vec<u32>,
    /// Last turn cargo arrived.
    pub last_cargo_turn: Option<u32>,
    /// Net balance of the last turn (Moon/orbit ledger).
    pub last_net: Stock,
    /// Whether lunar life support ran dry last turn.
    pub in_shortage: bool,
    /// Active shade contributed last turn.
    pub shade: i64,
    /// Colony ship arrival turn, once launched.
    pub mars_arrival: Option<u32>,
    /// Mars-local life-support buffer.
    pub mars_life_stock: Stock,
    /// Net balance of Mars on the last resolved turn.
    pub mars_last_net: Stock,
    /// Whether Mars life support ran dry last turn.
    pub mars_in_shortage: bool,
    /// Mars supply pod delivery turns in flight.
    pub mars_supply_due: Vec<u32>,
    /// Last turn a Mars supply pod arrived.
    pub last_mars_supply_turn: Option<u32>,
    /// Full Phase 2 goal progress.
    pub mars_goals: MarsGoalProgress,
    /// Effective Mars construction surcharge in permille (includes superpower + `MarsComms`).
    pub mars_cost_permille: i64,
    /// Effective colony ship launch cost for this seat.
    pub mars_ship_cost: Stock,
    /// Titan expedition arrival turn, once launched.
    pub titan_arrival: Option<u32>,
    /// Titan-local life-support buffer.
    pub titan_life_stock: Stock,
    /// Net balance of Titan on the last resolved turn.
    pub titan_last_net: Stock,
    /// Whether Titan life support ran dry last turn.
    pub titan_in_shortage: bool,
    /// Titan supply pod delivery turns in flight.
    pub titan_supply_due: Vec<u32>,
    /// Last turn a Titan supply pod arrived.
    pub last_titan_supply_turn: Option<u32>,
    /// Full Phase 3 goal progress.
    pub titan_goals: TitanGoalProgress,
    /// Effective Titan construction surcharge in permille (includes superpower + `SaturnDepot`).
    pub titan_cost_permille: i64,
    /// Effective Titan expedition launch cost for this seat.
    pub titan_ship_cost: Stock,
    /// Effective Titan supply pod cost for this seat.
    pub titan_supply_cost: Stock,
    /// Effective Titan supply pod transit delay (4 via Mars, 6 via Moon).
    pub titan_supply_delay: u32,
    /// Whether Titan supply pods currently route through a `MarsLaunchpad`.
    pub titan_supply_via_mars: bool,
    /// Shade needed from each player this turn.
    pub quota: i64,
    /// Share of the quota in permille.
    pub share_permille: i64,
    /// Astrobiology search progress and unlocked interstellar technologies.
    pub astrobiology: AstrobiologyProgress,
    /// Per-layer private outer-surface summaries (`Ceres`, `Europa`, `Pluto`).
    pub outer_own: BTreeMap<LayerId, PlayerOuterView>,
    /// Effective cost of launching a Pluto expedition.
    pub pluto_ship_cost: Stock,
    /// Effective Pluto flight duration.
    pub pluto_transit_turns: u32,
    /// The player currently benefits from an active own or allied Enceladus depot.
    pub enceladus_has_depot: bool,
    /// Whether an interstellar launch meets its current rules prerequisites.
    pub interstellar_ready: bool,
    /// Private ASI discovery, quarantine, and base-integrity summary.
    pub asi: OwnAsiView,
}

/// Private per-player summary of ASI research, open compromised links, and base integrity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnAsiView {
    /// Accumulated research progress toward ASI discovery.
    pub research: i64,
    /// Turn this seat discovered ASI (`None` if not yet discovered).
    pub discovered_turn: Option<u32>,
    /// True once another superpower discovered ASI and knowledge proliferation is imminent.
    pub spillover_imminent: bool,
    /// True once this seat lost all uncaptured bases.
    pub eliminated: bool,
    /// Open compromised comms links per surviving planetary layer.
    pub open_compromised: BTreeMap<LayerId, Vec<CommsSource>>,
    /// Digital intrusion meter (`0..=100`) per surviving planetary layer.
    pub intrusion: BTreeMap<LayerId, u16>,
    /// Remaining base integrity (`0..=100`) per surviving planetary layer.
    pub base_integrity: BTreeMap<LayerId, u16>,
    /// Surviving layers currently fully air-gapped from compromised comms.
    pub airgapped_layers: Vec<LayerId>,
}

/// Public crisis status visible to all seats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsiView {
    /// Whether ASI discovery & uprising are enabled for this match.
    pub enabled: bool,
    /// Current global ASI lifecycle phase.
    pub phase: AsiPhase,
    /// Turn the first superpower discovered ASI.
    pub first_discovered_turn: Option<u32>,
    /// Turn the ASI uprising triggered.
    pub uprising_turn: Option<u32>,
    /// Whether Earth has been lost to ASI.
    pub earth_lost: bool,
    /// Current per-turn uprising probability in permille (`0` when not in `Discovered` past grace).
    pub rebellion_chance_permille: i32,
    /// Bases currently held by ASI.
    pub captured_bases: Vec<AsiBaseState>,
    /// Physical ASI probes currently in flight.
    pub probes: Vec<AsiProbe>,
    /// Player counter-strikes currently in flight against ASI bases.
    pub strikes: Vec<AsiStrike>,
}

/// Private per-player summary for a unified outer-system surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerOuterView {
    /// Arrival turn, once launched.
    pub arrival: Option<u32>,
    /// Local life-support stock (`Oxygen`, `Water`, `Food`, `Energy`).
    pub life_stock: Stock,
    /// Net balance of this surface on the last resolved turn.
    pub last_net: Stock,
    /// Whether life support ran dry last turn.
    pub in_shortage: bool,
    /// Supply pod delivery turns in flight.
    pub supply_due: Vec<u32>,
    /// Last turn a supply pod arrived.
    pub last_supply_turn: Option<u32>,
    /// Completion turns of the 3 goals for this surface.
    pub goal_done: [Option<u32>; 3],
    /// Self-sufficient foothold streak.
    pub foothold_streak: u8,
    /// Cumulative propellant/logistics export.
    pub export_total: i64,
    /// Cumulative astrobiology/science progress.
    pub science_total: i64,
    /// Effective construction surcharge in permille.
    pub cost_permille: i64,
    /// Effective expedition launch cost.
    pub ship_cost: Stock,
    /// Effective supply pod cost.
    pub supply_cost: Stock,
    /// Effective supply pod delay in turns.
    pub supply_delay: u32,
    /// Whether supply pods route through `MarsLaunchpad`.
    pub supply_via_mars: bool,
}

/// What everybody may know about a rival.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RivalView {
    /// Seat.
    pub id: PlayerId,
    /// Team.
    pub team: TeamId,
    /// Superpower.
    pub superpower: Superpower,
    /// Phase.
    pub phase: PlayerPhase,
    /// Turn each Phase 1 goal was completed (the public race).
    pub goals_done: [Option<u32>; GoalId::COUNT],
    /// Turn each Phase 2 goal was completed (the public race).
    pub mars_goals_done: [Option<u32>; MarsGoalId::COUNT],
    /// Turn each Phase 3 goal was completed (the public race).
    pub titan_goals_done: [Option<u32>; TitanGoalId::COUNT],
    /// Turn each astrobiology pillar was completed (the public race).
    pub astrobiology_pillars_done: [Option<u32>; AstrobiologyPillar::COUNT],
    /// Public goal completion turns per unified outer surface (`Ceres`, `Europa`, `Pluto`).
    pub outer_goals_done: BTreeMap<LayerId, [Option<u32>; 3]>,
    /// Whether this rival has discovered ASI.
    pub asi_discovered: bool,
    /// Whether this rival has been eliminated (zero uncaptured bases remaining).
    pub eliminated: bool,
}

/// A relation between two different teams (public information).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelationView {
    /// Lower team id.
    pub a: TeamId,
    /// Higher team id.
    pub b: TeamId,
    /// How they stand.
    pub relation: Relation,
}

/// The Mars layer as seen by a player whose colony ship has arrived (with fog of war).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarsView {
    /// Radius of the Mars surface.
    pub radius: u32,
    /// Explored tiles, row-major; `None` = never seen.
    pub tiles: Vec<Option<Tile>>,
    /// Whether each Mars hex is currently within vision.
    pub visible: Vec<bool>,
    /// Row-major start index of each Mars row.
    pub row_starts: Vec<u32>,
    /// Own colony and currently visible rival colonies.
    pub colonies: Vec<(PlayerId, HexCoord)>,
    /// Own Mars structures and currently visible rival Mars structures.
    pub structures: Vec<Structure>,
    /// Current dust storm level.
    pub dust_level: DustLevel,
    /// Remaining turns of the active dust storm.
    pub dust_turns_left: u8,
    /// Global Mars atmosphere progress.
    pub atmosphere: i64,
    /// Global atmosphere threshold required for terraforming victory.
    pub atmo_global_target: i64,
}

impl MarsView {
    /// Row-major index of a coordinate on Mars, or `None` if off the map.
    pub fn index_of(&self, c: HexCoord) -> Option<usize> {
        index_in_disc(self.radius, &self.row_starts, c)
    }

    /// The Mars tile at `c` if it has been explored.
    pub fn tile_at(&self, c: HexCoord) -> Option<&Tile> {
        self.tiles.get(self.index_of(c)?)?.as_ref()
    }

    /// Whether `c` on Mars is currently within vision.
    pub fn is_visible(&self, c: HexCoord) -> bool {
        self.index_of(c)
            .and_then(|i| self.visible.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// Every coordinate of the Mars disc in row-major order.
    pub fn coords(&self) -> Vec<HexCoord> {
        disc_coords(self.radius)
    }
}

/// The Titan layer as seen by a player whose expedition has arrived (with fog of war).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitanView {
    /// Radius of the Titan surface.
    pub radius: u32,
    /// Explored tiles, row-major; `None` = never seen.
    pub tiles: Vec<Option<Tile>>,
    /// Whether each Titan hex is currently within vision.
    pub visible: Vec<bool>,
    /// Row-major start index of each Titan row.
    pub row_starts: Vec<u32>,
    /// Own colony and currently visible rival colonies.
    pub colonies: Vec<(PlayerId, HexCoord)>,
    /// Own Titan structures and currently visible rival Titan structures.
    pub structures: Vec<Structure>,
    /// Current methane weather state.
    pub weather: TitanWeather,
    /// Remaining turns of the active weather event (0 in `Haze`).
    pub weather_turns_left: u8,
    /// Global subsurface ocean science progress.
    pub ocean_mapped: i64,
    /// Global ocean mapping threshold required for `SubsurfaceOcean` victory.
    pub ocean_global_target: i64,
    /// Current cryogenic heating Energy upkeep multiplier (permille).
    pub heating_permille: i64,
    /// Current `CryoTurbine` wind output multiplier (permille).
    pub turbine_permille: i64,
    /// Current `MethaneHarvester` output multiplier (permille).
    pub harvester_permille: i64,
}

/// Filtered view of a unified outer-system surface (`Ceres`, `Europa`, `Pluto`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OuterSurfaceView {
    /// Surface layer id.
    pub layer: LayerId,
    /// Radius of the surface disc.
    pub radius: u32,
    /// Explored tiles, row-major; `None` = never seen.
    pub tiles: Vec<Option<Tile>>,
    /// Whether each hex is currently within vision.
    pub visible: Vec<bool>,
    /// Row-major start index of each row.
    pub row_starts: Vec<u32>,
    /// Own colony and currently visible rival colonies.
    pub colonies: Vec<(PlayerId, HexCoord)>,
    /// Own structures and currently visible rival structures.
    pub structures: Vec<Structure>,
    /// Current surface hazard/cycle code.
    pub hazard_level: u8,
    /// Stable snake_case hazard key.
    pub hazard_key: &'static str,
    /// Remaining turns of the active hazard (0 in calm state).
    pub hazard_turns_left: u8,
    /// Global surface science/progress metric.
    pub global_metric: i64,
    /// Global threshold for the surface's shared science goal.
    pub global_target: i64,
}

impl OuterSurfaceView {
    /// Row-major index of a coordinate, or `None` if off the map.
    pub fn index_of(&self, c: HexCoord) -> Option<usize> {
        index_in_disc(self.radius, &self.row_starts, c)
    }

    /// Tile at `c` if explored.
    pub fn tile_at(&self, c: HexCoord) -> Option<&Tile> {
        self.tiles.get(self.index_of(c)?)?.as_ref()
    }

    /// Whether `c` is currently within vision.
    pub fn is_visible(&self, c: HexCoord) -> bool {
        self.index_of(c)
            .and_then(|i| self.visible.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// Every coordinate of the surface disc in row-major order.
    pub fn coords(&self) -> Vec<HexCoord> {
        disc_coords(self.radius)
    }
}

impl TitanView {
    /// Row-major index of a coordinate on Titan, or `None` if off the map.
    pub fn index_of(&self, c: HexCoord) -> Option<usize> {
        index_in_disc(self.radius, &self.row_starts, c)
    }

    /// The Titan tile at `c` if it has been explored.
    pub fn tile_at(&self, c: HexCoord) -> Option<&Tile> {
        self.tiles.get(self.index_of(c)?)?.as_ref()
    }

    /// Whether `c` on Titan is currently within vision.
    pub fn is_visible(&self, c: HexCoord) -> bool {
        self.index_of(c)
            .and_then(|i| self.visible.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// Every coordinate of the Titan disc in row-major order.
    pub fn coords(&self) -> Vec<HexCoord> {
        disc_coords(self.radius)
    }
}

/// One seat's filtered view of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerView {
    /// The seat this view is for.
    pub viewer: PlayerId,
    /// The viewer's team.
    pub team: TeamId,
    /// Current turn.
    pub turn: u32,
    /// Victory mode of the game.
    pub victory_mode: VictoryMode,
    /// Lunar map radius.
    pub radius: u32,
    /// Lunar tiles indexed like the map; `None` = never seen.
    pub tiles: Vec<Option<Tile>>,
    /// Whether the lunar hex is currently within vision.
    pub visible: Vec<bool>,
    /// Row-major start index of each lunar map row.
    pub row_starts: Vec<u32>,
    /// Own data.
    pub own: OwnView,
    /// Own lunar structures plus rivals' on visible hexes, ordered by coordinate.
    pub structures: Vec<Structure>,
    /// All satellites (orbit is public), ordered by id.
    pub satellites: Vec<(u32, Satellite)>,
    /// Everyone else.
    pub rivals: Vec<RivalView>,
    /// Earth climate anomaly.
    pub anomaly: i64,
    /// Earth disaster level.
    pub climate_level: u8,
    /// Credits income reduction in permille.
    pub climate_penalty: i64,
    /// Who unlocked Mars first.
    pub pioneers: Vec<PlayerId>,
    /// Winning team members of the Mars campaign.
    pub mars_winners: Vec<PlayerId>,
    /// Who unlocked Titan first ("Saturnian Pioneer").
    pub titan_pioneers: Vec<PlayerId>,
    /// Winning team members of the Titan / Grand campaign.
    pub titan_winners: Vec<PlayerId>,
    /// Every relation that differs from the default `Peace` (public).
    pub relations: Vec<RelationView>,
    /// Open treaty proposals made by or to the viewer's team.
    pub proposals: Vec<Proposal>,
    /// The Mars layer, once the viewer's colony ship arrived.
    pub mars: Option<MarsView>,
    /// The Titan layer, once the viewer's expedition arrived.
    pub titan: Option<TitanView>,
    /// Unified outer-system surface layers (`Ceres`, `Europa`, `Pluto`), present once arrived.
    pub outer_surfaces: BTreeMap<LayerId, OuterSurfaceView>,
    /// Winning team players per outer-system layer.
    pub outer_winners: BTreeMap<LayerId, Vec<PlayerId>>,
    /// Global ASI discovery and uprising crisis view.
    pub asi: AsiView,
    /// Winning team players in `VictoryMode::AsiCrisis`.
    pub asi_winners: Vec<PlayerId>,
}

fn index_in_disc(radius: u32, row_starts: &[u32], c: HexCoord) -> Option<usize> {
    let rr = i32::try_from(radius).ok()?;
    if c.r < -rr || c.r > rr {
        return None;
    }
    let qmin = (-rr).max(-rr - c.r);
    let qmax = rr.min(rr - c.r);
    if c.q < qmin || c.q > qmax {
        return None;
    }
    let start = *row_starts.get(usize::try_from(c.r + rr).ok()?)?;
    Some(start as usize + usize::try_from(c.q - qmin).ok()?)
}

fn disc_coords(radius: u32) -> Vec<HexCoord> {
    let rr = i32::try_from(radius).unwrap_or(0);
    let mut out = Vec::new();
    for r in -rr..=rr {
        for q in (-rr).max(-rr - r)..=rr.min(rr - r) {
            out.push(HexCoord::new(q, r));
        }
    }
    out
}

fn visible_set(state: &GameState, viewer: PlayerId) -> Vec<bool> {
    let mut seen = vec![false; state.map.len()];
    for s in state
        .structures
        .values()
        .filter(|s| s.owner == viewer || state.shares_vision(viewer, s.owner))
    {
        for c in s.coord.spiral(rules::VISION_RADIUS) {
            if let Some(slot) = state.map.index_of(c).and_then(|i| seen.get_mut(i)) {
                *slot = true;
            }
        }
    }
    seen
}

fn mars_visible_set(state: &GameState, mars: &LunarMap, viewer: PlayerId) -> Vec<bool> {
    let mut seen = vec![false; mars.len()];
    for c in state
        .mars_colonies
        .iter()
        .filter(|(p, _)| **p == viewer || state.shares_vision(viewer, **p))
        .map(|(_, c)| *c)
        .chain(
            state
                .mars_structures
                .values()
                .filter(|s| s.owner == viewer || state.shares_vision(viewer, s.owner))
                .map(|s| s.coord),
        )
    {
        for h in c.spiral(rules::VISION_RADIUS) {
            if let Some(slot) = mars.index_of(h).and_then(|i| seen.get_mut(i)) {
                *slot = true;
            }
        }
    }
    seen
}

fn titan_visible_set(state: &GameState, titan: &LunarMap, viewer: PlayerId) -> Vec<bool> {
    let mut seen = vec![false; titan.len()];
    let base = state.titan_base_vision(viewer);
    for (c, r) in state
        .titan_colonies
        .iter()
        .filter(|(p, _)| **p == viewer || state.shares_vision(viewer, **p))
        .map(|(_, c)| (*c, base))
        .chain(
            state
                .titan_structures
                .values()
                .filter(|s| s.owner == viewer || state.shares_vision(viewer, s.owner))
                .map(|s| {
                    let r = if s.kind == StructureKind::AeroHub && s.operational() {
                        base.saturating_add(titan_climate::AERO_HUB_VISION_BONUS)
                    } else {
                        base
                    };
                    (s.coord, r)
                }),
        )
    {
        for h in c.spiral(r) {
            if let Some(slot) = titan.index_of(h).and_then(|i| seen.get_mut(i)) {
                *slot = true;
            }
        }
    }
    seen
}

fn is_visible_in(map: &LunarMap, visible: &[bool], c: HexCoord) -> bool {
    map.index_of(c)
        .and_then(|i| visible.get(i))
        .copied()
        .unwrap_or(false)
}

fn outer_visible_set(
    state: &GameState,
    layer: LayerId,
    map: &LunarMap,
    colonies: &BTreeMap<PlayerId, HexCoord>,
    structures: &BTreeMap<HexCoord, Structure>,
    viewer: PlayerId,
) -> Vec<bool> {
    let mut seen = vec![false; map.len()];
    let r = state.outer_vision_radius(layer, viewer);
    for c in colonies
        .iter()
        .filter(|(p, _)| **p == viewer || state.shares_vision(viewer, **p))
        .map(|(_, c)| *c)
        .chain(
            structures
                .values()
                .filter(|s| s.owner == viewer || state.shares_vision(viewer, s.owner))
                .map(|s| s.coord),
        )
    {
        for h in c.spiral(r) {
            if let Some(slot) = map.index_of(h).and_then(|i| seen.get_mut(i)) {
                *slot = true;
            }
        }
    }
    seen
}

impl PlayerView {
    /// Builds the view of `viewer`, or `None` if there is no such player.
    pub fn of(state: &GameState, viewer: PlayerId) -> Option<PlayerView> {
        let me = state.player(viewer)?;
        let visible = visible_set(state, viewer);
        let tiles = state
            .map
            .tiles()
            .iter()
            .zip(me.explored.iter())
            .map(|(t, seen)| seen.then_some(*t))
            .collect();
        let structures = state
            .structures
            .values()
            .filter(|s| s.owner == viewer || is_visible_in(&state.map, &visible, s.coord))
            .copied()
            .collect();
        let n = state.players.len();
        let mars = state
            .mars
            .as_ref()
            .filter(|_| state.mars_colonies.contains_key(&viewer))
            .map(|m| {
                let mars_vis = mars_visible_set(state, m, viewer);
                let mars_tiles = m
                    .tiles()
                    .iter()
                    .zip(me.mars_explored.iter())
                    .map(|(t, seen)| seen.then_some(*t))
                    .collect();
                let colonies = state
                    .mars_colonies
                    .iter()
                    .filter(|(p, c)| **p == viewer || is_visible_in(m, &mars_vis, **c))
                    .map(|(p, c)| (*p, *c))
                    .collect();
                let mars_structures = state
                    .mars_structures
                    .values()
                    .filter(|s| s.owner == viewer || is_visible_in(m, &mars_vis, s.coord))
                    .copied()
                    .collect();
                MarsView {
                    radius: m.radius(),
                    tiles: mars_tiles,
                    visible: mars_vis,
                    row_starts: m.row_starts().to_vec(),
                    colonies,
                    structures: mars_structures,
                    dust_level: state.mars_dust_level,
                    dust_turns_left: state.mars_dust_turns_left,
                    atmosphere: state.mars_atmosphere,
                    atmo_global_target: mars_climate::mars_atmo_global_target(n),
                }
            });
        let titan = state
            .titan
            .as_ref()
            .filter(|_| state.titan_colonies.contains_key(&viewer))
            .map(|t| {
                let titan_vis = titan_visible_set(state, t, viewer);
                let titan_tiles = t
                    .tiles()
                    .iter()
                    .zip(me.titan_explored.iter())
                    .map(|(tile, seen)| seen.then_some(*tile))
                    .collect();
                let colonies = state
                    .titan_colonies
                    .iter()
                    .filter(|(p, c)| **p == viewer || is_visible_in(t, &titan_vis, **c))
                    .map(|(p, c)| (*p, *c))
                    .collect();
                let titan_structures = state
                    .titan_structures
                    .values()
                    .filter(|s| s.owner == viewer || is_visible_in(t, &titan_vis, s.coord))
                    .copied()
                    .collect();
                TitanView {
                    radius: t.radius(),
                    tiles: titan_tiles,
                    visible: titan_vis,
                    row_starts: t.row_starts().to_vec(),
                    colonies,
                    structures: titan_structures,
                    weather: state.titan_weather,
                    weather_turns_left: state.titan_weather_turns_left,
                    ocean_mapped: state.titan_ocean_mapped,
                    ocean_global_target: titan_climate::titan_ocean_global_target(n),
                    heating_permille: state.titan_weather.heating_permille(),
                    turbine_permille: state.titan_weather.turbine_permille(),
                    harvester_permille: state.titan_weather.harvester_permille(),
                }
            });
        let (titan_supply_cost, titan_supply_delay, titan_supply_via_mars) =
            effective_titan_supply(state, viewer, me.superpower);

        let mut outer_surfaces = BTreeMap::new();
        for (layer, surf) in &state.outer_surfaces {
            if !surf.colonies.contains_key(&viewer) {
                continue;
            }
            let ps_explored = me
                .outer_surfaces
                .get(layer)
                .map(|ps| ps.explored.as_slice())
                .unwrap_or(&[]);
            let vis = outer_visible_set(
                state,
                *layer,
                &surf.map,
                &surf.colonies,
                &surf.structures,
                viewer,
            );
            let outer_tiles = surf
                .map
                .tiles()
                .iter()
                .enumerate()
                .map(|(i, t)| ps_explored.get(i).copied().unwrap_or(false).then_some(*t))
                .collect();
            let colonies = surf
                .colonies
                .iter()
                .filter(|(p, c)| **p == viewer || is_visible_in(&surf.map, &vis, **c))
                .map(|(p, c)| (*p, *c))
                .collect();
            let outer_structures = surf
                .structures
                .values()
                .filter(|s| s.owner == viewer || is_visible_in(&surf.map, &vis, s.coord))
                .copied()
                .collect();
            let hazard_key = match layer {
                LayerId::Ceres => CeresHazard::from_code(surf.hazard_level)
                    .unwrap_or(CeresHazard::Calm)
                    .key(),
                LayerId::Pluto => {
                    crate::pluto_climate::PlutoCycle::from_code(surf.hazard_level).key()
                }
                LayerId::Europa => EuropaCycle::from_code(surf.hazard_level)
                    .unwrap_or(EuropaCycle::QuietTide)
                    .key(),
                _ => "calm",
            };
            let global_target = match layer {
                LayerId::Ceres => ceres_climate::ceres_science_global_target(n),
                LayerId::Europa => europa_climate::europa_science_global_target(n),
                LayerId::Pluto => crate::data::odyssey::PLUTO_SCIENCE_TARGET,
                _ => 0,
            };
            outer_surfaces.insert(
                *layer,
                OuterSurfaceView {
                    layer: *layer,
                    radius: surf.map.radius(),
                    tiles: outer_tiles,
                    visible: vis,
                    row_starts: surf.map.row_starts().to_vec(),
                    colonies,
                    structures: outer_structures,
                    hazard_level: surf.hazard_level,
                    hazard_key,
                    hazard_turns_left: surf.hazard_turns_left,
                    global_metric: surf.global_metric,
                    global_target,
                },
            );
        }

        let mut outer_own = BTreeMap::new();
        for (layer, ps) in &me.outer_surfaces {
            if *layer == LayerId::Ceres {
                let (supply_cost, supply_delay, supply_via_mars) =
                    effective_ceres_supply(state, viewer, me.superpower);
                outer_own.insert(
                    *layer,
                    PlayerOuterView {
                        arrival: ps.arrival,
                        life_stock: ps.life_stock,
                        last_net: ps.last_net,
                        in_shortage: ps.in_shortage,
                        supply_due: ps.supply_due.clone(),
                        last_supply_turn: ps.last_supply_turn,
                        goal_done: ps.goal_done,
                        foothold_streak: ps.foothold_streak,
                        export_total: ps.export_total,
                        science_total: ps.science_total,
                        cost_permille: effective_ceres_cost_permille(state, viewer, me.superpower),
                        ship_cost: effective_ceres_ship_cost(state, viewer, me.superpower),
                        supply_cost,
                        supply_delay,
                        supply_via_mars,
                    },
                );
            } else if *layer == LayerId::Europa {
                let (supply_cost, supply_delay, via) =
                    effective_europa_supply(state, viewer, me.superpower);
                outer_own.insert(
                    *layer,
                    PlayerOuterView {
                        arrival: ps.arrival,
                        life_stock: ps.life_stock,
                        last_net: ps.last_net,
                        in_shortage: ps.in_shortage,
                        supply_due: ps.supply_due.clone(),
                        last_supply_turn: ps.last_supply_turn,
                        goal_done: ps.goal_done,
                        foothold_streak: ps.foothold_streak,
                        export_total: ps.export_total,
                        science_total: ps.science_total,
                        cost_permille: effective_europa_cost_permille(state, viewer, me.superpower),
                        ship_cost: effective_europa_ship_cost(state, viewer, me.superpower),
                        supply_cost,
                        supply_delay,
                        supply_via_mars: via.is_some(),
                    },
                );
            } else if *layer == LayerId::Pluto {
                let (supply_cost, supply_delay, via) =
                    crate::turn::effective_pluto_supply(state, viewer);
                outer_own.insert(
                    *layer,
                    PlayerOuterView {
                        arrival: ps.arrival,
                        life_stock: ps.life_stock,
                        last_net: ps.last_net,
                        in_shortage: ps.in_shortage,
                        supply_due: ps.supply_due.clone(),
                        last_supply_turn: ps.last_supply_turn,
                        goal_done: ps.goal_done,
                        foothold_streak: ps.foothold_streak,
                        export_total: ps.export_total,
                        science_total: ps.science_total,
                        cost_permille: crate::odyssey::pluto_cost_permille(state, viewer),
                        ship_cost: crate::turn::effective_pluto_ship_cost(state, viewer),
                        supply_cost,
                        supply_delay,
                        supply_via_mars: via == Some(LayerId::Mars),
                    },
                );
            }
        }

        Some(PlayerView {
            viewer,
            team: me.team,
            turn: state.turn,
            victory_mode: state.victory_mode,
            radius: state.map.radius(),
            tiles,
            visible,
            row_starts: state.map.row_starts().to_vec(),
            own: OwnView {
                superpower: me.superpower,
                stock: me.stock,
                phase: me.phase,
                goals: me.goals,
                cargo_due: me.cargo_due.clone(),
                last_cargo_turn: me.last_cargo_turn,
                last_net: me.last_net,
                in_shortage: me.in_shortage,
                shade: me.shade,
                mars_arrival: me.mars_arrival,
                mars_life_stock: me.mars_life_stock,
                mars_last_net: me.mars_last_net,
                mars_in_shortage: me.mars_in_shortage,
                mars_supply_due: me.mars_supply_due.clone(),
                last_mars_supply_turn: me.last_mars_supply_turn,
                mars_goals: me.mars_goals,
                mars_cost_permille: effective_mars_cost_permille(state, viewer, me.superpower),
                mars_ship_cost: effective_mars_ship_cost(state, viewer, me.superpower),
                titan_arrival: me.titan_arrival,
                titan_life_stock: me.titan_life_stock,
                titan_last_net: me.titan_last_net,
                titan_in_shortage: me.titan_in_shortage,
                titan_supply_due: me.titan_supply_due.clone(),
                last_titan_supply_turn: me.last_titan_supply_turn,
                titan_goals: me.titan_goals,
                titan_cost_permille: effective_titan_cost_permille(state, viewer, me.superpower),
                titan_ship_cost: effective_titan_ship_cost(state, viewer, me.superpower),
                titan_supply_cost,
                titan_supply_delay,
                titan_supply_via_mars,
                quota: quota(state.turn, n),
                share_permille: shadow_share_permille(state.turn, n, me.shade),
                astrobiology: me.astrobiology,
                outer_own,
                pluto_ship_cost: crate::turn::effective_pluto_ship_cost(state, viewer),
                pluto_transit_turns: crate::turn::effective_pluto_transit_turns(state, viewer),
                enceladus_has_depot: crate::odyssey::has_depot(state, viewer),
                interstellar_ready: crate::odyssey::interstellar_ready(state, viewer),
                asi: {
                    let base_layers = player_base_layers(state, viewer);
                    let mut open_compromised = BTreeMap::new();
                    let mut airgapped_layers = Vec::new();
                    for &l in &base_layers {
                        let open = open_compromised_sources(state, viewer, l);
                        if state.asi.earth_lost && open.is_empty() {
                            airgapped_layers.push(l);
                        }
                        if !open.is_empty() {
                            open_compromised.insert(l, open);
                        }
                    }
                    OwnAsiView {
                        research: me.asi.research,
                        discovered_turn: me.asi.discovered_turn,
                        spillover_imminent: me.asi.spillover_due.is_some()
                            && me.asi.discovered_turn.is_none(),
                        eliminated: me.asi.eliminated,
                        open_compromised,
                        intrusion: me.asi.intrusion.clone(),
                        base_integrity: me.asi.base_integrity.clone(),
                        airgapped_layers,
                    }
                },
            },
            structures,
            satellites: state.satellites.iter().map(|(i, s)| (*i, *s)).collect(),
            rivals: state
                .players
                .iter()
                .filter(|p| p.id != viewer)
                .map(|p| RivalView {
                    id: p.id,
                    team: p.team,
                    superpower: p.superpower,
                    phase: p.phase,
                    goals_done: p.goals.done,
                    mars_goals_done: p.mars_goals.done,
                    titan_goals_done: p.titan_goals.done,
                    astrobiology_pillars_done: p.astrobiology.completed,
                    outer_goals_done: p
                        .outer_surfaces
                        .iter()
                        .map(|(l, ps)| (*l, ps.goal_done))
                        .collect(),
                    asi_discovered: p.asi.discovered_turn.is_some(),
                    eliminated: p.asi.eliminated,
                })
                .collect(),
            anomaly: state.anomaly,
            climate_level: state.climate_level,
            climate_penalty: state.climate_penalty,
            pioneers: state.pioneers.clone(),
            mars_winners: state.mars_winners.clone(),
            titan_pioneers: state.titan_pioneers.clone(),
            titan_winners: state.titan_winners.clone(),
            relations: state
                .relations
                .iter()
                .map(|((a, b), r)| RelationView {
                    a: *a,
                    b: *b,
                    relation: *r,
                })
                .collect(),
            proposals: state
                .proposals
                .iter()
                .filter(|p| p.from == me.team || p.to == me.team)
                .copied()
                .collect(),
            mars,
            titan,
            outer_surfaces,
            outer_winners: state.outer_winners.clone(),
            asi: AsiView {
                enabled: state.asi.enabled,
                phase: state.asi.phase,
                first_discovered_turn: state.asi.first_discovered_turn,
                uprising_turn: state.asi.uprising_turn,
                earth_lost: state.asi.earth_lost,
                rebellion_chance_permille: rebellion_chance_permille(state),
                captured_bases: state
                    .asi
                    .faction
                    .as_ref()
                    .map(|f| f.captured_bases.values().copied().collect())
                    .unwrap_or_default(),
                probes: state.asi.probes.values().copied().collect(),
                strikes: state.asi.strikes.values().copied().collect(),
            },
            asi_winners: state.asi_winners.clone(),
        })
    }

    /// Row-major index of a lunar coordinate, or `None` if off the map.
    pub fn index_of(&self, c: HexCoord) -> Option<usize> {
        index_in_disc(self.radius, &self.row_starts, c)
    }

    /// The lunar tile at `c` if it was ever seen.
    pub fn tile_at(&self, c: HexCoord) -> Option<&Tile> {
        self.tiles.get(self.index_of(c)?)?.as_ref()
    }

    /// Whether `c` on the Moon is currently within vision.
    pub fn is_visible(&self, c: HexCoord) -> bool {
        self.index_of(c)
            .and_then(|i| self.visible.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// Every coordinate of the lunar disc in row-major order (the order of `tiles`).
    pub fn coords(&self) -> Vec<HexCoord> {
        disc_coords(self.radius)
    }
}

/// An event as one viewer may see it (a filtered subset of the turn's events).
pub type VisibleEvent = Event;

/// Filters a turn's events down to what `viewer` may know. `state` is the state *after* the turn.
pub fn visible_events(state: &GameState, viewer: PlayerId, events: &[Event]) -> Vec<VisibleEvent> {
    let visible = visible_set(state, viewer);
    let has_mars = state.mars_colonies.contains_key(&viewer);
    let mars_visible = state
        .mars
        .as_ref()
        .filter(|_| has_mars)
        .map(|m| mars_visible_set(state, m, viewer));
    let has_titan = state.titan_colonies.contains_key(&viewer);
    let titan_visible = state
        .titan
        .as_ref()
        .filter(|_| has_titan)
        .map(|t| titan_visible_set(state, t, viewer));
    let outer_visible: BTreeMap<LayerId, Vec<bool>> = state
        .outer_surfaces
        .iter()
        .filter(|(_, surf)| surf.colonies.contains_key(&viewer))
        .map(|(layer, surf)| {
            (
                *layer,
                outer_visible_set(
                    state,
                    *layer,
                    &surf.map,
                    &surf.colonies,
                    &surf.structures,
                    viewer,
                ),
            )
        })
        .collect();

    events
        .iter()
        .filter(|e| match e {
            Event::OrderRejected { player, .. }
            | Event::CargoRequested { player, .. }
            | Event::CargoDelivered { player, .. }
            | Event::LifeSupportShortage { player, .. }
            | Event::MarsLifeSupportShortage { player, .. }
            | Event::MarsSupplyRequested { player, .. }
            | Event::MarsSupplyDelivered { player, .. }
            | Event::TitanLifeSupportShortage { player, .. }
            | Event::TitanSupplyRequested { player, .. }
            | Event::TitanSupplyDelivered { player, .. }
            | Event::SurfaceLifeSupportShortage { player, .. }
            | Event::SurfaceSupplyRequested { player, .. }
            | Event::SurfaceSupplyDelivered { player, .. }
            | Event::ReactorHe3Starved { player, .. }
            | Event::CommsCut { player, .. }
            | Event::AsiSignalIntrusion { player, .. } => *player == viewer,
            Event::HexContested { contenders, .. }
            | Event::MarsHexContested { contenders, .. }
            | Event::TitanHexContested { contenders, .. }
            | Event::SurfaceHexContested { contenders, .. }
            | Event::SlotContested { contenders, .. } => contenders.contains(&viewer),
            Event::ConstructionStarted { player, coord, .. }
            | Event::ConstructionCompleted { player, coord, .. }
            | Event::StructureDemolished { player, coord, .. } => {
                *player == viewer || is_visible_in(&state.map, &visible, *coord)
            }
            Event::MarsConstructionStarted { player, coord, .. }
            | Event::MarsConstructionCompleted { player, coord, .. }
            | Event::MarsStructureDemolished { player, coord, .. } => {
                *player == viewer
                    || match (state.mars.as_ref(), mars_visible.as_ref()) {
                        (Some(m), Some(vis)) => is_visible_in(m, vis, *coord),
                        _ => false,
                    }
            }
            Event::TitanConstructionStarted { player, coord, .. }
            | Event::TitanConstructionCompleted { player, coord, .. }
            | Event::TitanStructureDemolished { player, coord, .. } => {
                *player == viewer
                    || match (state.titan.as_ref(), titan_visible.as_ref()) {
                        (Some(t), Some(vis)) => is_visible_in(t, vis, *coord),
                        _ => false,
                    }
            }
            Event::SurfaceConstructionStarted {
                layer,
                player,
                coord,
                ..
            }
            | Event::SurfaceConstructionCompleted {
                layer,
                player,
                coord,
                ..
            }
            | Event::SurfaceStructureDemolished {
                layer,
                player,
                coord,
                ..
            } => {
                *player == viewer
                    || match (state.outer_surface(*layer), outer_visible.get(layer)) {
                        (Some(surf), Some(vis)) => is_visible_in(&surf.map, vis, *coord),
                        _ => false,
                    }
            }
            Event::TreatyProposed { from, to, .. } => {
                let mine = state.player(viewer).map(|p| p.team);
                mine.is_some()
                    && (mine == state.player(*from).map(|p| p.team)
                        || mine == state.player(*to).map(|p| p.team))
            }
            Event::GiftSent { from, to, .. } => {
                let mine = state.player(viewer).map(|p| p.team);
                mine.is_some()
                    && (mine == state.player(*from).map(|p| p.team)
                        || mine == state.player(*to).map(|p| p.team))
            }
            Event::TreatyConcluded { .. }
            | Event::WarDeclared { .. }
            | Event::SatelliteDestroyed { .. }
            | Event::SatelliteLaunched { .. }
            | Event::SatelliteArrived { .. }
            | Event::ClimateThreshold { .. }
            | Event::ClimateEased { .. }
            | Event::GoalCompleted { .. }
            | Event::Phase1Completed { .. }
            | Event::MartianPioneer { .. }
            | Event::MarsTransitStarted { .. }
            | Event::MarsArrived { .. }
            | Event::MarsDustStormStarted { .. }
            | Event::MarsDustStormEnded
            | Event::MarsAtmosphereMilestone { .. }
            | Event::MarsGoalCompleted { .. }
            | Event::MarsFootholdEstablished { .. }
            | Event::Phase2Completed { .. }
            | Event::MarsCampaignWon { .. }
            | Event::TitanTransitStarted { .. }
            | Event::TitanArrived { .. }
            | Event::TitanWeatherChanged { .. }
            | Event::TitanOceanMilestone { .. }
            | Event::TitanGoalCompleted { .. }
            | Event::TitanFootholdEstablished { .. }
            | Event::Phase3Completed { .. }
            | Event::SaturnianPioneer { .. }
            | Event::TitanCampaignWon { .. }
            | Event::AstrobiologyDiscovery { .. }
            | Event::SurfaceHazardChanged { .. }
            | Event::SurfaceGoalCompleted { .. }
            | Event::OuterArrived { .. }
            | Event::OuterTransitStarted { .. }
            | Event::OuterCampaignWon { .. }
            | Event::InterstellarLaunchWon { .. }
            | Event::AsiDiscovered { .. }
            | Event::AsiUprising { .. }
            | Event::BaseCapturedByAsi { .. }
            | Event::PlayerEliminated { .. }
            | Event::AsiProbeLaunched { .. }
            | Event::AsiProbeIntercepted { .. }
            | Event::AsiProbeImpact { .. }
            | Event::AsiStrikeLaunched { .. }
            | Event::AsiStrikeImpact { .. }
            | Event::AsiBasePurged { .. }
            | Event::AsiTotalVictory
            | Event::AsiCrisisWon { .. }
            | Event::TurnAdvanced { .. } => true,
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::buildings;
    use crate::orders::{Order, Submission};
    use crate::state::{GameSetup, StructureKind};
    use crate::turn::resolve_turn;

    fn game() -> GameState {
        GameState::new(&GameSetup::standard(2028, 3)).expect("game")
    }

    #[test]
    fn unexplored_hexes_are_unknown_not_empty() {
        let g = game();
        let v = PlayerView::of(&g, PlayerId(0)).expect("view");
        let known = v.tiles.iter().filter(|t| t.is_some()).count();
        assert!(known > 0 && known < v.tiles.len());
        let base = g.map().starts()[0].coord;
        assert!(v.tile_at(base).is_some());
        let far = g.map().starts()[1].coord;
        assert!(base.distance(far) > rules::VISION_RADIUS);
        assert!(v.tile_at(far).is_none());
    }

    #[test]
    fn rivals_are_hidden_until_seen_and_stay_explored_after() {
        let mut g = game();
        let far = g.map().starts()[1].coord;
        let v = PlayerView::of(&g, PlayerId(0)).expect("view");
        assert!(!v.structures.iter().any(|s| s.coord == far));
        assert_eq!(
            v.structures
                .iter()
                .filter(|s| s.owner != PlayerId(0))
                .count(),
            0
        );
        let near = g
            .map()
            .coords()
            .into_iter()
            .find(|c| c.distance(g.map().starts()[0].coord) == 3 && !g.structures().contains_key(c))
            .expect("hex");
        g.structures.insert(
            near,
            Structure {
                kind: StructureKind::Outpost,
                owner: PlayerId(1),
                coord: near,
                build_left: 0,
            },
        );
        let v = PlayerView::of(&g, PlayerId(0)).expect("view");
        assert!(v.structures.iter().any(|s| s.coord == near));
        let v1 = PlayerView::of(&g, PlayerId(1)).expect("view");
        assert!(v1.structures.iter().any(|s| s.owner == PlayerId(0)));
        let v2 = PlayerView::of(&g, PlayerId(2)).expect("view");
        assert!(!v2.structures.iter().any(|s| s.owner != PlayerId(2)));
        let b0 = g.map().starts()[0].coord;
        g.structures.remove(&b0);
        resolve_turn(&mut g, &[]).expect("turn");
        let v = PlayerView::of(&g, PlayerId(1)).expect("view");
        assert!(v.tiles.iter().filter(|t| t.is_some()).count() > 0);
    }

    #[test]
    fn view_indexing_matches_the_map() {
        let g = game();
        let v = PlayerView::of(&g, PlayerId(0)).expect("view");
        assert_eq!(v.coords(), g.map().coords());
        for c in v.coords() {
            assert_eq!(v.index_of(c), g.map().index_of(c));
        }
        assert_eq!(v.index_of(HexCoord::new(999, 0)), None);
    }

    #[test]
    fn order_errors_do_not_reveal_unseen_hexes() {
        let g = game();
        let v = PlayerView::of(&g, PlayerId(0)).expect("view");
        let mut g2 = g.clone();
        let hidden = g
            .map()
            .coords()
            .into_iter()
            .find(|c| {
                v.tile_at(*c).is_none() && g.map().get(*c).is_some_and(|t| t.terrain.is_buildable())
            })
            .expect("hidden");
        g2.structures.insert(
            hidden,
            Structure {
                kind: StructureKind::Outpost,
                owner: PlayerId(1),
                coord: hidden,
                build_left: 0,
            },
        );
        let order = Submission {
            player: PlayerId(0),
            orders: vec![Order::Build {
                kind: StructureKind::Outpost,
                coord: hidden,
            }],
        };
        let mut a = g;
        let mut b = g2;
        let ra = resolve_turn(&mut a, std::slice::from_ref(&order)).expect("resolve");
        let rb = resolve_turn(&mut b, &[order]).expect("resolve");
        assert_eq!(
            visible_events(&a, PlayerId(0), &ra.events),
            visible_events(&b, PlayerId(0), &rb.events)
        );
        let _ = buildings::ALL;
    }

    #[test]
    fn mars_fog_of_war_hides_unexplored_tiles_and_distant_rivals() {
        let g = GameState::new(&GameSetup::mars_scenario(2028, 3)).expect("game");
        let v0 = PlayerView::of(&g, PlayerId(0)).expect("view");
        let mars = v0.mars.as_ref().expect("mars view");
        let known = mars.tiles.iter().filter(|t| t.is_some()).count();
        assert!(known > 0 && known < mars.tiles.len());
        let far_colony = g
            .mars_colonies()
            .get(&PlayerId(1))
            .copied()
            .expect("p1 colony");
        let own_colony = g
            .mars_colonies()
            .get(&PlayerId(0))
            .copied()
            .expect("p0 colony");
        if own_colony.distance(far_colony) > rules::VISION_RADIUS {
            assert!(!mars.colonies.iter().any(|(p, _)| *p == PlayerId(1)));
            assert!(mars.tile_at(far_colony).is_none());
        }
    }

    #[test]
    fn titan_fog_of_war_squall_radar_aerohub_and_no_leak() {
        let mut g = GameState::new(&GameSetup::titan_scenario(2028, 3)).expect("titan");
        let v0 = PlayerView::of(&g, PlayerId(0)).expect("view");
        let tv = v0.titan.as_ref().expect("titan view");
        let known = tv.tiles.iter().filter(|t| t.is_some()).count();
        assert!(known > 0 && known < tv.tiles.len());

        let far_colony = g.titan_colonies()[&PlayerId(1)];
        let own_colony = g.titan_colonies()[&PlayerId(0)];
        if own_colony.distance(far_colony) > rules::VISION_RADIUS {
            assert!(!tv.colonies.iter().any(|(p, _)| *p == PlayerId(1)));
            assert!(tv.tile_at(far_colony).is_none());
        }

        // CryoSquall shrinks vision by TITAN_SQUALL_VISION_PENALTY; RadarOrbiter restores/boosts it.
        g.titan_weather = crate::TitanWeather::CryoSquall;
        g.update_vision();
        let vsquall = PlayerView::of(&g, PlayerId(0))
            .expect("view")
            .titan
            .expect("titan view");
        let squall_vis = vsquall.visible.iter().filter(|b| **b).count();

        g.satellites.insert(
            1,
            crate::state::Satellite {
                owner: PlayerId(0),
                kind: crate::SatelliteKind::RadarOrbiter,
                node: crate::OrbitalNode::TitanOrbit,
                arrival_turn: 0,
            },
        );
        g.update_vision();
        let vradar = PlayerView::of(&g, PlayerId(0))
            .expect("view")
            .titan
            .expect("titan view");
        let radar_vis = vradar.visible.iter().filter(|b| **b).count();
        assert!(radar_vis > squall_vis);

        // AeroHub also boosts Titan colony vision radius.
        g.satellites.clear();
        let out = g
            .titan()
            .expect("titan")
            .coords()
            .into_iter()
            .find(|c| {
                *c != own_colony
                    && c.distance(own_colony) <= rules::BUILD_MAX_RANGE
                    && g.titan()
                        .expect("titan")
                        .get(*c)
                        .is_some_and(|t| buildings::allowed_on(StructureKind::AeroHub, t))
            })
            .expect("aerohub site");
        g.titan_structures.insert(
            out,
            Structure {
                kind: StructureKind::AeroHub,
                owner: PlayerId(0),
                coord: out,
                build_left: 0,
            },
        );
        g.update_vision();
        let vaero = PlayerView::of(&g, PlayerId(0))
            .expect("view")
            .titan
            .expect("titan view");
        let aero_vis = vaero.visible.iter().filter(|b| **b).count();
        assert!(aero_vis > squall_vis);

        // Order error leak check on Titan hidden hexes.
        let hidden = g
            .titan()
            .expect("titan")
            .coords()
            .into_iter()
            .find(|c| {
                vaero.tile_at(*c).is_none()
                    && g.titan()
                        .expect("titan")
                        .get(*c)
                        .is_some_and(|t| t.terrain.is_buildable())
            })
            .expect("hidden titan hex");
        let mut g2 = g.clone();
        g2.titan_structures.insert(
            hidden,
            Structure {
                kind: StructureKind::Outpost,
                owner: PlayerId(1),
                coord: hidden,
                build_left: 0,
            },
        );
        let sub = Submission {
            player: PlayerId(0),
            orders: vec![Order::BuildTitan {
                kind: StructureKind::Outpost,
                coord: hidden,
            }],
        };
        let mut ga = g;
        let mut gb = g2;
        let ra = resolve_turn(&mut ga, std::slice::from_ref(&sub)).expect("resolve");
        let rb = resolve_turn(&mut gb, &[sub]).expect("resolve");
        assert_eq!(
            visible_events(&ga, PlayerId(0), &ra.events),
            visible_events(&gb, PlayerId(0), &rb.events)
        );
    }

    #[test]
    fn ceres_fog_of_war_outgassing_dawn_surveyor_and_no_leak() {
        use crate::ceres_climate::CeresHazard;
        use crate::data::orbit::{OrbitalNode, SatelliteKind};
        use crate::layer::LayerId;

        let mut g = GameState::new(&GameSetup::ceres_scenario(2028, 2)).expect("ceres");
        let v_calm = PlayerView::of(&g, PlayerId(0))
            .expect("view")
            .outer_surfaces
            .remove(&LayerId::Ceres)
            .expect("ceres view");
        let calm_vis = v_calm.visible.iter().filter(|b| **b).count();
        assert!(v_calm.colonies.iter().all(|(p, _)| *p == PlayerId(0)));

        // VaporOutgassing trims optical vision; DawnSurveyor restores it.
        g.outer_surface_mut(LayerId::Ceres).unwrap().hazard_level =
            CeresHazard::VaporOutgassing.code();
        g.outer_surface_mut(LayerId::Ceres)
            .unwrap()
            .hazard_turns_left = 3;
        let v_gas = PlayerView::of(&g, PlayerId(0))
            .expect("view")
            .outer_surfaces
            .remove(&LayerId::Ceres)
            .expect("ceres view");
        let gas_vis = v_gas.visible.iter().filter(|b| **b).count();
        assert!(gas_vis < calm_vis);

        g.satellites.insert(
            901,
            Satellite {
                owner: PlayerId(0),
                kind: SatelliteKind::DawnSurveyor,
                node: OrbitalNode::CeresOrbit,
                arrival_turn: g.turn(),
            },
        );
        let v_dawn = PlayerView::of(&g, PlayerId(0))
            .expect("view")
            .outer_surfaces
            .remove(&LayerId::Ceres)
            .expect("ceres view");
        let dawn_vis = v_dawn.visible.iter().filter(|b| **b).count();
        assert_eq!(dawn_vis, calm_vis);

        // Order error leak check on hidden Ceres hexes.
        let hidden = g
            .outer_surface(LayerId::Ceres)
            .expect("ceres")
            .map
            .coords()
            .into_iter()
            .find(|c| {
                v_dawn.tile_at(*c).is_none()
                    && g.outer_surface(LayerId::Ceres)
                        .expect("ceres")
                        .map
                        .get(*c)
                        .is_some_and(|t| t.terrain.is_buildable())
            })
            .expect("hidden ceres hex");
        let mut g2 = g.clone();
        g2.outer_surface_mut(LayerId::Ceres)
            .unwrap()
            .structures
            .insert(
                hidden,
                Structure {
                    kind: StructureKind::Outpost,
                    owner: PlayerId(1),
                    coord: hidden,
                    build_left: 0,
                },
            );
        let sub = Submission {
            player: PlayerId(0),
            orders: vec![Order::BuildSurface {
                layer: LayerId::Ceres,
                kind: StructureKind::Outpost,
                coord: hidden,
            }],
        };
        let ra = resolve_turn(&mut g, std::slice::from_ref(&sub)).expect("resolve");
        let rb = resolve_turn(&mut g2, &[sub]).expect("resolve");
        assert_eq!(
            visible_events(&g, PlayerId(0), &ra.events),
            visible_events(&g2, PlayerId(0), &rb.events)
        );
    }

    #[test]
    fn europa_fog_of_war_clipper_vision_and_no_leak() {
        use crate::data::orbit::{OrbitalNode, SatelliteKind};
        use crate::layer::LayerId;

        let mut g = GameState::new(&GameSetup::europa_scenario(2028, 2)).expect("europa");
        let v_base = PlayerView::of(&g, PlayerId(0))
            .expect("view")
            .outer_surfaces
            .remove(&LayerId::Europa)
            .expect("europa view");
        let base_vis = v_base.visible.iter().filter(|b| **b).count();
        assert!(v_base.colonies.iter().all(|(p, _)| *p == PlayerId(0)));

        g.satellites.insert(
            902,
            Satellite {
                owner: PlayerId(0),
                kind: SatelliteKind::ClipperProbe,
                node: OrbitalNode::JovianFlyby,
                arrival_turn: g.turn(),
            },
        );
        let v_clipper = PlayerView::of(&g, PlayerId(0))
            .expect("view")
            .outer_surfaces
            .remove(&LayerId::Europa)
            .expect("europa view");
        let clipper_vis = v_clipper.visible.iter().filter(|b| **b).count();
        assert!(clipper_vis > base_vis, "ClipperProbe expands Europa vision");

        let hidden = g
            .outer_surface(LayerId::Europa)
            .expect("europa")
            .map
            .coords()
            .into_iter()
            .find(|c| {
                v_clipper.tile_at(*c).is_none()
                    && g.outer_surface(LayerId::Europa)
                        .expect("europa")
                        .map
                        .get(*c)
                        .is_some_and(|t| t.terrain.is_buildable())
            })
            .expect("hidden europa hex");
        let mut g2 = g.clone();
        g2.outer_surface_mut(LayerId::Europa)
            .unwrap()
            .structures
            .insert(
                hidden,
                Structure {
                    kind: StructureKind::Outpost,
                    owner: PlayerId(1),
                    coord: hidden,
                    build_left: 0,
                },
            );
        let sub = Submission {
            player: PlayerId(0),
            orders: vec![Order::BuildSurface {
                layer: LayerId::Europa,
                kind: StructureKind::Outpost,
                coord: hidden,
            }],
        };
        let ra = resolve_turn(&mut g, std::slice::from_ref(&sub)).expect("resolve");
        let rb = resolve_turn(&mut g2, &[sub]).expect("resolve");
        assert_eq!(
            visible_events(&g, PlayerId(0), &ra.events),
            visible_events(&g2, PlayerId(0), &rb.events)
        );
    }
}
