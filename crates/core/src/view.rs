//! What one seat may know: [`PlayerView`] and the per-viewer event filter (fog of war).
//!
//! Guests only ever receive this (decision log 2026-11-29). Rules:
//! * a hex is *explored* once any own structure has seen it (vision radius around own structures);
//!   unexplored hexes are `None`, never "empty";
//! * rivals' structures are shown only on hexes the viewer currently sees;
//! * orbit is public (satellites of everyone are listed), goal completions and the climate are public,
//!   streak counters and stockpiles of rivals are not;
//! * order errors never reveal hidden hexes because build range never exceeds vision (checked at compile time).

use crate::climate::{quota, shadow_share_permille};
use crate::data::rules;
use crate::data::superpowers::Superpower;
use crate::diplomacy::{Proposal, Relation};
use crate::goals::{GoalId, GoalProgress, PlayerPhase};
use crate::hex::HexCoord;
use crate::ids::{PlayerId, TeamId};
use crate::map::Tile;
use crate::resources::Stock;
use crate::state::{GameState, Satellite, Structure};
use crate::turn::Event;

/// The viewer's own private data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnView {
    /// Chosen superpower.
    pub superpower: Superpower,
    /// Stockpile.
    pub stock: Stock,
    /// Campaign phase.
    pub phase: PlayerPhase,
    /// Full goal progress.
    pub goals: GoalProgress,
    /// Earth cargo delivery turns in flight.
    pub cargo_due: Vec<u32>,
    /// Last turn cargo arrived.
    pub last_cargo_turn: Option<u32>,
    /// Net balance of the last turn.
    pub last_net: Stock,
    /// Whether life support ran dry last turn.
    pub in_shortage: bool,
    /// Active shade contributed last turn.
    pub shade: i64,
    /// Consecutive turns the Mars foothold conditions held.
    pub mars_streak: u8,
    /// Turn the Mars foothold (the Phase 2 goal) was established.
    pub mars_foothold: Option<u32>,
    /// Shade needed from each player this turn.
    pub quota: i64,
    /// Share of the quota in permille.
    pub share_permille: i64,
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
    /// Turn each goal was completed (the public race).
    pub goals_done: [Option<u32>; GoalId::COUNT],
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

/// The Mars layer as seen by a player whose colony ship has arrived (nothing before that).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarsView {
    /// Radius of the Mars surface.
    pub radius: u32,
    /// All tiles, row-major (the stub layer has no fog of war).
    pub tiles: Vec<Tile>,
    /// Every colony founded so far (public).
    pub colonies: Vec<(PlayerId, HexCoord)>,
    /// Every structure on Mars (public, like the colonies).
    pub structures: Vec<Structure>,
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
    /// Map radius.
    pub radius: u32,
    /// Tiles indexed like the map; `None` = never seen.
    pub tiles: Vec<Option<Tile>>,
    /// Whether the hex is currently within vision.
    pub visible: Vec<bool>,
    /// Row-major start index of each map row (to index `tiles` without the full map).
    pub row_starts: Vec<u32>,
    /// Own data.
    pub own: OwnView,
    /// Own structures plus rivals' on visible hexes, ordered by coordinate.
    pub structures: Vec<Structure>,
    /// All satellites (orbit is public), ordered by id.
    pub satellites: Vec<(u32, Satellite)>,
    /// Everyone else.
    pub rivals: Vec<RivalView>,
    /// Climate anomaly.
    pub anomaly: i64,
    /// Disaster level.
    pub climate_level: u8,
    /// Credits income reduction in permille.
    pub climate_penalty: i64,
    /// Who unlocked Mars first.
    pub pioneers: Vec<PlayerId>,
    /// Every relation that differs from the default `Peace` (public).
    pub relations: Vec<RelationView>,
    /// Open treaty proposals made by or to the viewer's team.
    pub proposals: Vec<Proposal>,
    /// The Mars layer, once the viewer's colony ship arrived.
    pub mars: Option<MarsView>,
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

fn is_visible(state: &GameState, visible: &[bool], c: HexCoord) -> bool {
    state
        .map
        .index_of(c)
        .and_then(|i| visible.get(i))
        .copied()
        .unwrap_or(false)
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
            .filter(|s| s.owner == viewer || is_visible(state, &visible, s.coord))
            .copied()
            .collect();
        let n = state.players.len();
        Some(PlayerView {
            viewer,
            team: me.team,
            turn: state.turn,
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
                mars_streak: me.mars_streak,
                mars_foothold: me.mars_foothold,
                quota: quota(state.turn, n),
                share_permille: shadow_share_permille(state.turn, n, me.shade),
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
                })
                .collect(),
            anomaly: state.anomaly,
            climate_level: state.climate_level,
            climate_penalty: state.climate_penalty,
            pioneers: state.pioneers.clone(),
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
            mars: state
                .mars
                .as_ref()
                .filter(|_| state.mars_colonies.contains_key(&viewer))
                .map(|m| MarsView {
                    radius: m.radius(),
                    tiles: m.tiles().to_vec(),
                    colonies: state.mars_colonies.iter().map(|(p, c)| (*p, *c)).collect(),
                    structures: state.mars_structures.values().copied().collect(),
                }),
        })
    }

    /// Row-major index of a coordinate, or `None` if off the map.
    pub fn index_of(&self, c: HexCoord) -> Option<usize> {
        let rr = i32::try_from(self.radius).ok()?;
        if c.r < -rr || c.r > rr {
            return None;
        }
        let qmin = (-rr).max(-rr - c.r);
        let qmax = rr.min(rr - c.r);
        if c.q < qmin || c.q > qmax {
            return None;
        }
        let start = *self.row_starts.get(usize::try_from(c.r + rr).ok()?)?;
        Some(start as usize + usize::try_from(c.q - qmin).ok()?)
    }

    /// The tile at `c` if it was ever seen.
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

    /// Every coordinate of the map disc in row-major order (the order of `tiles`).
    pub fn coords(&self) -> Vec<HexCoord> {
        let rr = i32::try_from(self.radius).unwrap_or(0);
        let mut out = Vec::with_capacity(self.tiles.len());
        for r in -rr..=rr {
            for q in (-rr).max(-rr - r)..=rr.min(rr - r) {
                out.push(HexCoord::new(q, r));
            }
        }
        out
    }
}

