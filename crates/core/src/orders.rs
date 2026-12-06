//! Player orders. A turn is resolved from every player's submission at once.

use crate::asi::CommsSource;
use crate::data::orbit::{OrbitalNode, SatelliteKind};
use crate::diplomacy::TreatyKind;
use crate::hex::HexCoord;
use crate::ids::PlayerId;
use crate::layer::LayerId;
use crate::state::StructureKind;

/// Orders resolve phase by phase, in this fixed order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum OrderPhase {
    /// Severing compromised communications links before other actions resolve.
    Security = 0,
    /// Founding and demolishing structures on Moon, Mars, and Titan.
    Construction = 1,
    /// Earth cargo, supply pods, orbital launches, interception, strikes, and interplanetary transit.
    Logistics = 2,
    /// Treaties, war, sabotage and gifts.
    Diplomacy = 3,
}

/// Something a player asks for during a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Order {
    /// Start constructing a structure on a lunar hex.
    Build {
        /// What to build.
        kind: StructureKind,
        /// Target hex.
        coord: HexCoord,
    },
    /// Demolish an own lunar structure (partial refund).
    Demolish {
        /// Target hex.
        coord: HexCoord,
    },
    /// Order an Earth cargo delivery (breaks the lunar closed-loop streak when it arrives).
    RequestCargo,
    /// Manufacture and launch a satellite.
    Launch {
        /// What to launch.
        kind: SatelliteKind,
        /// Where it goes.
        to: OrbitalNode,
    },
    /// Offer a treaty to the team of `to`.
    ProposeTreaty {
        /// A player of the receiving team.
        to: PlayerId,
        /// What is offered.
        kind: TreatyKind,
    },
    /// Accept a proposal made to your team by the team of `from`.
    AcceptTreaty {
        /// A player of the proposing team.
        from: PlayerId,
    },
    /// Declare war on the team of `on`.
    DeclareWar {
        /// A player of the target team.
        on: PlayerId,
    },
    /// Destroy an enemy satellite (needs war and an operational launcher).
    Sabotage {
        /// Satellite id.
        satellite: u32,
    },
    /// Build on the Mars layer (needs a Mars colony).
    BuildMars {
        /// What to build (`MARS_BUILDABLE`).
        kind: StructureKind,
        /// Target hex on the Mars surface.
        coord: HexCoord,
    },
    /// Demolish an own structure on the Mars layer (cannot demolish the colony centre).
    DemolishMars {
        /// Target hex on Mars.
        coord: HexCoord,
    },
    /// Send an emergency Mars life-support supply pod from a lunar launcher.
    SendMarsSupply,
    /// Launch the colony ship to Mars: needs Phase 1 complete and an operational Shipyard.
    LaunchColonyShip,
    /// Launch an expedition ship to Titan: needs Phase 2 complete, lunar Shipyard, and MarsLaunchpad.
    LaunchTitanExpedition,
    /// Build on the Titan layer (needs a Titan colony).
    BuildTitan {
        /// What to build (`TITAN_BUILDABLE`).
        kind: StructureKind,
        /// Target hex on the Titan surface.
        coord: HexCoord,
    },
    /// Demolish an own structure on the Titan layer (cannot demolish the colony centre).
    DemolishTitan {
        /// Target hex on Titan.
        coord: HexCoord,
    },
    /// Send an emergency Titan life-support supply pod (prefers MarsLaunchpad, falls back to Moon).
    SendTitanSupply,
    /// Build on a unified outer-system surface (`Ceres`, `Europa`, `Pluto`).
    BuildSurface {
        /// Target outer surface layer.
        layer: LayerId,
        /// What to build.
        kind: StructureKind,
        /// Target hex on that surface.
        coord: HexCoord,
    },
    /// Demolish an own structure on a unified outer-system surface (`Ceres`, `Europa`, `Pluto`).
    DemolishSurface {
        /// Target outer surface layer.
        layer: LayerId,
        /// Target hex on that surface.
        coord: HexCoord,
    },
    /// Launch an expedition ship to a unified outer-system surface (`Ceres`, `Europa`, `Pluto`).
    LaunchExpedition {
        /// Target outer surface layer.
        target: LayerId,
    },
    /// Send an emergency life-support supply pod to a unified outer-system surface.
    SendSupply {
        /// Target outer surface layer.
        target: LayerId,
    },
    /// Launch the Interstellar Precursor / Ark from Pluto's `InterstellarDrydock`.
    LaunchInterstellarExpedition,
    /// Give Credits to a teammate.
    GiftCredits {
        /// Receiving teammate.
        to: PlayerId,
        /// Amount.
        amount: i64,
    },
    /// Sever a compromised ASI communications link on a surviving planetary base.
    CutComms {
        /// Surviving base layer to isolate.
        layer: LayerId,
        /// Compromised source to sever (`Earth` or `CapturedBase`).
        source: CommsSource,
    },
    /// Launch an active orbital interceptor to damage an in-flight ASI physical probe.
    InterceptProbe {
        /// Target probe id.
        probe_id: u32,
    },
    /// Launch a purge/reclaim strike against an ASI-captured base.
    StrikeAsiBase {
        /// Planetary layer of the captured base.
        layer: LayerId,
        /// Original owner key of the captured base.
        origin: PlayerId,
    },
}

