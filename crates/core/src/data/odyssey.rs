//! Enceladus gateway and Pluto chapter balance tables.

use crate::resources::{ResourceKind as R, Stock};

/// Propellant multiplier for expeditions that bypass the Enceladus depot.
pub const ENCELADUS_BYPASS_PROPELLANT_PERMILLE: i64 = 2000;
/// Additional transit turns without an active own or allied depot.
pub const ENCELADUS_BYPASS_TRANSIT_PENALTY: u32 = 4;
/// Turns saved on supply shipments when a depot is active.
pub const DEPOT_SUPPLY_DISCOUNT: u32 = 2;
/// Research each operational plume spectrometer contributes per turn.
pub const ENCELADUS_SCIENCE_PER_PROBE: i64 = 6;
/// Total plume research needed to complete the Enceladus pillar.
pub const ENCELADUS_SCIENCE_TARGET: i64 = 42;
/// Shared output of an operational plume skimmer.
pub const ENCELADUS_SKIMMER_OUTPUT: Stock =
    Stock::ZERO.with(R::Propellant, 8).with(R::Hydrocarbons, 2);
/// Shared BioData output of a plume spectrometer.
pub const ENCELADUS_SPECTROMETER_OUTPUT: Stock = Stock::ZERO.with(R::BioData, 3);
/// Research total needed to complete the Titan pillar.
pub const TITAN_SCIENCE_TARGET: i64 = 80;
/// Research from each operational Titan ocean drill.
pub const TITAN_SCIENCE_PER_DRILL: i64 = 3;
/// Research from each operational Titan aerial survey base.
pub const TITAN_SCIENCE_PER_HUB: i64 = 2;
/// Research from each operational Titan methane harvester.
pub const TITAN_SCIENCE_PER_HARVESTER: i64 = 1;

/// Initial Pluto construction and local supply price multiplier.
pub const PLUTO_COST_PERMILLE: i64 = 1250;
/// Reduction in the price multiplier per beacon and optical relay.
pub const PLUTO_LOGISTICS_DISCOUNT: i64 = 150;
/// Pluto expedition cost before any route discounts or penalties.
pub const PLUTO_TRAVEL_COST: Stock = Stock::ZERO
    .with(R::Credits, 180)
    .with(R::Minerals, 140)
    .with(R::Propellant, 100);
/// Baseline expedition flight time from Titan.
pub const PLUTO_TRANSIT_TURNS: u32 = 7;
/// Base emergency supply pod cost before local logistics effects.
pub const PLUTO_SUPPLY_COST: Stock = Stock::ZERO.with(R::Propellant, 32).with(R::Credits, 35);
/// Baseline emergency supply flight time.
pub const PLUTO_SUPPLY_DELAY: u32 = 7;
/// Maximum outstanding Pluto supply pods per seat.
pub const PLUTO_MAX_SUPPLY_PENDING: usize = 2;
/// Life support delivered with the landing colony.
pub const PLUTO_LANDING_LIFE: Stock = Stock::ZERO
    .with(R::Oxygen, 90)
    .with(R::Water, 95)
    .with(R::Food, 90)
    .with(R::Energy, 100);
/// Resources delivered by one Pluto supply pod.
pub const PLUTO_SUPPLY_CONTENT: Stock = Stock::ZERO
    .with(R::Oxygen, 35)
    .with(R::Water, 45)
    .with(R::Food, 35)
    .with(R::Energy, 40);
/// Base production of the landing colony.
pub const PLUTO_COLONY_OUTPUT: Stock = Stock::ZERO
    .with(R::Energy, 9)
    .with(R::Credits, 12)
    .with(R::Minerals, 5);
/// Life support upkeep of the landing colony.
pub const PLUTO_COLONY_UPKEEP: Stock = Stock::ZERO
    .with(R::Oxygen, 2)
    .with(R::Water, 2)
    .with(R::Food, 2)
    .with(R::Energy, 3);
/// Consecutive self-sufficient turns required for the Kuiper outpost.
pub const PLUTO_FOOTHOLD_TURNS: u8 = 8;
/// Pluto research required to complete the synthesis.
pub const PLUTO_SCIENCE_TARGET: i64 = 500;
/// Research contributed by each operational caldera tap.
pub const PLUTO_SCIENCE_PER_TAP: i64 = 10;
/// Research contributed by each working deep-tholin refinery.
pub const PLUTO_SCIENCE_PER_THOLIN: i64 = 3;
/// Heating upkeep multiplier during atmospheric freeze-out.
pub const PLUTO_FREEZE_UPKEEP_PM: i64 = 1500;
/// Glacier extractor output multiplier during convection.
pub const PLUTO_GLACIER_OUTPUT_PM: i64 = 1500;
/// Vision radius reduction during freeze-out without an optical relay.
pub const PLUTO_FREEZE_VISION_PENALTY: u32 = 2;
/// Number of turns before the first active climate cycle.
pub const PLUTO_CYCLE_GRACE: u32 = 7;
/// Number of consecutive turns each active cycle lasts.
pub const PLUTO_CYCLE_DURATION: u8 = 3;
/// Quiet turns between active climate cycles.
pub const PLUTO_CYCLE_INTERVAL: u8 = 5;
/// Cost of launching a craft from a Kuiper beacon to Charon L1.
pub const PLUTO_ORBIT_LAUNCH_COST: Stock = Stock::ZERO.with(R::Propellant, 15).with(R::Credits, 15);
