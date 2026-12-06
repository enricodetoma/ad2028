//! Replay-based saves (ADR `docs/adr/0001-serialization.md`).
//!
//! A save is the [`GameSetup`] plus every turn's submissions, as plain text. Loading replays the
//! turns through the real rules, so the loaded state is bit-identical by construction. The final
//! state hash is stored and checked to catch rule drift (a save made under other rules fails).
//! No dependencies, no panics: malformed input yields a keyed [`SaveError`].
//!
//! ```text
//! ad2028-save 13         <- format = RULES_VERSION
//! setup <seed> <radius> <players> <sp0> ... <sp7> <team0> ... <team7> <victory_mode> <kit>  (255 = auto / none)
//! t                      <- starts a turn
//! s <player> <order>...  <- one submission; orders: B<kind>,<q>,<r> X<kind>,<q>,<r> T<kind>,<q>,<r> F<layer>,<kind>,<q>,<r> D<q>,<r> Y<q>,<r> Z<q>,<r> R<layer>,<q>,<r> C U N M V E<layer> K<layer> I L<kind>,<node> P<to>,<kind> A<from> W<on> S<sat> G<to>,<amount>
//! hash <u64>
//! ```

use crate::asi::CommsSource;
use crate::data::kits::{ScenarioKit, VictoryMode};
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::data::rules;
use crate::data::superpowers::Superpower;
use crate::diplomacy::TreatyKind;
use crate::hex::HexCoord;
use crate::ids::PlayerId;
use crate::layer::LayerId;
use crate::orders::{Order, Submission};
use crate::state::{GameSetup, GameState, SetupError, StructureKind};
use crate::turn::{resolve_turn, TurnError, TurnReport};

/// Why a save could not be loaded. Codes, not text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// Not a save or truncated/garbled.
    BadFormat,
    /// Saved under another `RULES_VERSION`.
    VersionMismatch(u32),
    /// The setup no longer produces a game.
    Setup(SetupError),
    /// A stored turn could not be replayed.
    Replay(TurnError),
    /// Replaying produced a different state than the one saved.
    HashMismatch,
}

impl SaveError {
    /// Stable code for the client (`save.<code>` locale keys).
    pub const fn code(self) -> &'static str {
        match self {
            SaveError::BadFormat => "save.bad_format",
            SaveError::VersionMismatch(_) => "save.version_mismatch",
            SaveError::Setup(_) => "save.setup_failed",
            SaveError::Replay(_) => "save.replay_failed",
            SaveError::HashMismatch => "save.hash_mismatch",
        }
    }
}

/// A running game together with the history needed to save it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    setup: GameSetup,
    history: Vec<Vec<Submission>>,
    state: GameState,
}

impl Game {
    /// Starts a new game.
    pub fn new(setup: GameSetup) -> Result<Game, SetupError> {
        Ok(Game {
            state: GameState::new(&setup)?,
            setup,
            history: Vec::new(),
        })
    }

    /// The current state.
    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// The setup the game started from.
    pub fn setup(&self) -> &GameSetup {
        &self.setup
    }

    /// Resolves a turn and records it for saving. A malformed submission set records nothing.
    pub fn resolve(&mut self, submissions: &[Submission]) -> Result<TurnReport, TurnError> {
        let report = resolve_turn(&mut self.state, submissions)?;
        let mut sorted = submissions.to_vec();
        sorted.sort_by_key(|s| s.player);
        self.history.push(sorted);
        Ok(report)
    }

