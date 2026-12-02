//! Orbital layer tables: nodes, satellites, launchers. Placeholder balance values.

use crate::resources::{ResourceKind as R, Stock};

/// A place in the orbital map. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum OrbitalNode {
    /// Low lunar orbit.
    LunarOrbit = 0,
    /// Sun–Earth Lagrange point L1 (the contested shade position).
    L1 = 1,
    /// Lagrange point L2.
    L2 = 2,
    /// Lagrange point L3.
    L3 = 3,
    /// Lagrange point L4.
    L4 = 4,
    /// Lagrange point L5.
    L5 = 5,
    /// Low Mars orbit (solar mirrors and interplanetary relays).
    MarsOrbit = 6,
    /// Low Titan / Saturnian orbit (radar orbiters and Saturn supply depots).
    TitanOrbit = 7,
}

impl OrbitalNode {
    /// All nodes in code order.
    pub const ALL: [OrbitalNode; 8] = [
        OrbitalNode::LunarOrbit,
        OrbitalNode::L1,
        OrbitalNode::L2,
        OrbitalNode::L3,
        OrbitalNode::L4,
        OrbitalNode::L5,
        OrbitalNode::MarsOrbit,
        OrbitalNode::TitanOrbit,
    ];

    /// Stable snake_case key; locale keys are `orbit.<key>.name`.
    pub const fn key(self) -> &'static str {
        match self {
            OrbitalNode::LunarOrbit => "lunar_orbit",
            OrbitalNode::L1 => "l1",
            OrbitalNode::L2 => "l2",
            OrbitalNode::L3 => "l3",
            OrbitalNode::L4 => "l4",
            OrbitalNode::L5 => "l5",
            OrbitalNode::MarsOrbit => "mars_orbit",
            OrbitalNode::TitanOrbit => "titan_orbit",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Node from its code.
    pub const fn from_code(c: u8) -> Option<OrbitalNode> {
        match c {
            0 => Some(OrbitalNode::LunarOrbit),
            1 => Some(OrbitalNode::L1),
            2 => Some(OrbitalNode::L2),
            3 => Some(OrbitalNode::L3),
            4 => Some(OrbitalNode::L4),
            5 => Some(OrbitalNode::L5),
            6 => Some(OrbitalNode::MarsOrbit),
            7 => Some(OrbitalNode::TitanOrbit),
            _ => None,
        }
    }

    /// Total slots at the node, shared by all players.
    pub const fn slots(self) -> u32 {
        match self {
            OrbitalNode::LunarOrbit => 24,
            OrbitalNode::L1 => 36,
            OrbitalNode::L2 => 12,
            OrbitalNode::L3 | OrbitalNode::L4 | OrbitalNode::L5 => 8,
            OrbitalNode::MarsOrbit => 16,
            OrbitalNode::TitanOrbit => 16,
        }
    }

    /// Turns of flight from the Moon (or from Titan for `TitanOrbit`).
    pub const fn transit_turns(self) -> u32 {
        match self {
            OrbitalNode::LunarOrbit => 1,
            OrbitalNode::L1 | OrbitalNode::L2 | OrbitalNode::TitanOrbit => 2,
            OrbitalNode::L4 | OrbitalNode::L5 => 3,
            OrbitalNode::L3 | OrbitalNode::MarsOrbit => 4,
        }
    }
}

/// A launchable unit. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum SatelliteKind {
    /// Shades the Earth when active at L1.
    SolarShade = 0,
    /// Beams clean power to Earth (Credits) when active at L1.
    RelayPower = 1,
    /// Frame segment of the Mars colony ship (goal 4).
    ShipyardModule = 2,
    /// Boosts Mars solar power and warms the Martian atmosphere when at `MarsOrbit`.
    OrbitalMirror = 3,
    /// Cuts Mars construction surcharge when at `MarsOrbit`.
    MarsComms = 4,
    /// Cancels `CryoSquall` vision penalties and maps Titan's subsurface ocean at `TitanOrbit`.
    RadarOrbiter = 5,
    /// Cuts Titan construction surcharge and boosts `TitanSpaceport` export throughput at `TitanOrbit`.
    SaturnDepot = 6,
}

impl SatelliteKind {
    /// All kinds in code order.
    pub const ALL: [SatelliteKind; 7] = [
        SatelliteKind::SolarShade,
        SatelliteKind::RelayPower,
        SatelliteKind::ShipyardModule,
        SatelliteKind::OrbitalMirror,
        SatelliteKind::MarsComms,
        SatelliteKind::RadarOrbiter,
        SatelliteKind::SaturnDepot,
    ];

