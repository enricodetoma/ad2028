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
}

impl OrbitalNode {
    /// All nodes in code order.
    pub const ALL: [OrbitalNode; 6] = [
        OrbitalNode::LunarOrbit,
        OrbitalNode::L1,
        OrbitalNode::L2,
        OrbitalNode::L3,
        OrbitalNode::L4,
        OrbitalNode::L5,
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
        }
    }

    /// Turns of flight from the Moon.
    pub const fn transit_turns(self) -> u32 {
        match self {
            OrbitalNode::LunarOrbit => 1,
            OrbitalNode::L1 | OrbitalNode::L2 => 2,
            OrbitalNode::L4 | OrbitalNode::L5 => 3,
            OrbitalNode::L3 => 4,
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
}

impl SatelliteKind {
    /// All kinds in code order.
    pub const ALL: [SatelliteKind; 3] = [
        SatelliteKind::SolarShade,
        SatelliteKind::RelayPower,
        SatelliteKind::ShipyardModule,
    ];

    /// Stable snake_case key; locale keys are `satellite.<key>.name`.
    pub const fn key(self) -> &'static str {
        match self {
            SatelliteKind::SolarShade => "solar_shade",
            SatelliteKind::RelayPower => "relay_power",
            SatelliteKind::ShipyardModule => "shipyard_module",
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
            _ => None,
        }
    }

    /// Manufacturing cost (needs a Factory; modules also need a Shipyard).
    pub const fn cost(self) -> Stock {
        match self {
            SatelliteKind::SolarShade => Stock::ZERO.with(R::Minerals, 70).with(R::Credits, 60),
            SatelliteKind::RelayPower => Stock::ZERO.with(R::Minerals, 60).with(R::Credits, 60),
            SatelliteKind::ShipyardModule => Stock::ZERO
                .with(R::Minerals, 170)
                .with(R::Propellant, 50)
                .with(R::Credits, 90),
        }
    }

    /// Per-turn upkeep while in orbit.
    pub const fn upkeep(self) -> Stock {
        match self {
            SatelliteKind::SolarShade => Stock::ZERO.with(R::Energy, 1),
            SatelliteKind::RelayPower => Stock::ZERO.with(R::Energy, 3),
            SatelliteKind::ShipyardModule => Stock::ZERO,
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