    /// Serialises the game.
    pub fn save(&self) -> String {
        let mut out = format!("ad2028-save {}\n", rules::RULES_VERSION);
        out.push_str(&format!(
            "setup {} {} {}",
            self.setup.seed, self.setup.radius, self.setup.players
        ));
        for sp in &self.setup.superpowers {
            out.push_str(&format!(" {}", sp.map_or(255, |s| s.code())));
        }
        for t in &self.setup.teams {
            out.push_str(&format!(" {}", t.unwrap_or(255)));
        }
        out.push_str(&format!(
            " {} {} {}\n",
            self.setup.victory_mode.code(),
            self.setup.kit.map_or(255, ScenarioKit::code),
            u8::from(self.setup.asi_enabled)
        ));
        for turn in &self.history {
            out.push_str("t\n");
            for sub in turn.iter().filter(|s| !s.orders.is_empty()) {
                out.push_str(&format!("s {}", sub.player.0));
                for o in &sub.orders {
                    out.push(' ');
                    out.push_str(&encode_order(o));
                }
                out.push('\n');
            }
        }
        out.push_str(&format!("hash {}\n", self.state.state_hash()));
        out
    }

    /// Loads a game by replaying its saved turns.
    pub fn load(text: &str) -> Result<Game, SaveError> {
        let mut lines = text.lines();
        let mut head = lines.next().ok_or(SaveError::BadFormat)?.split_whitespace();
        if head.next() != Some("ad2028-save") {
            return Err(SaveError::BadFormat);
        }
        let version: u32 = head
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or(SaveError::BadFormat)?;
        if version != rules::RULES_VERSION {
            return Err(SaveError::VersionMismatch(version));
        }
        let setup = parse_setup(lines.next().ok_or(SaveError::BadFormat)?)?;
        let mut turns: Vec<Vec<Submission>> = Vec::new();
        let mut expected: Option<u64> = None;
        for line in lines {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("t") => turns.push(Vec::new()),
                Some("s") => {
                    let player: u8 = parts
                        .next()
                        .and_then(|p| p.parse().ok())
                        .ok_or(SaveError::BadFormat)?;
                    let orders = parts.map(parse_order).collect::<Option<Vec<_>>>();
                    let sub = Submission {
                        player: PlayerId(player),
                        orders: orders.ok_or(SaveError::BadFormat)?,
                    };
                    turns.last_mut().ok_or(SaveError::BadFormat)?.push(sub);
                }
                Some("hash") => {
                    expected = parts.next().and_then(|h| h.parse().ok());
                    if expected.is_none() {
                        return Err(SaveError::BadFormat);
                    }
                }
                None => {}
                Some(_) => return Err(SaveError::BadFormat),
            }
        }
        let expected = expected.ok_or(SaveError::BadFormat)?;
        let mut game = Game::new(setup).map_err(SaveError::Setup)?;
        for turn in &turns {
            game.resolve(turn).map_err(SaveError::Replay)?;
        }
        if game.state.state_hash() != expected {
            return Err(SaveError::HashMismatch);
        }
        Ok(game)
    }
}

fn encode_order(o: &Order) -> String {
    match o {
        Order::Build { kind, coord } => format!("B{},{},{}", kind.code(), coord.q, coord.r),
        Order::Demolish { coord } => format!("D{},{}", coord.q, coord.r),
        Order::RequestCargo => "C".to_string(),
        Order::SendMarsSupply => "U".to_string(),
        Order::LaunchColonyShip => "M".to_string(),
        Order::BuildMars { kind, coord } => format!("X{},{},{}", kind.code(), coord.q, coord.r),
        Order::DemolishMars { coord } => format!("Y{},{}", coord.q, coord.r),
        Order::SendTitanSupply => "N".to_string(),
        Order::LaunchTitanExpedition => "V".to_string(),
        Order::BuildTitan { kind, coord } => format!("T{},{},{}", kind.code(), coord.q, coord.r),
        Order::DemolishTitan { coord } => format!("Z{},{}", coord.q, coord.r),
        Order::BuildSurface { layer, kind, coord } => {
            format!("F{},{},{},{}", layer.code(), kind.code(), coord.q, coord.r)
        }
        Order::DemolishSurface { layer, coord } => {
            format!("R{},{},{}", layer.code(), coord.q, coord.r)
        }
        Order::LaunchExpedition { target } => format!("E{}", target.code()),
        Order::SendSupply { target } => format!("K{}", target.code()),
        Order::LaunchInterstellarExpedition => "I".to_string(),
        Order::Launch { kind, to } => format!("L{},{}", kind.code(), to.code()),
        Order::ProposeTreaty { to, kind } => format!("P{},{}", to.0, kind.code()),
        Order::AcceptTreaty { from } => format!("A{}", from.0),
        Order::DeclareWar { on } => format!("W{}", on.0),
        Order::Sabotage { satellite } => format!("S{satellite}"),
        Order::GiftCredits { to, amount } => format!("G{},{amount}", to.0),
        Order::CutComms { layer, source } => match source {
            CommsSource::Earth => format!("Q{},0,0,0", layer.code()),
            CommsSource::CapturedBase {
                origin,
                layer: src_layer,
            } => format!("Q{},1,{},{}", layer.code(), origin.0, src_layer.code()),
        },
        Order::InterceptProbe { probe_id } => format!("H{probe_id}"),
        Order::StrikeAsiBase { layer, origin } => format!("O{},{}", layer.code(), origin.0),
    }
}