    /// Stable snake_case key; locale keys are `satellite.<key>.name`.
    pub const fn key(self) -> &'static str {
        match self {
            SatelliteKind::SolarShade => "solar_shade",
            SatelliteKind::RelayPower => "relay_power",
            SatelliteKind::ShipyardModule => "shipyard_module",
            SatelliteKind::OrbitalMirror => "orbital_mirror",
            SatelliteKind::MarsComms => "mars_comms",
            SatelliteKind::RadarOrbiter => "radar_orbiter",
            SatelliteKind::SaturnDepot => "saturn_depot",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Kind from its code.
    pub const fn from_code(c: u8) -> Option<SatelliteKind> {
        match c {
            0 => Some(SatelliteKind::SolarShade),
            1 => Some(SatelliteKind::RelayPower),
            2 => Some(SatelliteKind::ShipyardModule),
            3 => Some(SatelliteKind::OrbitalMirror),
            4 => Some(SatelliteKind::MarsComms),
            5 => Some(SatelliteKind::RadarOrbiter),
            6 => Some(SatelliteKind::SaturnDepot),
            _ => None,
        }
    }

    /// Manufacturing cost (needs a Factory on Moon, or launched directly by TitanSpaceport).
    pub const fn cost(self) -> Stock {
        match self {
            SatelliteKind::SolarShade => Stock::ZERO.with(R::Minerals, 70).with(R::Credits, 60),
            SatelliteKind::RelayPower => Stock::ZERO.with(R::Minerals, 60).with(R::Credits, 60),
            SatelliteKind::ShipyardModule => Stock::ZERO
                .with(R::Minerals, 170)
                .with(R::Propellant, 50)
                .with(R::Credits, 90),
            SatelliteKind::OrbitalMirror => Stock::ZERO.with(R::Minerals, 90).with(R::Credits, 80),
            SatelliteKind::MarsComms => Stock::ZERO.with(R::Minerals, 80).with(R::Credits, 70),
            SatelliteKind::RadarOrbiter => Stock::ZERO.with(R::Minerals, 75).with(R::Credits, 75),
            SatelliteKind::SaturnDepot => Stock::ZERO.with(R::Minerals, 95).with(R::Credits, 85),
        }
    }

    /// Per-turn upkeep while in orbit (charged on the Moon ledger).
    pub const fn upkeep(self) -> Stock {
        match self {
            SatelliteKind::SolarShade => Stock::ZERO.with(R::Energy, 1),
            SatelliteKind::RelayPower => Stock::ZERO.with(R::Energy, 3),
            SatelliteKind::ShipyardModule => Stock::ZERO,
            SatelliteKind::OrbitalMirror => Stock::ZERO.with(R::Energy, 2),
            SatelliteKind::MarsComms => Stock::ZERO.with(R::Energy, 1),
            SatelliteKind::RadarOrbiter => Stock::ZERO.with(R::Energy, 1),
            SatelliteKind::SaturnDepot => Stock::ZERO.with(R::Energy, 2),
        }
    }
}

/// Launch cost on a launchpad (before superpower scaling).
pub const LAUNCHPAD_COST: Stock = Stock::ZERO.with(R::Propellant, 20).with(R::Credits, 20);
/// Launch cost on a mass driver (before superpower scaling).
pub const MASS_DRIVER_COST: Stock = Stock::ZERO.with(R::Energy, 15);
/// Launches per turn per operational launchpad.
pub const LAUNCHPAD_CAPACITY: u32 = 1;
/// Launches per turn per operational mass driver.
pub const MASS_DRIVER_CAPACITY: u32 = 3;
/// Credits per turn from an active power relay at L1.
pub const RELAY_CREDITS: i64 = 8;
/// Shade contributed by one active shade satellite at L1.
pub const SHADE_PER_SATELLITE: i64 = 2;
/// Shipyard modules needed at lunar orbit or L2 for goal 4.
pub const SHIPYARD_MODULES_REQUIRED: u32 = 3;
/// Mars solar bonus (permille) per active `OrbitalMirror` at `MarsOrbit`.
pub const MIRROR_SOLAR_BONUS_PM: i64 = 200;
/// Cap on the `OrbitalMirror` Mars solar bonus (permille).
pub const MIRROR_SOLAR_CAP_PM: i64 = 500;
/// Mars construction surcharge reduction (permille) per active `MarsComms` at `MarsOrbit`.
pub const MARS_COMMS_DISCOUNT_PM: i64 = 150;
/// Cap on the `MarsComms` construction surcharge reduction (permille).
pub const MARS_COMMS_DISCOUNT_CAP_PM: i64 = 300;
/// Launches per turn per operational `TitanSpaceport`.
pub const TITAN_SPACEPORT_CAPACITY: u32 = 1;
/// Launch cost from a `TitanSpaceport` to `TitanOrbit` (before superpower scaling).
pub const TITAN_SPACEPORT_LAUNCH_COST: Stock =
    Stock::ZERO.with(R::Hydrocarbons, 15).with(R::Credits, 20);
/// Titan construction surcharge reduction (permille) per active `SaturnDepot` at `TitanOrbit`.
pub const SATURN_DEPOT_DISCOUNT_PM: i64 = 150;
/// Cap on the `SaturnDepot` construction surcharge reduction (permille).
pub const SATURN_DEPOT_DISCOUNT_CAP_PM: i64 = 350;
/// Extra propellant export per turn per active `SaturnDepot` at `TitanOrbit`.
pub const SATURN_DEPOT_EXPORT_BONUS: i64 = 4;
/// Cap on the `SaturnDepot` export bonus per turn.
pub const SATURN_DEPOT_EXPORT_CAP: i64 = 8;
