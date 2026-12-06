//! Building table: costs, construction time, per-turn output and upkeep, placement and layer rules.
//! Placeholder balance values: tune with the sim CLI.

use crate::layer::LayerId;
use crate::map::{DepositKind, Light, Terrain, Tile};
use crate::resources::{ResourceKind as R, Stock};
use crate::state::StructureKind as K;

/// Kinds a player can order on the Moon, in code order.
pub const BUILDABLE: [K; 14] = [
    K::Outpost,
    K::Habitat,
    K::SolarArray,
    K::IceMiner,
    K::Electrolyzer,
    K::Greenhouse,
    K::RegolithMine,
    K::He3Extractor,
    K::Factory,
    K::Launchpad,
    K::MassDriver,
    K::Shipyard,
    K::ComputeCore,
    K::PointDefense,
];

/// Kinds a player can order on Mars, in code order.
pub const MARS_BUILDABLE: [K; 14] = [
    K::Outpost,
    K::Habitat,
    K::SolarArray,
    K::IceMiner,
    K::Greenhouse,
    K::RegolithMine,
    K::MoxiePlant,
    K::SabatierPlant,
    K::GeothermalPlant,
    K::Reactor,
    K::MarsLaunchpad,
    K::AtmoProcessor,
    K::ComputeCore,
    K::PointDefense,
];

/// Kinds a player can order on Titan, in code order (SolarArray is excluded under DenseHaze).
pub const TITAN_BUILDABLE: [K; 16] = [
    K::Outpost,
    K::Habitat,
    K::IceMiner,
    K::Electrolyzer,
    K::Greenhouse,
    K::RegolithMine,
    K::Reactor,
    K::MethaneHarvester,
    K::TholinRefinery,
    K::CryoTurbine,
    K::RtgArray,
    K::AeroHub,
    K::OceanDrill,
    K::TitanSpaceport,
    K::ComputeCore,
    K::PointDefense,
];

/// Kinds a player can order on Ceres, in code order.
pub const CERES_BUILDABLE: [K; 15] = [
    K::Outpost,
    K::Habitat,
    K::SolarArray,
    K::IceMiner,
    K::Electrolyzer,
    K::Greenhouse,
    K::RegolithMine,
    K::Reactor,
    K::RtgArray,
    K::BrineExtractor,
    K::OrganicClayLab,
    K::SolarConcentrator,
    K::BeltDrydock,
    K::ComputeCore,
    K::PointDefense,
];

/// Kinds a player can order on Europa, in code order (`SolarArray` is excluded under `JovianDim`).
pub const EUROPA_BUILDABLE: [K; 15] = [
    K::Outpost,
    K::IceMiner,
    K::Electrolyzer,
    K::Greenhouse,
    K::RegolithMine,
    K::Reactor,
    K::RtgArray,
    K::IceVaultHabitat,
    K::RadiolysisCollector,
    K::TidalHarness,
    K::CryobotDock,
    K::AstroBioLab,
    K::JovianLaunchpad,
    K::ComputeCore,
    K::PointDefense,
];

/// All structure kinds that can stand on a surface map (the founding Base plus buildable kinds).
pub const ALL: [K; 42] = [
    K::Base,
    K::Outpost,
    K::Habitat,
    K::SolarArray,
    K::IceMiner,
    K::Electrolyzer,
    K::Greenhouse,
    K::RegolithMine,
    K::He3Extractor,
    K::Factory,
    K::Launchpad,
    K::MassDriver,
    K::Shipyard,
    K::MoxiePlant,
    K::SabatierPlant,
    K::GeothermalPlant,
    K::Reactor,
    K::MarsLaunchpad,
    K::AtmoProcessor,
    K::MethaneHarvester,
    K::TholinRefinery,
    K::CryoTurbine,
    K::RtgArray,
    K::AeroHub,
    K::OceanDrill,
    K::TitanSpaceport,
    K::BrineExtractor,
    K::OrganicClayLab,
    K::SolarConcentrator,
    K::BeltDrydock,
    K::IceVaultHabitat,
    K::RadiolysisCollector,
    K::TidalHarness,
    K::CryobotDock,
    K::AstroBioLab,
    K::JovianLaunchpad,
    K::GlacierExtractor,
    K::CryoCalderaTap,
    K::KuiperBeacon,
    K::InterstellarDrydock,
    K::ComputeCore,
    K::PointDefense,
];

