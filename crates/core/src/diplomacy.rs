//! Diplomacy between teams (peace, war, alliance) and the teams themselves.
//!
//! Teams are fixed at setup. Players of one team are permanent allies: they share vision, can gift
//! Credits and share the Mars unlock. Between different teams the relation starts as `Peace`:
//! * `DeclareWar` is unilateral (it also breaks an alliance);
//! * `Peace` (from war) and `Alliance` (from peace) need a proposal and an acceptance, or two
//!   mutual proposals in the same turn;
//! * an alliance shares vision; war allows `Sabotage` of the enemy's satellites.
//!
//! Nothing here trades technology or resources between teams.

use crate::ids::TeamId;

/// How two different teams stand towards each other. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Relation {
    /// Default: no hostility, no sharing.
    Peace = 0,
    /// Sabotage is allowed.
    War = 1,
    /// Shared vision.
    Alliance = 2,
}

impl Relation {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Stable snake_case key; locale keys are `relation.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            Relation::Peace => "peace",
            Relation::War => "war",
            Relation::Alliance => "alliance",
        }
    }
}

/// What a proposal offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum TreatyKind {
    /// End a war.
    Peace = 0,
    /// Become allies (from peace).
    Alliance = 1,
}

impl TreatyKind {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Kind from its code.
    pub const fn from_code(c: u8) -> Option<TreatyKind> {
        match c {
            0 => Some(TreatyKind::Peace),
            1 => Some(TreatyKind::Alliance),
            _ => None,
        }
    }

    /// Stable snake_case key.
    pub const fn key(self) -> &'static str {
        match self {
            TreatyKind::Peace => "peace",
            TreatyKind::Alliance => "alliance",
        }
    }

    /// The relation the treaty creates.
    pub const fn result(self) -> Relation {
        match self {
            TreatyKind::Peace => Relation::Peace,
            TreatyKind::Alliance => Relation::Alliance,
        }
    }

    /// The relation that must hold for the proposal to make sense.
    pub const fn requires(self) -> Relation {
        match self {
            TreatyKind::Peace => Relation::War,
            TreatyKind::Alliance => Relation::Peace,
        }
    }
}

/// An open treaty proposal from one team to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Proposal {
    /// Proposing team.
    pub from: TeamId,
    /// Receiving team.
    pub to: TeamId,
    /// What is offered.
    pub kind: TreatyKind,
    /// Turn on which it was made.
    pub turn: u32,
}

/// Normalised key of an unordered team pair.
pub fn pair(a: TeamId, b: TeamId) -> (TeamId, TeamId) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}
