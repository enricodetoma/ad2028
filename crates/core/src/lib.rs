//! Deterministic simulation core of A.D. 2028.
//!
//! Hard rules (see `AGENTS.md` §4):
//! * integer / fixed-point math only, no floating point;
//! * a single seeded PRNG owned by the game state, no clock, no I/O;
//! * no user-facing text: only stable ids and codes;
//! * no iteration over unordered collections where order affects results.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod fixed;
pub mod hash;
pub mod hex;
pub mod ids;
pub mod rng;

pub use fixed::Permille;
pub use hash::Fnv1a64;
pub use hex::{HexCoord, HexDir};
pub use ids::{PlayerId, TeamId};
pub use rng::Pcg32;