/// Whether `kind` is an ASI-era structure (requires `asi_enabled` in `GameSetup`).
pub const fn is_asi_structure(kind: K) -> bool {
    matches!(kind, K::ComputeCore | K::PointDefense)
}

/// Whether a player may order this kind (the founding Base cannot be built).
pub const fn is_orderable(kind: K) -> bool {
    !matches!(kind, K::Base)
}

/// Whether `kind` may be constructed on `layer`.
pub const fn available_on(kind: K, layer: LayerId) -> bool {
    match layer {
        LayerId::Moon => matches!(
            kind,
            K::Outpost
                | K::Habitat
                | K::SolarArray
                | K::IceMiner
                | K::Electrolyzer
                | K::Greenhouse
                | K::RegolithMine
                | K::He3Extractor
                | K::Factory
                | K::Launchpad
                | K::MassDriver
                | K::Shipyard
                | K::ComputeCore
                | K::PointDefense
        ),
        LayerId::Mars => matches!(
            kind,
            K::Outpost
                | K::Habitat
                | K::SolarArray
                | K::IceMiner
                | K::Greenhouse
                | K::RegolithMine
                | K::MoxiePlant
                | K::SabatierPlant
                | K::GeothermalPlant
                | K::Reactor
                | K::MarsLaunchpad
                | K::AtmoProcessor
                | K::ComputeCore
                | K::PointDefense
        ),
        LayerId::Titan => matches!(
            kind,
            K::Outpost
                | K::Habitat
                | K::IceMiner
                | K::Electrolyzer
                | K::Greenhouse
                | K::RegolithMine
                | K::Reactor
                | K::MethaneHarvester
                | K::TholinRefinery
                | K::CryoTurbine
                | K::RtgArray
                | K::AeroHub
                | K::OceanDrill
                | K::TitanSpaceport
                | K::ComputeCore
                | K::PointDefense
        ),
        LayerId::Ceres => matches!(
            kind,
            K::Outpost
                | K::Habitat
                | K::SolarArray
                | K::IceMiner
                | K::Electrolyzer
                | K::Greenhouse
                | K::RegolithMine
                | K::Reactor
                | K::RtgArray
                | K::BrineExtractor
                | K::OrganicClayLab
                | K::SolarConcentrator
                | K::BeltDrydock
                | K::ComputeCore
                | K::PointDefense
        ),
        LayerId::Europa => matches!(
            kind,
            K::Outpost
                | K::IceMiner
                | K::Electrolyzer
                | K::Greenhouse
                | K::RegolithMine
                | K::Reactor
                | K::RtgArray
                | K::IceVaultHabitat
                | K::RadiolysisCollector
                | K::TidalHarness
                | K::CryobotDock
                | K::AstroBioLab
                | K::JovianLaunchpad
                | K::ComputeCore
                | K::PointDefense
        ),
        LayerId::Pluto => matches!(
            kind,
            K::Outpost
                | K::Habitat
                | K::IceMiner
                | K::Electrolyzer
                | K::Greenhouse
                | K::RtgArray
                | K::Reactor
                | K::TholinRefinery
                | K::GlacierExtractor
                | K::CryoCalderaTap
                | K::KuiperBeacon
                | K::InterstellarDrydock
                | K::ComputeCore
                | K::PointDefense
        ),
        LayerId::Orbit => false,
    }
}

