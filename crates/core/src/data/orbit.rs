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
    /// Ceres orbit (Dawn surveyor probes and Main Belt logistics beacons).
    CeresOrbit = 8,
    /// Jovian / Europa flyby orbit (Europa Clipper probes and radiation-shielding relays).
    JovianFlyby = 9,
    /// EnceladusRefuel orbital destination.
    EnceladusRefuel = 10,
    /// CharonL1 orbital destination.
    CharonL1 = 11,
}

impl OrbitalNode {
    /// All nodes in code order.
    pub const ALL: [OrbitalNode; 12] = [
        OrbitalNode::LunarOrbit,
        OrbitalNode::L1,
        OrbitalNode::L2,
        OrbitalNode::L3,
        OrbitalNode::L4,
        OrbitalNode::L5,
        OrbitalNode::MarsOrbit,
        OrbitalNode::TitanOrbit,
        OrbitalNode::CeresOrbit,
        OrbitalNode::JovianFlyby,
        OrbitalNode::EnceladusRefuel,
        OrbitalNode::CharonL1,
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
            OrbitalNode::CeresOrbit => "ceres_orbit",
            OrbitalNode::JovianFlyby => "jovian_flyby",
            OrbitalNode::EnceladusRefuel => "enceladus_refuel",
            OrbitalNode::CharonL1 => "charon_l1",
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
            8 => Some(OrbitalNode::CeresOrbit),
            9 => Some(OrbitalNode::JovianFlyby),
            10 => Some(OrbitalNode::EnceladusRefuel),
            11 => Some(OrbitalNode::CharonL1),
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
            OrbitalNode::CeresOrbit => 14,
            OrbitalNode::JovianFlyby => 14,
            OrbitalNode::EnceladusRefuel => 12,
            OrbitalNode::CharonL1 => 12,
        }
    }

    /// Turns of flight from the Moon (or local orbital drydock/spaceport).
    pub const fn transit_turns(self) -> u32 {
        match self {
            OrbitalNode::LunarOrbit => 1,
            OrbitalNode::L1
            | OrbitalNode::L2
            | OrbitalNode::TitanOrbit
            | OrbitalNode::CeresOrbit
            | OrbitalNode::JovianFlyby => 2,
            OrbitalNode::L4 | OrbitalNode::L5 => 3,
            OrbitalNode::L3 | OrbitalNode::MarsOrbit => 4,
            OrbitalNode::EnceladusRefuel => 3,
            OrbitalNode::CharonL1 => 2,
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
    /// Expands Ceres vision during vapor outgassing and adds prebiotic science at `CeresOrbit`.
    DawnSurveyor = 7,
    /// Mitigates `BeltDebrisShower` upkeep and trims Ceres/outer construction surcharges at `CeresOrbit`.
    BeltBeacon = 8,
    /// Expands Europa vision (`+1` hex) and boosts sub-ice ocean science at `JovianFlyby`.
    ClipperProbe = 9,
    /// Mitigates `RadiationStorm` upkeep and trims Europa construction surcharges at `JovianFlyby`.
    JovianRelay = 10,
    /// PlumeSkimmer orbital craft.
    PlumeSkimmer = 11,
    /// EnceladusRefuelDepot orbital craft.
    EnceladusRefuelDepot = 12,
    /// PlumeSpectrometer orbital craft.
    PlumeSpectrometer = 13,
    /// CharonOpticalRelay orbital craft.
    CharonOpticalRelay = 14,
    /// SglPrecursor orbital craft.
    SglPrecursor = 15,
    /// Interceptor satellite defending local orbit against ASI physical probes.
    InterceptorSat = 16,
}

impl SatelliteKind {
    /// All kinds in code order.
    pub const ALL: [SatelliteKind; 17] = [
        SatelliteKind::SolarShade,
        SatelliteKind::RelayPower,
        SatelliteKind::ShipyardModule,
        SatelliteKind::OrbitalMirror,
        SatelliteKind::MarsComms,
        SatelliteKind::RadarOrbiter,
        SatelliteKind::SaturnDepot,
        SatelliteKind::DawnSurveyor,
        SatelliteKind::BeltBeacon,
        SatelliteKind::ClipperProbe,
        SatelliteKind::JovianRelay,
        SatelliteKind::PlumeSkimmer,
        SatelliteKind::EnceladusRefuelDepot,
        SatelliteKind::PlumeSpectrometer,
        SatelliteKind::CharonOpticalRelay,
        SatelliteKind::SglPrecursor,
        SatelliteKind::InterceptorSat,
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
            SatelliteKind::DawnSurveyor => "dawn_surveyor",
            SatelliteKind::BeltBeacon => "belt_beacon",
            SatelliteKind::ClipperProbe => "clipper_probe",
            SatelliteKind::JovianRelay => "jovian_relay",
            SatelliteKind::PlumeSkimmer => "plume_skimmer",
            SatelliteKind::EnceladusRefuelDepot => "enceladus_refuel_depot",
            SatelliteKind::PlumeSpectrometer => "plume_spectrometer",
            SatelliteKind::CharonOpticalRelay => "charon_optical_relay",
            SatelliteKind::SglPrecursor => "sgl_precursor",
            SatelliteKind::InterceptorSat => "interceptor_sat",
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
            7 => Some(SatelliteKind::DawnSurveyor),
            8 => Some(SatelliteKind::BeltBeacon),
            9 => Some(SatelliteKind::ClipperProbe),
            10 => Some(SatelliteKind::JovianRelay),
            11 => Some(SatelliteKind::PlumeSkimmer),
            12 => Some(SatelliteKind::EnceladusRefuelDepot),
            13 => Some(SatelliteKind::PlumeSpectrometer),
            14 => Some(SatelliteKind::CharonOpticalRelay),
            15 => Some(SatelliteKind::SglPrecursor),
            16 => Some(SatelliteKind::InterceptorSat),
            _ => None,
        }
    }

    /// Manufacturing cost (needs a Factory on Moon, or launched directly by TitanSpaceport/BeltDrydock/JovianLaunchpad).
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
            SatelliteKind::DawnSurveyor => Stock::ZERO.with(R::Minerals, 70).with(R::Credits, 70),
            SatelliteKind::BeltBeacon => Stock::ZERO.with(R::Minerals, 85).with(R::Credits, 80),
            SatelliteKind::ClipperProbe => Stock::ZERO.with(R::Minerals, 80).with(R::Credits, 80),
            SatelliteKind::JovianRelay => Stock::ZERO.with(R::Minerals, 90).with(R::Credits, 90),
            SatelliteKind::PlumeSkimmer => Stock::ZERO.with(R::Minerals, 75).with(R::Credits, 65),
            SatelliteKind::EnceladusRefuelDepot => {
                Stock::ZERO.with(R::Minerals, 110).with(R::Credits, 95)
            }
            SatelliteKind::PlumeSpectrometer => {
                Stock::ZERO.with(R::Minerals, 85).with(R::Credits, 75)
            }
            SatelliteKind::CharonOpticalRelay => {
                Stock::ZERO.with(R::Minerals, 90).with(R::Credits, 85)
            }
            SatelliteKind::SglPrecursor => Stock::ZERO.with(R::Minerals, 140).with(R::Credits, 150),
            SatelliteKind::InterceptorSat => Stock::ZERO.with(R::Minerals, 85).with(R::Credits, 95),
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
            SatelliteKind::DawnSurveyor => Stock::ZERO.with(R::Energy, 1),
            SatelliteKind::BeltBeacon => Stock::ZERO.with(R::Energy, 1),
            SatelliteKind::ClipperProbe => Stock::ZERO.with(R::Energy, 1),
            SatelliteKind::JovianRelay => Stock::ZERO.with(R::Energy, 2),
            SatelliteKind::PlumeSkimmer => Stock::ZERO.with(R::Energy, 2),
            SatelliteKind::EnceladusRefuelDepot => Stock::ZERO.with(R::Energy, 2),
            SatelliteKind::PlumeSpectrometer => Stock::ZERO.with(R::Energy, 2),
            SatelliteKind::CharonOpticalRelay => Stock::ZERO.with(R::Energy, 2),
            SatelliteKind::SglPrecursor => Stock::ZERO.with(R::Energy, 3),
            SatelliteKind::InterceptorSat => Stock::ZERO.with(R::Energy, 2),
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
/// Launches per turn per operational `BeltDrydock` on Ceres.
pub const BELT_DRYDOCK_CAPACITY: u32 = 1;
/// Launch cost from a Ceres `BeltDrydock` to `CeresOrbit` (before superpower scaling).
pub const BELT_DRYDOCK_LAUNCH_COST: Stock =
    Stock::ZERO.with(R::Propellant, 12).with(R::Credits, 15);
/// Ceres construction surcharge reduction (permille) per active `BeltBeacon` at `CeresOrbit`.
pub const BELT_BEACON_DISCOUNT_PM: i64 = 150;
/// Cap on the `BeltBeacon` construction surcharge reduction (permille).
pub const BELT_BEACON_DISCOUNT_CAP_PM: i64 = 300;
/// Launches per turn per operational `JovianLaunchpad` on Europa.
pub const JOVIAN_LAUNCHPAD_CAPACITY: u32 = 1;
/// Launch cost from a Europa `JovianLaunchpad` to `JovianFlyby` (before superpower scaling).
pub const JOVIAN_LAUNCHPAD_LAUNCH_COST: Stock =
    Stock::ZERO.with(R::Propellant, 15).with(R::Credits, 20);
/// Europa construction surcharge reduction (permille) per active `JovianRelay` at `JovianFlyby`.
pub const JOVIAN_RELAY_DISCOUNT_PM: i64 = 150;
/// Cap on the `JovianRelay` construction surcharge reduction (permille).
pub const JOVIAN_RELAY_DISCOUNT_CAP_PM: i64 = 300;