fn parse_order(tok: &str) -> Option<Order> {
    let (tag, rest) = tok.split_at_checked(1)?;
    let nums: Vec<i64> = if rest.is_empty() {
        Vec::new()
    } else {
        rest.split(',')
            .map(|n| n.parse().ok())
            .collect::<Option<_>>()?
    };
    let n = |i: usize| nums.get(i).copied();
    match (tag, nums.len()) {
        ("B", 3) => Some(Order::Build {
            kind: StructureKind::from_code(u8::try_from(n(0)?).ok()?)?,
            coord: HexCoord::new(i32::try_from(n(1)?).ok()?, i32::try_from(n(2)?).ok()?),
        }),
        ("D", 2) => Some(Order::Demolish {
            coord: HexCoord::new(i32::try_from(n(0)?).ok()?, i32::try_from(n(1)?).ok()?),
        }),
        ("C", 0) => Some(Order::RequestCargo),
        ("U", 0) => Some(Order::SendMarsSupply),
        ("M", 0) => Some(Order::LaunchColonyShip),
        ("X", 3) => Some(Order::BuildMars {
            kind: StructureKind::from_code(u8::try_from(n(0)?).ok()?)?,
            coord: HexCoord::new(i32::try_from(n(1)?).ok()?, i32::try_from(n(2)?).ok()?),
        }),
        ("Y", 2) => Some(Order::DemolishMars {
            coord: HexCoord::new(i32::try_from(n(0)?).ok()?, i32::try_from(n(1)?).ok()?),
        }),
        ("N", 0) => Some(Order::SendTitanSupply),
        ("V", 0) => Some(Order::LaunchTitanExpedition),
        ("T", 3) => Some(Order::BuildTitan {
            kind: StructureKind::from_code(u8::try_from(n(0)?).ok()?)?,
            coord: HexCoord::new(i32::try_from(n(1)?).ok()?, i32::try_from(n(2)?).ok()?),
        }),
        ("Z", 2) => Some(Order::DemolishTitan {
            coord: HexCoord::new(i32::try_from(n(0)?).ok()?, i32::try_from(n(1)?).ok()?),
        }),
        ("F", 4) => Some(Order::BuildSurface {
            layer: LayerId::from_code(u8::try_from(n(0)?).ok()?)?,
            kind: StructureKind::from_code(u8::try_from(n(1)?).ok()?)?,
            coord: HexCoord::new(i32::try_from(n(2)?).ok()?, i32::try_from(n(3)?).ok()?),
        }),
        ("R", 3) => Some(Order::DemolishSurface {
            layer: LayerId::from_code(u8::try_from(n(0)?).ok()?)?,
            coord: HexCoord::new(i32::try_from(n(1)?).ok()?, i32::try_from(n(2)?).ok()?),
        }),
        ("E", 1) => Some(Order::LaunchExpedition {
            target: LayerId::from_code(u8::try_from(n(0)?).ok()?)?,
        }),
        ("K", 1) => Some(Order::SendSupply {
            target: LayerId::from_code(u8::try_from(n(0)?).ok()?)?,
        }),
        ("I", 0) => Some(Order::LaunchInterstellarExpedition),
        ("L", 2) => Some(Order::Launch {
            kind: SatelliteKind::from_code(u8::try_from(n(0)?).ok()?)?,
            to: OrbitalNode::from_code(u8::try_from(n(1)?).ok()?)?,
        }),
        ("P", 2) => Some(Order::ProposeTreaty {
            to: PlayerId(u8::try_from(n(0)?).ok()?),
            kind: TreatyKind::from_code(u8::try_from(n(1)?).ok()?)?,
        }),
        ("A", 1) => Some(Order::AcceptTreaty {
            from: PlayerId(u8::try_from(n(0)?).ok()?),
        }),
        ("W", 1) => Some(Order::DeclareWar {
            on: PlayerId(u8::try_from(n(0)?).ok()?),
        }),
        ("S", 1) => Some(Order::Sabotage {
            satellite: u32::try_from(n(0)?).ok()?,
        }),
        ("G", 2) => Some(Order::GiftCredits {
            to: PlayerId(u8::try_from(n(0)?).ok()?),
            amount: n(1)?,
        }),
        ("Q", 4) => {
            let layer = LayerId::from_code(u8::try_from(n(0)?).ok()?)?;
            let src = match n(1)? {
                0 => CommsSource::Earth,
                1 => CommsSource::CapturedBase {
                    origin: PlayerId(u8::try_from(n(2)?).ok()?),
                    layer: LayerId::from_code(u8::try_from(n(3)?).ok()?)?,
                },
                _ => return None,
            };
            Some(Order::CutComms { layer, source: src })
        }
        ("H", 1) => Some(Order::InterceptProbe {
            probe_id: u32::try_from(n(0)?).ok()?,
        }),
        ("O", 2) => Some(Order::StrikeAsiBase {
            layer: LayerId::from_code(u8::try_from(n(0)?).ok()?)?,
            origin: PlayerId(u8::try_from(n(1)?).ok()?),
        }),
        _ => None,
    }
}