/// Construction cost, paid when the order is accepted.
pub const fn cost(kind: K) -> Stock {
    match kind {
        K::Base => Stock::ZERO,
        K::Outpost => Stock::ZERO.with(R::Minerals, 40).with(R::Credits, 30),
        K::Habitat => Stock::ZERO.with(R::Minerals, 60).with(R::Credits, 40),
        K::SolarArray => Stock::ZERO.with(R::Minerals, 40).with(R::Credits, 30),
        K::IceMiner => Stock::ZERO.with(R::Minerals, 50).with(R::Credits, 40),
        K::Electrolyzer => Stock::ZERO.with(R::Minerals, 50).with(R::Credits, 50),
        K::Greenhouse => Stock::ZERO.with(R::Minerals, 45).with(R::Credits, 45),
        K::RegolithMine => Stock::ZERO.with(R::Minerals, 30).with(R::Credits, 30),
        K::He3Extractor => Stock::ZERO.with(R::Minerals, 70).with(R::Credits, 60),
        K::Factory => Stock::ZERO.with(R::Minerals, 100).with(R::Credits, 80),
        K::Launchpad => Stock::ZERO.with(R::Minerals, 80).with(R::Credits, 100),
        K::MassDriver => Stock::ZERO.with(R::Minerals, 480).with(R::Credits, 600),
        K::Shipyard => Stock::ZERO.with(R::Minerals, 400).with(R::Credits, 460),
        K::MoxiePlant => Stock::ZERO.with(R::Minerals, 45).with(R::Credits, 45),
        K::SabatierPlant => Stock::ZERO.with(R::Minerals, 60).with(R::Credits, 55),
        K::GeothermalPlant => Stock::ZERO.with(R::Minerals, 70).with(R::Credits, 70),
        K::Reactor => Stock::ZERO.with(R::Minerals, 90).with(R::Credits, 100),
        K::MarsLaunchpad => Stock::ZERO.with(R::Minerals, 110).with(R::Credits, 110),
        K::AtmoProcessor => Stock::ZERO.with(R::Minerals, 95).with(R::Credits, 90),
        K::MethaneHarvester => Stock::ZERO.with(R::Minerals, 50).with(R::Credits, 45),
        K::TholinRefinery => Stock::ZERO.with(R::Minerals, 65).with(R::Credits, 60),
        K::CryoTurbine => Stock::ZERO.with(R::Minerals, 45).with(R::Credits, 40),
        K::RtgArray => Stock::ZERO.with(R::Minerals, 75).with(R::Credits, 75),
        K::AeroHub => Stock::ZERO.with(R::Minerals, 70).with(R::Credits, 65),
        K::OceanDrill => Stock::ZERO.with(R::Minerals, 95).with(R::Credits, 90),
        K::TitanSpaceport => Stock::ZERO.with(R::Minerals, 105).with(R::Credits, 105),
        K::BrineExtractor => Stock::ZERO.with(R::Minerals, 55).with(R::Credits, 45),
        K::OrganicClayLab => Stock::ZERO.with(R::Minerals, 60).with(R::Credits, 55),
        K::SolarConcentrator => Stock::ZERO.with(R::Minerals, 45).with(R::Credits, 40),
        K::BeltDrydock => Stock::ZERO.with(R::Minerals, 110).with(R::Credits, 100),
        K::IceVaultHabitat => Stock::ZERO.with(R::Minerals, 70).with(R::Credits, 50),
        K::RadiolysisCollector => Stock::ZERO.with(R::Minerals, 50).with(R::Credits, 45),
        K::TidalHarness => Stock::ZERO.with(R::Minerals, 60).with(R::Credits, 55),
        K::CryobotDock => Stock::ZERO.with(R::Minerals, 85).with(R::Credits, 80),
        K::AstroBioLab => Stock::ZERO.with(R::Minerals, 75).with(R::Credits, 75),
        K::JovianLaunchpad => Stock::ZERO.with(R::Minerals, 115).with(R::Credits, 110),
        K::GlacierExtractor => Stock::ZERO.with(R::Minerals, 60).with(R::Credits, 60),
        K::CryoCalderaTap => Stock::ZERO.with(R::Minerals, 85).with(R::Credits, 85),
        K::KuiperBeacon => Stock::ZERO.with(R::Minerals, 95).with(R::Credits, 95),
        K::InterstellarDrydock => Stock::ZERO
            .with(R::Minerals, 320)
            .with(R::Credits, 220)
            .with(R::Helium3, 35)
            .with(R::Hydrocarbons, 100)
            .with(R::Propellant, 130)
            .with(R::BioData, 80),
        K::ComputeCore => Stock::ZERO.with(R::Minerals, 140).with(R::Credits, 160),
        K::PointDefense => Stock::ZERO.with(R::Minerals, 90).with(R::Credits, 110),
    }
}

