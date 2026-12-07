//! Superpower perks as table lookups. Placeholder balance values.

use crate::resources::{ResourceKind as R, Stock};

/// A playable superpower. Codes are stable (locale keys `superpower.<name>.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Superpower {
    /// United States: cheaper launches and Mars resupply.
    Usa = 0,
    /// China: faster construction on both Moon and Mars.
    China = 1,
    /// European Union: better solar panels and terraforming/MOXIE yield.
    Eu = 2,
    /// India: cheaper construction, Earth cargo, and lower Mars supply surcharge.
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

    /// Structure construction cost multiplier (permille); India pays 98.5 %, China 102.5 % (it builds a turn faster).
    pub const fn build_cost_permille(self) -> i64 {
        match self {
            Superpower::India => 985,
            Superpower::China => 1025,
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
                Stock::ZERO.with(R::Credits, 250).with(R::Minerals, 20)
            }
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

    /// Extra construction time reduction on Mars (cancels Mars's +1 turn surcharge for China).
    pub const fn mars_build_turns_bonus(self) -> u8 {
        match self {
            Superpower::China => 1,
            _ => 0,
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

    /// Multiplier (permille) on `MARS_COST_PERMILLE` (tuned at rules 18 on normal and hard, seats rotated).
    pub const fn mars_cost_permille_bonus(self) -> i64 {
        match self {
            Superpower::Usa => 955,
            Superpower::China => 990,
            Superpower::Eu => 1030,
            Superpower::India => 960,
            Superpower::PrivateConsortium => 925,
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

    /// Extra construction time reduction on Titan (offsets Titan's +1 turn surcharge for China).
    pub const fn titan_build_turns_bonus(self) -> u8 {
        match self {
            Superpower::China => 1,
            _ => 0,
        }
    }

    /// Extra build-time reduction specifically for `OceanDrill` on Titan.
    pub const fn titan_drill_turns_bonus(self) -> u8 {
        match self {
            Superpower::China => 1,
            _ => 0,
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

    /// Multiplier (permille) on `TITAN_COST_PERMILLE` construction surcharge (tuned at rules 18 on normal and hard, seats rotated).
    pub const fn titan_cost_permille_bonus(self) -> i64 {
        match self {
            Superpower::Usa => 975,
            Superpower::China => 995,
            Superpower::Eu => 1030,
            Superpower::India => 985,
            Superpower::PrivateConsortium => 950,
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

    /// Multiplier (permille) on `CERES_COST_PERMILLE` construction surcharge (tuned at rules 18 on normal and hard, seats rotated).
    pub const fn ceres_cost_permille_bonus(self) -> i64 {
        match self {
            Superpower::Usa => 945,
            Superpower::China => 1015,
            Superpower::Eu => 1030,
            Superpower::India => 1000,
            Superpower::PrivateConsortium => 995,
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

    /// Multiplier (permille) on `EUROPA_COST_PERMILLE` construction surcharge (tuned at rules 18 on normal and hard, seats rotated).
    pub const fn europa_cost_permille_bonus(self) -> i64 {
        match self {
            Superpower::Usa => 930,
            Superpower::China => 955,
            Superpower::Eu => 935,
            Superpower::India => 945,
            Superpower::PrivateConsortium => 1010,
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
