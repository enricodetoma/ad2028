//! Building table: costs, construction time, per-turn output and upkeep, placement rules.
//! Placeholder balance values: tune with the sim CLI.

use crate::map::{DepositKind, Light, Terrain, Tile};
use crate::resources::{ResourceKind as R, Stock};
use crate::state::StructureKind as K;

/// Kinds a player can order, in code order.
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

/// What can be built on Mars (the same kinds, a smaller set, at a higher price).
pub const MARS_BUILDABLE: [K; 6] = [
    K::Outpost,
    K::Habitat,
    K::SolarArray,
    K::IceMiner,
    K::Greenhouse,
    K::RegolithMine,
];

/// All structure kinds that can stand on the map (the founding Base plus the buildable ones).
pub const ALL: [K; 13] = [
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
];

/// Whether a player may order this kind (the founding Base cannot be built).
pub const fn is_orderable(kind: K) -> bool {
    !matches!(kind, K::Base)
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
        K::MassDriver => Stock::ZERO.with(R::Minerals, 420).with(R::Credits, 560),
        K::Shipyard => Stock::ZERO.with(R::Minerals, 350).with(R::Credits, 420),
    }
}

/// Turns until the structure is operational (an order on turn `t` produces from turn `t + n`).
pub const fn build_turns(kind: K) -> u8 {
    match kind {
        K::Base => 0,
        K::Outpost | K::SolarArray | K::RegolithMine => 1,
        K::Habitat | K::IceMiner | K::Electrolyzer | K::Greenhouse => 2,
        K::He3Extractor | K::Factory | K::Launchpad => 3,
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
        K::IceMiner => Stock::ZERO.with(R::Water, 6),
        K::Electrolyzer => Stock::ZERO.with(R::Oxygen, 6).with(R::Propellant, 2),
        K::Greenhouse => Stock::ZERO.with(R::Food, 6),
        K::RegolithMine => Stock::ZERO.with(R::Minerals, 6),
        K::He3Extractor => Stock::ZERO.with(R::Helium3, 3),
        // Crew work: the reason to house people despite their life-support upkeep.
        K::Habitat => Stock::ZERO.with(R::Credits, 12),
        K::Factory | K::Launchpad | K::MassDriver | K::Shipyard => Stock::ZERO,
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
        K::Outpost | K::SolarArray => Stock::ZERO,
    }
}

/// Whether `kind` may be placed on `tile` (terrain, light, deposit). Range and occupancy are checked elsewhere.
pub fn allowed_on(kind: K, tile: &Tile) -> bool {
    let has = |d: DepositKind| tile.deposit.is_some_and(|x| x.kind == d);
    match kind {
        // Water ice lies in permanently shadowed crater floors, which are not otherwise buildable.
        K::IceMiner => has(DepositKind::WaterIce) && tile.terrain != Terrain::Peak,
        _ if !tile.terrain.is_buildable() => false,
        K::SolarArray => tile.light != Light::PermanentShadow,
        K::He3Extractor => has(DepositKind::Helium3),
        K::RegolithMine => has(DepositKind::Minerals),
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