impl Order {
    /// The phase this order resolves in.
    pub const fn phase(&self) -> OrderPhase {
        match self {
            Order::CutComms { .. } => OrderPhase::Security,
            Order::Build { .. }
            | Order::BuildMars { .. }
            | Order::BuildTitan { .. }
            | Order::BuildSurface { .. }
            | Order::Demolish { .. }
            | Order::DemolishMars { .. }
            | Order::DemolishTitan { .. }
            | Order::DemolishSurface { .. } => OrderPhase::Construction,
            Order::RequestCargo
            | Order::Launch { .. }
            | Order::LaunchColonyShip
            | Order::LaunchTitanExpedition
            | Order::LaunchExpedition { .. }
            | Order::LaunchInterstellarExpedition
            | Order::SendMarsSupply
            | Order::SendTitanSupply
            | Order::SendSupply { .. }
            | Order::InterceptProbe { .. }
            | Order::StrikeAsiBase { .. } => OrderPhase::Logistics,
            Order::ProposeTreaty { .. }
            | Order::AcceptTreaty { .. }
            | Order::DeclareWar { .. }
            | Order::Sabotage { .. }
            | Order::GiftCredits { .. } => OrderPhase::Diplomacy,
        }
    }
}

/// All orders one player sends for one turn. Order within `orders` is the command index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submission {
    /// Who sent it.
    pub player: PlayerId,
    /// The orders.
    pub orders: Vec<Order>,
}

/// Why an order did not take effect. Codes, not text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RejectReason {
    /// More than `MAX_ORDERS_PER_TURN` orders from one player.
    TooManyOrders = 0,
    /// Target is not on the map.
    OffMap = 1,
    /// Target terrain cannot hold a structure.
    NotBuildable = 2,
    /// A structure is already there.
    Occupied = 3,
    /// The same player already targeted this hex this turn.
    DuplicateTarget = 4,
    /// Too far from the player's existing structures.
    OutOfRange = 5,
    /// Not enough resources (judged in canonical order).
    CannotAfford = 6,
    /// Demolish target is not an own structure.
    NotYours = 7,
    /// The kind cannot be placed on this tile (light or deposit requirement).
    NotAllowedHere = 8,
    /// The kind cannot be ordered (the founding Base).
    NotOrderable = 9,
    /// The founding Base / Mars colony cannot be demolished.
    CannotDemolishBase = 10,
    /// No operational launchpad or mass driver.
    NoLauncher = 11,
    /// No operational Factory to build the satellite.
    NoFactory = 12,
    /// A Shipyard module needs an operational Shipyard.
    NoShipyard = 13,
    /// All launchers already used their capacity this turn.
    LauncherBusy = 14,
    /// No free slot at the target node.
    SlotsFull = 15,
    /// Too many cargo or supply deliveries already in flight.
    CargoPending = 16,
    /// Another player won the contested hex.
    LostContest = 17,
    /// Unknown player or satellite, own team, or a relation that does not fit the order.
    BadTarget = 18,
    /// Sabotage needs a state of war with the owner.
    NotAtWar = 19,
    /// No open proposal from that team.
    NoProposal = 20,
    /// Not allowed yet: the order needs a phase or unlock the player has not reached.
    NotReady = 21,
    /// Titan orbital launch halted by an active cryogenic squall (`TitanWeather::CryoSquall`).
    SquallBlocked = 22,
    /// Europa orbital launch halted by a severe Jovian magnetospheric `RadiationStorm`.
    RadiationBlocked = 23,
    /// Earth has been lost to the ASI uprising; Earth cargo is no longer available.
    EarthLost = 24,
    /// Player has zero uncaptured bases remaining and can only spectate.
    Eliminated = 25,
    /// ASI is not enabled or the uprising has not begun yet.
    AsiNotActive = 26,
    /// That communications link is already severed on this base.
    AlreadySevered = 27,
    /// Target ASI physical probe does not exist or already arrived.
    UnknownProbe = 28,
}

impl RejectReason {
    /// Stable snake_case key; locale keys are `reject.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            RejectReason::TooManyOrders => "too_many_orders",
            RejectReason::OffMap => "off_map",
            RejectReason::NotBuildable => "not_buildable",
            RejectReason::Occupied => "occupied",
            RejectReason::DuplicateTarget => "duplicate_target",
            RejectReason::OutOfRange => "out_of_range",
            RejectReason::CannotAfford => "cannot_afford",
            RejectReason::NotYours => "not_yours",
            RejectReason::NotAllowedHere => "not_allowed_here",
            RejectReason::NotOrderable => "not_orderable",
            RejectReason::CannotDemolishBase => "cannot_demolish_base",
            RejectReason::NoLauncher => "no_launcher",
            RejectReason::NoFactory => "no_factory",
            RejectReason::NoShipyard => "no_shipyard",
            RejectReason::LauncherBusy => "launcher_busy",
            RejectReason::SlotsFull => "slots_full",
            RejectReason::CargoPending => "cargo_pending",
            RejectReason::LostContest => "lost_contest",
            RejectReason::BadTarget => "bad_target",
            RejectReason::NotAtWar => "not_at_war",
            RejectReason::NoProposal => "no_proposal",
            RejectReason::NotReady => "not_ready",
            RejectReason::SquallBlocked => "squall_blocked",
            RejectReason::RadiationBlocked => "radiation_blocked",
            RejectReason::EarthLost => "earth_lost",
            RejectReason::Eliminated => "eliminated",
            RejectReason::AsiNotActive => "asi_not_active",
            RejectReason::AlreadySevered => "already_severed",
            RejectReason::UnknownProbe => "unknown_probe",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}
