//! Player orders. A turn is resolved from every player's submission at once.

use crate::hex::HexCoord;
use crate::ids::PlayerId;

/// Orders resolve phase by phase, in this fixed order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum OrderPhase {
    /// Founding structures.
    Construction = 0,
}

/// Something a player asks for during a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Order {
    /// Found an outpost on a hex.
    BuildOutpost {
        /// Target hex.
        coord: HexCoord,
    },
}

impl Order {
    /// The phase this order resolves in.
    pub const fn phase(&self) -> OrderPhase {
        match self {
            Order::BuildOutpost { .. } => OrderPhase::Construction,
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
}

impl RejectReason {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}