/// Turns until the structure is operational (an order on turn `t` produces from turn `t + n`).
pub const fn build_turns(kind: K) -> u8 {
    match kind {
        K::Base => 0,
        K::Outpost | K::SolarArray | K::RegolithMine | K::CryoTurbine | K::SolarConcentrator => 1,
        K::Habitat
        | K::IceMiner
        | K::Electrolyzer
        | K::Greenhouse
        | K::MoxiePlant
        | K::SabatierPlant
        | K::MethaneHarvester
        | K::TholinRefinery
        | K::RtgArray
        | K::AeroHub
        | K::BrineExtractor
        | K::OrganicClayLab
        | K::IceVaultHabitat
        | K::RadiolysisCollector
        | K::TidalHarness
        | K::AstroBioLab
        | K::GlacierExtractor
        | K::PointDefense => 2,
        K::He3Extractor
        | K::Factory
        | K::Launchpad
        | K::GeothermalPlant
        | K::Reactor
        | K::MarsLaunchpad
        | K::AtmoProcessor
        | K::OceanDrill
        | K::TitanSpaceport
        | K::BeltDrydock
        | K::CryobotDock
        | K::JovianLaunchpad
        | K::CryoCalderaTap
        | K::KuiperBeacon
        | K::ComputeCore => 3,
        K::InterstellarDrydock => 8,
        K::Shipyard => 5,
        K::MassDriver => 6,
    }
}

/// Per-turn production of an operational structure.
pub const fn output(kind: K) -> Stock {
    match kind {
        K::Base => Stock::ZERO
            .with(R::Credits, 20)
            .with(R::Minerals, 4)
            .with(R::Energy, 10),
        K::Outpost => Stock::ZERO.with(R::Minerals, 3),
        K::SolarArray => Stock::ZERO.with(R::Energy, 10),
        K::IceMiner => Stock::ZERO.with(R::Water, 8),
        K::Electrolyzer => Stock::ZERO.with(R::Oxygen, 6).with(R::Propellant, 2),
        K::Greenhouse => Stock::ZERO.with(R::Food, 6),
        K::RegolithMine => Stock::ZERO.with(R::Minerals, 6),
        K::He3Extractor => Stock::ZERO.with(R::Helium3, 3),
        // Crew work: the reason to house people despite their life-support upkeep.
        K::Habitat => Stock::ZERO.with(R::Credits, 12),
        K::MoxiePlant => Stock::ZERO.with(R::Oxygen, 8),
        K::SabatierPlant => Stock::ZERO.with(R::Propellant, 6),
        K::GeothermalPlant => Stock::ZERO.with(R::Energy, 18),
        K::Reactor => Stock::ZERO.with(R::Energy, 24),
        K::MethaneHarvester => Stock::ZERO.with(R::Hydrocarbons, 8),
        K::TholinRefinery => Stock::ZERO.with(R::Minerals, 8).with(R::Credits, 10),
        K::CryoTurbine => Stock::ZERO.with(R::Energy, 11),
        K::RtgArray => Stock::ZERO.with(R::Energy, 12),
        K::AeroHub => Stock::ZERO.with(R::Credits, 8),
        K::OceanDrill => Stock::ZERO.with(R::Water, 6),
        K::BrineExtractor => Stock::ZERO
            .with(R::Water, 7)
            .with(R::Minerals, 5)
            .with(R::BioData, 3),
        K::OrganicClayLab => Stock::ZERO
            .with(R::Food, 7)
            .with(R::Credits, 6)
            .with(R::BioData, 4),
        K::SolarConcentrator => Stock::ZERO.with(R::Energy, 11),
        K::BeltDrydock => Stock::ZERO.with(R::Minerals, 4),
        K::IceVaultHabitat => Stock::ZERO.with(R::Credits, 14),
        K::RadiolysisCollector => Stock::ZERO.with(R::Oxygen, 6).with(R::Propellant, 3),
        K::TidalHarness => Stock::ZERO.with(R::Energy, 15),
        K::CryobotDock => Stock::ZERO.with(R::Water, 7).with(R::BioData, 3),
        K::AstroBioLab => Stock::ZERO.with(R::BioData, 5).with(R::Credits, 4),
        K::GlacierExtractor => Stock::ZERO.with(R::Hydrocarbons, 8).with(R::Propellant, 5),
        K::CryoCalderaTap => Stock::ZERO
            .with(R::Water, 10)
            .with(R::Energy, 16)
            .with(R::BioData, 5),
        K::KuiperBeacon | K::InterstellarDrydock => Stock::ZERO,
        K::Factory
        | K::Launchpad
        | K::MassDriver
        | K::Shipyard
        | K::MarsLaunchpad
        | K::AtmoProcessor
        | K::TitanSpaceport
        | K::JovianLaunchpad
        | K::ComputeCore
        | K::PointDefense => Stock::ZERO,
    }
}

