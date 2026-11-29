//! Superpower perks as table lookups. Placeholder balance values.

use crate::resources::{ResourceKind as R, Stock};

/// A playable superpower. Codes are stable (locale keys `superpower.<name>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Superpower {
    /// United States: cheaper launches.
    Usa = 0,
    /// China: faster construction.
    China = 1,
    /// European Union: better solar panels.
    Eu = 2,
    /// India: cheaper construction and Earth cargo.
    India = 3,
    /// Private consortium: more starting Credits.
    PrivateConsortium = 4,
}

impl Superpower {
    /// All superpowers in code order.
    pub const ALL: [Superpower; 5] = [
        Superpower::Usa,
        Superpower::China,
        Superpower::Eu,
        Superpower::India,
        Superpower::PrivateConsortium,
    ];

    /// Stable snake_case key; locale keys are `superpower.<key>.name` / `.desc`.
    pub const fn key(self) -> &'static str {
        match self {
            Superpower::Usa => "usa",
            Superpower::China => "china",
            Superpower::Eu => "eu",
            Superpower::India => "india",
            Superpower::PrivateConsortium => "private_consortium",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Superpower from its code.
    pub const fn from_code(c: u8) -> Option<Superpower> {
        match c {
            0 => Some(Superpower::Usa),
            1 => Some(Superpower::China),
            2 => Some(Superpower::Eu),
            3 => Some(Superpower::India),
            4 => Some(Superpower::PrivateConsortium),
            _ => None,
        }
    }

    /// Launch cost multiplier (permille).
    pub const fn launch_cost_permille(self) -> i64 {
        match self {
            Superpower::Usa => 800,
            _ => 1000,
        }
    }

    /// Construction time reduction in turns (never below 1 turn for buildings that take time).
    pub const fn build_turns_bonus(self) -> u8 {
        match self {
            Superpower::China => 1,
            _ => 0,
        }
    }

    /// Solar array output multiplier (permille).
    pub const fn solar_permille(self) -> i64 {
        match self {
            Superpower::Eu => 1250,
            _ => 1000,
        }
    }

    /// Structure construction cost multiplier (permille); India pays 95 %.
    pub const fn build_cost_permille(self) -> i64 {
        match self {
            Superpower::India => 950,
            _ => 1000,
        }
    }

    /// Earth cargo price multiplier (permille).
    pub const fn cargo_cost_permille(self) -> i64 {
        match self {
            Superpower::India => 700,
            _ => 1000,
        }
    }

    /// Extra starting stock.
    pub const fn starting_bonus(self) -> Stock {
        match self {
            Superpower::PrivateConsortium => {
                Stock::ZERO.with(R::Credits, 400).with(R::Minerals, 40)
            }
            _ => Stock::ZERO,
        }
    }
}
