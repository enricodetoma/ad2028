//! Superpower perks as table lookups. Placeholder balance values.

use crate::resources::{ResourceKind as R, Stock};

/// A playable superpower. Codes are stable (locale keys `superpower.<name>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Superpower {
    /// United States: cheaper launches and Mars resupply.
    Usa = 0,
    /// China: faster lunar construction and cheaper Mars construction.
    China = 1,
    /// European Union: better solar panels and terraforming/MOXIE yield.
    Eu = 2,
    /// India: cheaper Earth cargo and a lower Mars construction surcharge.
    India = 3,
    /// Private consortium: more starting Credits, stronger propellant/reactor output, extra landing buffer.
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

    /// Structure construction cost multiplier (permille); China pays 102 % because it builds a turn faster
    /// (tuned at rules 19 on normal and hard, seats rotated; India's discount moved to its Earth cargo).
    pub const fn build_cost_permille(self) -> i64 {
        match self {
            Superpower::China => 1020,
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
            Superpower::PrivateConsortium => Stock::ZERO.with(R::Credits, 250),
            _ => Stock::ZERO,
        }
    }

    /// Colony ship launch cost multiplier (permille).
    pub const fn mars_ship_cost_permille(self) -> i64 {
        match self {
            Superpower::Usa => 800,
            _ => 1000,
        }
    }

    /// Emergency Mars supply launch cost multiplier (permille).
    pub const fn mars_supply_cost_permille(self) -> i64 {
        match self {
            Superpower::Usa => 750,
            _ => 1000,
        }
    }

    /// Extra construction time reduction on Mars. Zero for everyone since rules 19: China's Mars edge
    /// is a construction-cost discount instead (`mars_cost_permille_bonus`), because one turn off every
    /// Mars build helped the time-bound hard AI far more than the cost-bound normal AI.
    pub const fn mars_build_turns_bonus(self) -> u8 {
        match self {
            Superpower::Usa
            | Superpower::China
            | Superpower::Eu
            | Superpower::India
            | Superpower::PrivateConsortium => 0,
        }
    }

    /// Multiplier (permille) on Mars `MoxiePlant` oxygen and `AtmoProcessor` atmosphere output.
    pub const fn mars_atmo_permille(self) -> i64 {
        match self {
            Superpower::Eu | Superpower::Usa => 1200,
            Superpower::PrivateConsortium => 1125,
            Superpower::China => 1050,
            _ => 1000,
        }
    }

    /// Multiplier (permille) on `MARS_COST_PERMILLE` (tuned at rules 19 on normal and hard, seats rotated).
    pub const fn mars_cost_permille_bonus(self) -> i64 {
        match self {
            Superpower::Usa => 970,
            Superpower::China => 955,
            Superpower::Eu => 1040,
            Superpower::India => 955,
            Superpower::PrivateConsortium => 930,
        }
    }

    /// Multiplier (permille) on Mars `SabatierPlant` / propellant export / `Reactor` energy.
    pub const fn mars_propellant_permille(self) -> i64 {
        match self {
            Superpower::PrivateConsortium => 1250,
            Superpower::Usa => 1200,
            _ => 1000,
        }
    }

    /// Extra Mars-local life-support buffer upon colony ship arrival.
    pub const fn mars_landing_bonus(self) -> Stock {
        match self {
            Superpower::PrivateConsortium => Stock::ZERO
                .with(R::Oxygen, 25)
                .with(R::Water, 25)
                .with(R::Food, 25)
                .with(R::Energy, 25),
            _ => Stock::ZERO,
        }
    }

    /// Titan expedition ship cost multiplier (permille).
    pub const fn titan_ship_cost_permille(self) -> i64 {
        match self {
            Superpower::Usa => 800,
            _ => 1000,
        }
    }

    /// Emergency Titan supply pod cost multiplier (permille).
    pub const fn titan_supply_cost_permille(self) -> i64 {
        match self {
            Superpower::Usa => 750,
            _ => 1000,
        }
    }

    /// Extra construction time reduction on Titan. Zero for everyone since rules 21: China's Titan edge is a
    /// construction-cost discount instead (`titan_cost_permille_bonus`), for the same reason as on Mars at rules 19.
    pub const fn titan_build_turns_bonus(self) -> u8 {
        match self {
            Superpower::Usa
            | Superpower::China
            | Superpower::Eu
            | Superpower::India
            | Superpower::PrivateConsortium => 0,
        }
    }

    /// Extra build-time reduction specifically for `OceanDrill` on Titan. Zero for everyone since rules 21.
    pub const fn titan_drill_turns_bonus(self) -> u8 {
        match self {
            Superpower::Usa
            | Superpower::China
            | Superpower::Eu
            | Superpower::India
            | Superpower::PrivateConsortium => 0,
        }
    }

    /// Multiplier (permille) on `AeroHub` / `OceanDrill` / `RadarOrbiter` ocean science yield.
    pub const fn titan_science_permille(self) -> i64 {
        match self {
            Superpower::Eu | Superpower::Usa => 1250,
            _ => 1000,
        }
    }

    /// Multiplier (permille) on `CryoTurbine` wind power output on Titan.
    pub const fn titan_turbine_permille(self) -> i64 {
        match self {
            Superpower::Eu => 1250,
            _ => 1000,
        }
    }

    /// Multiplier (permille) on `TITAN_COST_PERMILLE` construction surcharge (tuned at rules 21 on normal and hard, seats rotated).
    /// China's Titan edge is this discount since rules 21, replacing a turn off every Titan build and off the `OceanDrill`.
    pub const fn titan_cost_permille_bonus(self) -> i64 {
        match self {
            Superpower::Usa => 980,
            Superpower::China => 965,
            Superpower::Eu => 1045,
            Superpower::India => 960,
            Superpower::PrivateConsortium => 960,
        }
    }

    /// Multiplier (permille) on `TholinRefinery` mineral & credit output.
    pub const fn titan_tholin_permille(self) -> i64 {
        match self {
            Superpower::Usa | Superpower::PrivateConsortium => 1150,
            Superpower::India => 1100,
            _ => 1000,
        }
    }

    /// Multiplier (permille) on `MethaneHarvester` hydrocarbon yield.
    pub const fn titan_hydrocarbon_permille(self) -> i64 {
        match self {
            Superpower::China | Superpower::PrivateConsortium => 1150,
            Superpower::Eu => 1100,
            _ => 1000,
        }
    }

    /// Extra Titan-local life-support buffer upon expedition arrival.
    pub const fn titan_landing_bonus(self) -> Stock {
        match self {
            Superpower::PrivateConsortium => Stock::ZERO
                .with(R::Oxygen, 25)
                .with(R::Water, 25)
                .with(R::Food, 25)
                .with(R::Energy, 25),
            _ => Stock::ZERO,
        }
    }

    /// Ceres expedition ship cost multiplier (permille).
    pub const fn ceres_ship_cost_permille(self) -> i64 {
        match self {
            Superpower::Usa => 800,
            _ => 1000,
        }
    }

    /// Extra construction time reduction on Ceres (offsets Ceres's +1 turn surcharge for China).
    pub const fn ceres_build_turns_bonus(self) -> u8 {
        match self {
            Superpower::China => 1,
            _ => 0,
        }
    }

    /// Multiplier (permille) on Ceres `BrineExtractor` / `OrganicClayLab` / `DawnSurveyor` science yield.
    pub const fn ceres_science_permille(self) -> i64 {
        match self {
            Superpower::Eu => 1250,
            Superpower::Usa => 1150,
            _ => 1000,
        }
    }

    /// Multiplier (permille) on `CERES_COST_PERMILLE` construction surcharge (tuned at rules 19 on normal and hard, seats rotated).
    pub const fn ceres_cost_permille_bonus(self) -> i64 {
        match self {
            Superpower::Usa => 945,
            Superpower::China => 1030,
            Superpower::Eu => 1045,
            Superpower::India => 970,
            Superpower::PrivateConsortium => 970,
        }
    }

    /// Multiplier (permille) on `BeltDrydock` propellant export yield on Ceres.
    pub const fn ceres_export_permille(self) -> i64 {
        match self {
            Superpower::PrivateConsortium => 1250,
            Superpower::Usa => 1150,
            _ => 1000,
        }
    }

    /// Multiplier (permille) on Europa `CryobotDock` / `AstroBioLab` / `ClipperProbe` science yield.
    pub const fn europa_science_permille(self) -> i64 {
        match self {
            Superpower::Eu => 1250,
            Superpower::Usa => 1150,
            _ => 1000,
        }
    }

    /// Multiplier (permille) on `IceVaultHabitat` construction cost on Europa.
    pub const fn europa_ice_vault_permille(self) -> i64 {
        match self {
            Superpower::China => 750,
            _ => 1000,
        }
    }

    /// Multiplier (permille) on `EUROPA_COST_PERMILLE` construction surcharge (tuned at rules 20 on normal and hard, seats rotated).
    pub const fn europa_cost_permille_bonus(self) -> i64 {
        match self {
            Superpower::Usa => 945,
            Superpower::China => 980,
            Superpower::Eu => 950,
            Superpower::India => 938,
            Superpower::PrivateConsortium => 1005,
        }
    }

    /// Multiplier (permille) on `RadiolysisCollector` propellant/oxygen output on Europa.
    pub const fn europa_radiolysis_permille(self) -> i64 {
        match self {
            Superpower::PrivateConsortium => 1250,
            _ => 1000,
        }
    }
}
