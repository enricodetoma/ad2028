//! Building table: costs, construction time, per-turn output and upkeep, placement and layer rules.
//! Placeholder balance values: tune with the sim CLI.

use crate::layer::LayerId;
use crate::map::{DepositKind, Light, Terrain, Tile};
use crate::resources::{ResourceKind as R, Stock};
use crate::state::StructureKind as K;

/// Kinds a player can order on the Moon, in code order.
pub const BUILDABLE: [K; 12] = [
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
];

/// Kinds a player can order on Mars, in code order.
pub const MARS_BUILDABLE: [K; 12] = [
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
];

/// All structure kinds that can stand on a surface map (the founding Base plus buildable kinds).
pub const ALL: [K; 19] = [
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
];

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
    }
}

/// Turns until the structure is operational (an order on turn `t` produces from turn `t + n`).
pub const fn build_turns(kind: K) -> u8 {
    match kind {
        K::Base => 0,
        K::Outpost | K::SolarArray | K::RegolithMine => 1,
        K::Habitat
        | K::IceMiner
        | K::Electrolyzer
        | K::Greenhouse
        | K::MoxiePlant
        | K::SabatierPlant => 2,
        K::He3Extractor
        | K::Factory
        | K::Launchpad
        | K::GeothermalPlant
        | K::Reactor
        | K::MarsLaunchpad
        | K::AtmoProcessor => 3,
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
        K::Factory
        | K::Launchpad
        | K::MassDriver
        | K::Shipyard
        | K::MarsLaunchpad
        | K::AtmoProcessor => Stock::ZERO,
    }
}

/// Per-turn upkeep of an operational structure. Crew life support is part of the Base and Habitat upkeep.
pub const fn upkeep(kind: K) -> Stock {
    match kind {
        K::Base => Stock::ZERO
            .with(R::Oxygen, 2)
            .with(R::Water, 2)
            .with(R::Food, 2),
        K::Habitat => Stock::ZERO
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
        K::Outpost | K::SolarArray | K::GeothermalPlant => Stock::ZERO,
    }
}

/// Whether `kind` may be placed on `tile` (terrain, light, deposit). Range and occupancy are checked elsewhere.
pub fn allowed_on(kind: K, tile: &Tile) -> bool {
    let has = |d: DepositKind| tile.deposit.is_some_and(|x| x.kind == d);
    match kind {
        // Water ice lies in permanently shadowed crater floors on the Moon, or under plains on Mars.
        K::IceMiner => has(DepositKind::WaterIce) && tile.terrain != Terrain::Peak,
        _ if !tile.terrain.is_buildable() => false,
        K::SolarArray => tile.light != Light::PermanentShadow,
        K::He3Extractor => has(DepositKind::Helium3),
        K::RegolithMine => has(DepositKind::Minerals),
        K::GeothermalPlant => has(DepositKind::Geothermal),
        _ => true,
    }
}

/// Output multiplier (permille) of a solar array on this tile: eternal light doubles it.
pub fn solar_permille(tile: &Tile) -> i64 {
    if tile.light == Light::EternalLight {
        2000
    } else {
        1000
    }
}