/// Per-turn upkeep of an operational structure. Crew life support is part of the Base and Habitat upkeep.
pub const fn upkeep(kind: K) -> Stock {
    match kind {
        K::Base => Stock::ZERO
            .with(R::Oxygen, 2)
            .with(R::Water, 2)
            .with(R::Food, 2),
        K::Habitat | K::IceVaultHabitat => Stock::ZERO
            .with(R::Oxygen, 3)
            .with(R::Water, 2)
            .with(R::Food, 3)
            .with(R::Energy, 2),
        K::IceMiner => Stock::ZERO.with(R::Energy, 3),
        K::Electrolyzer => Stock::ZERO.with(R::Water, 3).with(R::Energy, 4),
        K::Greenhouse => Stock::ZERO.with(R::Water, 2).with(R::Energy, 3),
        K::RegolithMine => Stock::ZERO.with(R::Energy, 2),
        K::He3Extractor => Stock::ZERO.with(R::Energy, 3),
        K::Factory => Stock::ZERO.with(R::Energy, 4),
        K::Launchpad => Stock::ZERO.with(R::Energy, 2),
        K::MassDriver => Stock::ZERO.with(R::Energy, 6),
        K::Shipyard => Stock::ZERO.with(R::Energy, 5),
        K::MoxiePlant => Stock::ZERO.with(R::Energy, 3),
        K::SabatierPlant => Stock::ZERO.with(R::Water, 3).with(R::Energy, 4),
        K::Reactor => Stock::ZERO.with(R::Water, 1),
        K::MarsLaunchpad => Stock::ZERO.with(R::Energy, 4),
        K::AtmoProcessor => Stock::ZERO.with(R::Water, 2).with(R::Energy, 5),
        K::MethaneHarvester => Stock::ZERO.with(R::Energy, 3),
        K::TholinRefinery => Stock::ZERO
            .with(R::Hydrocarbons, 3)
            .with(R::Water, 1)
            .with(R::Energy, 4),
        K::AeroHub => Stock::ZERO.with(R::Hydrocarbons, 2).with(R::Energy, 3),
        K::OceanDrill => Stock::ZERO.with(R::Hydrocarbons, 3).with(R::Energy, 5),
        K::TitanSpaceport => Stock::ZERO.with(R::Hydrocarbons, 4).with(R::Energy, 4),
        K::BrineExtractor => Stock::ZERO.with(R::Energy, 3),
        K::OrganicClayLab => Stock::ZERO.with(R::Water, 2).with(R::Energy, 3),
        K::BeltDrydock => Stock::ZERO.with(R::Minerals, 3).with(R::Energy, 4),
        K::RadiolysisCollector => Stock::ZERO.with(R::Energy, 3),
        K::CryobotDock => Stock::ZERO.with(R::Energy, 5),
        K::AstroBioLab => Stock::ZERO.with(R::Water, 2).with(R::Energy, 4),
        K::JovianLaunchpad => Stock::ZERO.with(R::Energy, 4),
        K::GlacierExtractor => Stock::ZERO.with(R::Energy, 4),
        K::CryoCalderaTap => Stock::ZERO.with(R::Energy, 4),
        K::KuiperBeacon => Stock::ZERO.with(R::Energy, 4),
        K::InterstellarDrydock => Stock::ZERO.with(R::Energy, 8),
        K::ComputeCore => Stock::ZERO.with(R::Energy, 8).with(R::Water, 2),
        K::PointDefense => Stock::ZERO.with(R::Energy, 4),
        K::Outpost
        | K::SolarArray
        | K::GeothermalPlant
        | K::CryoTurbine
        | K::RtgArray
        | K::SolarConcentrator
        | K::TidalHarness => Stock::ZERO,
    }
}