fn parse_setup(line: &str) -> Result<GameSetup, SaveError> {
    let mut p = line.split_whitespace();
    if p.next() != Some("setup") {
        return Err(SaveError::BadFormat);
    }
    let mut num = || -> Result<u64, SaveError> {
        p.next()
            .and_then(|v| v.parse().ok())
            .ok_or(SaveError::BadFormat)
    };
    let seed = num()?;
    let radius = u32::try_from(num()?).map_err(|_| SaveError::BadFormat)?;
    let players = u8::try_from(num()?).map_err(|_| SaveError::BadFormat)?;
    let mut superpowers = [None; rules::MAX_PLAYERS];
    for slot in &mut superpowers {
        let code = u8::try_from(num()?).map_err(|_| SaveError::BadFormat)?;
        *slot = if code == 255 {
            None
        } else {
            Some(Superpower::from_code(code).ok_or(SaveError::BadFormat)?)
        };
    }
    let mut teams = [None; rules::MAX_PLAYERS];
    for slot in &mut teams {
        let code = u8::try_from(num()?).map_err(|_| SaveError::BadFormat)?;
        *slot = (code != 255).then_some(code);
    }
    let vm_code = u8::try_from(num()?).map_err(|_| SaveError::BadFormat)?;
    let victory_mode = VictoryMode::from_code(vm_code).ok_or(SaveError::BadFormat)?;
    let kit_code = u8::try_from(num()?).map_err(|_| SaveError::BadFormat)?;
    let kit = if kit_code == 255 {
        None
    } else {
        Some(ScenarioKit::from_code(kit_code).ok_or(SaveError::BadFormat)?)
    };
    let asi_flag = u8::try_from(num()?).map_err(|_| SaveError::BadFormat)?;
    let asi_enabled = match asi_flag {
        0 => false,
        1 => true,
        _ => return Err(SaveError::BadFormat),
    };
    Ok(GameSetup {
        seed,
        radius,
        players,
        superpowers,
        teams,
        victory_mode,
        kit,
        asi_enabled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::buildings;

    fn played() -> Game {
        let mut g = Game::new(GameSetup::standard(77, 2)).expect("game");
        for t in 0..8 {
            let subs: Vec<Submission> = (0..2u8)
                .map(|p| {
                    let st = g.state();
                    let base = st.map().starts()[usize::from(p)].coord;
                    let mut orders = vec![Order::RequestCargo];
                    if t % 2 == 0 {
                        if let Some(c) = st
                            .map()
                            .coords()
                            .into_iter()
                            .filter(|c| !st.structures().contains_key(c))
                            .filter(|c| {
                                c.distance(base) <= 2
                                    && st.map().get(*c).is_some_and(|x| {
                                        buildings::allowed_on(StructureKind::Outpost, x)
                                    })
                            })
                            .min()
                        {
                            orders.push(Order::Build {
                                kind: StructureKind::Outpost,
                                coord: c,
                            });
                        }
                    }
                    orders.push(Order::Launch {
                        kind: SatelliteKind::SolarShade,
                        to: OrbitalNode::L1,
                    });
                    Submission {
                        player: PlayerId(p),
                        orders,
                    }
                })
                .collect();
            g.resolve(&subs).expect("turn");
        }
        g
    }

    #[test]
    fn round_trip_gives_an_identical_state() {
        let g = played();
        let text = g.save();
        let loaded = Game::load(&text).expect("load");
        assert_eq!(loaded.state(), g.state());
        assert_eq!(loaded.state().state_hash(), g.state().state_hash());
        assert_eq!(loaded.save(), text, "saving again is stable");
    }

    #[test]
    fn mars_scenario_round_trips_identically() {
        let mut g = Game::new(GameSetup::mars_scenario(2028, 2)).expect("mars");
        let site = g.state().mars_colonies()[&PlayerId(0)];
        let hex = site
            .spiral(2)
            .into_iter()
            .find(|c| {
                *c != site
                    && g.state()
                        .mars()
                        .and_then(|m| m.get(*c))
                        .is_some_and(|t| buildings::allowed_on(StructureKind::MoxiePlant, t))
            })
            .expect("hex");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: vec![
                Order::BuildMars {
                    kind: StructureKind::MoxiePlant,
                    coord: hex,
                },
                Order::SendMarsSupply,
            ],
        }])
        .expect("turn");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: vec![Order::DemolishMars { coord: hex }],
        }])
        .expect("demolish");
        let text = g.save();
        let loaded = Game::load(&text).expect("load");
        assert_eq!(loaded.state(), g.state());
        assert_eq!(loaded.state().state_hash(), g.state().state_hash());
    }

    #[test]
    fn titan_scenario_round_trips_identically() {
        let mut g = Game::new(GameSetup::titan_scenario(2028, 2)).expect("titan");
        let site = g.state().titan_colonies()[&PlayerId(0)];
        let hex = site
            .spiral(2)
            .into_iter()
            .find(|c| {
                *c != site
                    && g.state()
                        .titan()
                        .and_then(|m| m.get(*c))
                        .is_some_and(|t| buildings::allowed_on(StructureKind::CryoTurbine, t))
            })
            .expect("hex");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: vec![
                Order::BuildTitan {
                    kind: StructureKind::CryoTurbine,
                    coord: hex,
                },
                Order::SendTitanSupply,
            ],
        }])
        .expect("turn");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: vec![Order::DemolishTitan { coord: hex }],
        }])
        .expect("demolish");
        let text = g.save();
        let loaded = Game::load(&text).expect("load");
        assert_eq!(loaded.state(), g.state());
        assert_eq!(loaded.state().state_hash(), g.state().state_hash());
    }

    #[test]
    fn ceres_scenario_round_trips_identically() {
        let mut g = Game::new(GameSetup::ceres_scenario(2028, 2)).expect("ceres");
        let site = g
            .state()
            .outer_surface(LayerId::Ceres)
            .expect("ceres")
            .colonies[&PlayerId(0)];
        let hex = site
            .spiral(2)
            .into_iter()
            .find(|c| {
                *c != site
                    && g.state()
                        .outer_surface(LayerId::Ceres)
                        .and_then(|s| s.map.get(*c))
                        .is_some_and(|t| buildings::allowed_on(StructureKind::SolarConcentrator, t))
            })
            .expect("hex");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: vec![
                Order::BuildSurface {
                    layer: LayerId::Ceres,
                    kind: StructureKind::SolarConcentrator,
                    coord: hex,
                },
                Order::SendSupply {
                    target: LayerId::Ceres,
                },
            ],
        }])
        .expect("turn");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: vec![Order::DemolishSurface {
                layer: LayerId::Ceres,
                coord: hex,
            }],
        }])
        .expect("demolish");
        let text = g.save();
        let loaded = Game::load(&text).expect("load");
        assert_eq!(loaded.state(), g.state());
        assert_eq!(loaded.state().state_hash(), g.state().state_hash());
    }

    #[test]
    fn explicit_superpowers_survive_the_round_trip() {
        let mut setup = GameSetup::standard(5, 2);
        setup.superpowers[1] = Some(Superpower::Eu);
        let g = Game::new(setup).expect("game");
        let loaded = Game::load(&g.save()).expect("load");
        assert_eq!(loaded.state().players()[1].superpower, Superpower::Eu);
    }

    #[test]
    fn a_save_from_another_rules_version_is_refused() {
        let text = played().save().replacen(
            &format!("ad2028-save {}", rules::RULES_VERSION),
            "ad2028-save 1",
            1,
        );
        assert_eq!(Game::load(&text).err(), Some(SaveError::VersionMismatch(1)));
        assert_eq!(
            SaveError::VersionMismatch(1).code(),
            "save.version_mismatch"
        );
    }

    #[test]
    fn tampering_is_detected_by_the_state_hash() {
        let text = played().save();
        let tampered = text.replacen("setup 77", "setup 78", 1);
        assert!(matches!(
            Game::load(&tampered),
            Err(SaveError::HashMismatch | SaveError::Setup(_) | SaveError::Replay(_))
        ));
    }

    #[test]
    fn malformed_input_returns_an_error_and_never_panics() {
        let good = played().save();
        let mut cases: Vec<String> = vec![
            String::new(),
            "garbage".into(),
            "ad2028-save".into(),
            "ad2028-save x".into(),
            "ad2028-save 4\n".into(),
            "ad2028-save 4\nsetup 1 2".into(),
            "ad2028-save 11\nsetup 1 24 2 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\ns 0 C\nhash 1".into(),
            "ad2028-save 11\nsetup 1 24 2 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nt\ns 0 Zzz\nhash 1".into(),
            "ad2028-save 11\nsetup 1 24 2 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nt\ns 0 B99,1,1\nhash 1".into(),
            "ad2028-save 11\nsetup 1 24 2 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nt\ns 0 L1\nhash 1".into(),
            "ad2028-save 11\nsetup 1 24 2 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nt\nweird\nhash 1".into(),
            "ad2028-save 11\nsetup 1 24 2 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nt\ns 9 C\nhash 1".into(),
            "ad2028-save 11\nsetup 1 24 2 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nt\ns 0 C\nhash x".into(),
            "ad2028-save 11\nsetup 1 24 2 9 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nhash 1".into(),
            "ad2028-save 11\nsetup 1 99999999999 2 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nhash 1".into(),
            "ad2028-save 11\nsetup 1 24 200 0 0 0 0 0 0 0 0 255 255 255 255 255 255 255 255 0 255\nhash 1".into(),
            "\u{1F680}ünï".into(),
        ];
        for i in (0..good.len()).step_by(7) {
            if good.is_char_boundary(i) {
                cases.push(good[..i].to_string());
            }
        }
        for i in (0..good.len()).step_by(31) {
            let mut b = good.clone().into_bytes();
            if let Some(x) = b.get_mut(i) {
                *x = b'#';
            }
            cases.push(String::from_utf8_lossy(&b).into_owned());
        }
        for c in cases {
            if let Ok(g) = Game::load(&c) {
                assert_eq!(
                    g.save().lines().next(),
                    Some(format!("ad2028-save {}", rules::RULES_VERSION).as_str())
                );
            }
        }
    }

    #[test]
    fn a_rejected_submission_set_is_not_recorded() {
        let mut g = Game::new(GameSetup::standard(3, 2)).expect("game");
        let bad = Submission {
            player: PlayerId(9),
            orders: vec![],
        };
        assert!(g.resolve(&[bad]).is_err());
        assert_eq!(g.save().matches("t\n").count(), 0);
    }

    #[test]
    fn outer_surface_order_tokens_round_trip() {
        let orders = [
            Order::BuildSurface {
                layer: LayerId::Ceres,
                kind: StructureKind::Outpost,
                coord: HexCoord::new(2, -1),
            },
            Order::DemolishSurface {
                layer: LayerId::Europa,
                coord: HexCoord::new(-3, 4),
            },
            Order::LaunchExpedition {
                target: LayerId::Pluto,
            },
            Order::SendSupply {
                target: LayerId::Ceres,
            },
            Order::LaunchInterstellarExpedition,
        ];
        for o in orders {
            let tok = encode_order(&o);
            assert_eq!(parse_order(&tok), Some(o), "token {tok}");
        }
        let mut g = Game::new(GameSetup::standard(9, 2)).expect("game");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: orders.to_vec(),
        }])
        .expect("turn");
        let saved = g.save();
        let loaded = Game::load(&saved).expect("load");
        assert_eq!(loaded.state(), g.state());
    }

    #[test]
    fn europa_scenario_round_trips_identically() {
        let mut g = Game::new(GameSetup::europa_scenario(2028, 2)).expect("europa");
        let hex = g
            .state()
            .outer_surface(LayerId::Europa)
            .expect("europa")
            .map
            .starts()[0]
            .coord
            .neighbors()
            .into_iter()
            .find(|c| {
                g.state()
                    .outer_surface(LayerId::Europa)
                    .and_then(|s| s.map.get(*c))
                    .is_some_and(|t| crate::data::buildings::allowed_on(StructureKind::Outpost, t))
            })
            .expect("valid outpost hex");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: vec![
                Order::BuildSurface {
                    layer: LayerId::Europa,
                    kind: StructureKind::Outpost,
                    coord: hex,
                },
                Order::SendSupply {
                    target: LayerId::Europa,
                },
            ],
        }])
        .expect("turn 1");
        g.resolve(&[Submission {
            player: PlayerId(0),
            orders: vec![Order::DemolishSurface {
                layer: LayerId::Europa,
                coord: hex,
            }],
        }])
        .expect("turn 2");
        let saved = g.save();
        let loaded = Game::load(&saved).expect("load");
        assert_eq!(loaded.state(), g.state());
    }

    #[test]
    fn asi_crisis_and_orders_round_trip_identically() {
        let orders = [
            Order::CutComms {
                layer: LayerId::Moon,
                source: CommsSource::Earth,
            },
            Order::CutComms {
                layer: LayerId::Mars,
                source: CommsSource::CapturedBase {
                    origin: PlayerId(1),
                    layer: LayerId::Moon,
                },
            },
            Order::InterceptProbe { probe_id: 42 },
            Order::StrikeAsiBase {
                layer: LayerId::Moon,
                origin: PlayerId(1),
            },
        ];
        for o in orders {
            let tok = encode_order(&o);
            assert_eq!(parse_order(&tok), Some(o), "token {tok}");
        }
        let mut g = Game::new(GameSetup::asi_crisis(2028, 2)).expect("asi crisis");
        for _ in 0..12 {
            g.resolve(&[]).expect("turn");
        }
        let saved = g.save();
        let loaded = Game::load(&saved).expect("load");
        assert_eq!(loaded.state(), g.state());
        assert_eq!(loaded.state().state_hash(), g.state().state_hash());
    }
}