/// An event as one viewer may see it (a filtered subset of the turn's events).
pub type VisibleEvent = Event;

/// Filters a turn's events down to what `viewer` may know. `state` is the state *after* the turn.
pub fn visible_events(state: &GameState, viewer: PlayerId, events: &[Event]) -> Vec<VisibleEvent> {
    let visible = visible_set(state, viewer);
    events
        .iter()
        .filter(|e| match e {
            Event::OrderRejected { player, .. }
            | Event::CargoRequested { player, .. }
            | Event::CargoDelivered { player, .. }
            | Event::LifeSupportShortage { player, .. } => *player == viewer,
            Event::HexContested { contenders, .. } | Event::SlotContested { contenders, .. } => {
                contenders.contains(&viewer)
            }
            Event::ConstructionStarted { player, coord, .. }
            | Event::ConstructionCompleted { player, coord, .. }
            | Event::StructureDemolished { player, coord, .. } => {
                *player == viewer || is_visible(state, &visible, *coord)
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
            | Event::MarsConstructionStarted { .. }
            | Event::MarsConstructionCompleted { .. }
            | Event::MarsFootholdEstablished { .. }
            | Event::MarsArrived { .. }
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
        // Bring a rival structure into player 0's sight.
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
        // Vision is symmetric at distance 3 (< radius 4): player 1 sees player 0's base, player 2 sees neither.
        let v1 = PlayerView::of(&g, PlayerId(1)).expect("view");
        assert!(v1.structures.iter().any(|s| s.owner == PlayerId(0)));
        let v2 = PlayerView::of(&g, PlayerId(2)).expect("view");
        assert!(!v2.structures.iter().any(|s| s.owner != PlayerId(2)));
        // Exploration persists once seen.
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
    fn views_are_deterministic_and_private() {
        let g = game();
        let a = PlayerView::of(&g, PlayerId(0)).expect("view");
        let b = PlayerView::of(&g.clone(), PlayerId(0)).expect("view");
        assert_eq!(a, b);
        assert_eq!(a.rivals.len(), 2);
        assert!(PlayerView::of(&g, PlayerId(9)).is_none());
    }

    #[test]
    fn events_are_filtered_per_viewer() {
        let mut g = game();
        let base0 = g.map().starts()[0].coord;
        let site = g
            .map()
            .coords()
            .into_iter()
            .filter(|c| {
                c.distance(base0) <= 2
                    && !g.structures().contains_key(c)
                    && g.map()
                        .get(*c)
                        .is_some_and(|t| buildings::allowed_on(StructureKind::Outpost, t))
            })
            .min()
            .expect("site");
        let report = resolve_turn(
            &mut g,
            &[Submission {
                player: PlayerId(0),
                orders: vec![
                    Order::Build {
                        kind: StructureKind::Outpost,
                        coord: site,
                    },
                    Order::RequestCargo,
                    Order::Build {
                        kind: StructureKind::Outpost,
                        coord: HexCoord::new(900, 900),
                    },
                ],
            }],
        )
        .expect("turn");
        let mine = visible_events(&g, PlayerId(0), &report.events);
        let theirs = visible_events(&g, PlayerId(1), &report.events);
        assert!(mine
            .iter()
            .any(|e| matches!(e, Event::OrderRejected { .. })));
        assert!(mine
            .iter()
            .any(|e| matches!(e, Event::CargoRequested { .. })));
        assert!(mine
            .iter()
            .any(|e| matches!(e, Event::ConstructionStarted { .. })));
        assert!(!theirs.iter().any(|e| matches!(
            e,
            Event::OrderRejected { .. }
                | Event::CargoRequested { .. }
                | Event::ConstructionStarted { .. }
                | Event::ConstructionCompleted { .. }
        )));
        assert!(theirs
            .iter()
            .any(|e| matches!(e, Event::TurnAdvanced { .. })));
    }

    #[test]
    fn contests_are_visible_only_to_contenders() {
        let g = game();
        let ev = [Event::HexContested {
            coord: HexCoord::ORIGIN,
            contenders: vec![PlayerId(0), PlayerId(1)],
        }];
        assert_eq!(visible_events(&g, PlayerId(0), &ev).len(), 1);
        assert_eq!(visible_events(&g, PlayerId(2), &ev).len(), 0);
    }

    #[test]
    fn rejection_reasons_never_depend_on_hidden_hexes() {
        // Every hex within build range of an own structure is also visible to its owner.
        let g = game();
        let v = visible_set(&g, PlayerId(0));
        for s in g.structures().values().filter(|s| s.owner == PlayerId(0)) {
            for c in s.coord.spiral(rules::BUILD_MAX_RANGE) {
                if g.map().contains(c) {
                    assert!(is_visible(&g, &v, c));
                }
            }
        }
    }
}