/// Whether `kind` may be placed on `tile` (terrain, light, deposit). Range and occupancy are checked elsewhere.
pub fn allowed_on(kind: K, tile: &Tile) -> bool {
    let has = |d: DepositKind| tile.deposit.is_some_and(|x| x.kind == d);
    match kind {
        // Water ice lies in permanently shadowed crater floors on the Moon, plains on Mars, or highlands on Titan.
        K::IceMiner => {
            has(DepositKind::WaterIce)
                && !matches!(tile.terrain, Terrain::Peak | Terrain::HydrocarbonSea)
        }
        // Methane harvesters tap liquid hydrocarbon lakes and seas on Titan.
        K::MethaneHarvester => has(DepositKind::HydrocarbonLake) && tile.terrain != Terrain::Peak,
        // Brine extractors tap Occator-style carbonate brine faculae across plains or crater floors/rims.
        K::BrineExtractor => {
            has(DepositKind::BrineFacula)
                && !matches!(tile.terrain, Terrain::Peak | Terrain::HydrocarbonSea)
        }
        // Cryobots melt into plume vents on fractured chaos margins or plains/highlands.
        K::CryobotDock => {
            has(DepositKind::PlumeVent)
                && !matches!(tile.terrain, Terrain::Peak | Terrain::HydrocarbonSea)
        }
        K::GlacierExtractor => has(DepositKind::NitrogenIce) && tile.terrain != Terrain::Peak,
        K::CryoCalderaTap => has(DepositKind::CryoCaldera) && tile.terrain != Terrain::Peak,
        _ if !tile.terrain.is_buildable() => false,
        K::SolarArray => !matches!(
            tile.light,
            Light::PermanentShadow | Light::DenseHaze | Light::JovianDim | Light::DeepFreeze
        ),
        K::He3Extractor => has(DepositKind::Helium3),
        K::RegolithMine => has(DepositKind::Minerals),
        K::GeothermalPlant => has(DepositKind::Geothermal),
        K::TholinRefinery => has(DepositKind::TholinDunes) || has(DepositKind::DeepTholin),
        K::OceanDrill => has(DepositKind::CryoVent),
        K::OrganicClayLab => has(DepositKind::OrganicClay),
        K::TidalHarness => has(DepositKind::LineaeCrack),
        K::ComputeCore => matches!(tile.terrain, Terrain::Plain | Terrain::Highland),
        K::PointDefense => matches!(
            tile.terrain,
            Terrain::Plain | Terrain::Highland | Terrain::CraterRim
        ),
        _ => true,
    }
}

/// Output multiplier (permille) of a solar array on this tile: eternal light doubles it, dense haze/Jovian dim zeroes it.
pub fn solar_permille(tile: &Tile) -> i64 {
    match tile.light {
        Light::EternalLight => 2000,
        Light::DenseHaze | Light::JovianDim | Light::DeepFreeze => 0,
        Light::DimSolar => 200,
        Light::Variable | Light::PermanentShadow => 1000,
    }
}
