//! Axial hex coordinates (pointy-top convention) and basic hex geometry.
//!
//! All iteration orders below are fixed and documented so results are reproducible.

use core::cmp::Ordering;

use crate::hash::Fnv1a64;

/// One of the six neighbour directions, in canonical (counter-clockwise from east) order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HexDir {
    /// `(+1, 0)`
    East,
    /// `(+1, -1)`
    NorthEast,
    /// `(0, -1)`
    NorthWest,
    /// `(-1, 0)`
    West,
    /// `(-1, +1)`
    SouthWest,
    /// `(0, +1)`
    SouthEast,
}

impl HexDir {
    /// All directions in canonical order.
    pub const ALL: [HexDir; 6] = [
        HexDir::East,
        HexDir::NorthEast,
        HexDir::NorthWest,
        HexDir::West,
        HexDir::SouthWest,
        HexDir::SouthEast,
    ];

    /// The `(dq, dr)` step of this direction.
    pub const fn delta(self) -> (i32, i32) {
        match self {
            HexDir::East => (1, 0),
            HexDir::NorthEast => (1, -1),
            HexDir::NorthWest => (0, -1),
            HexDir::West => (-1, 0),
            HexDir::SouthWest => (-1, 1),
            HexDir::SouthEast => (0, 1),
        }
    }

    /// The opposite direction.
    pub const fn opposite(self) -> HexDir {
        match self {
            HexDir::East => HexDir::West,
            HexDir::NorthEast => HexDir::SouthWest,
            HexDir::NorthWest => HexDir::SouthEast,
            HexDir::West => HexDir::East,
            HexDir::SouthWest => HexDir::NorthEast,
            HexDir::SouthEast => HexDir::NorthWest,
        }
    }
}

/// Axial hex coordinate. The implicit third cube axis is `s = -q - r`.
///
/// `Ord` is row-major: by `r`, then by `q`. Coordinates are expected to stay well inside `i32`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HexCoord {
    /// Column axis.
    pub q: i32,
    /// Row axis.
    pub r: i32,
}

impl PartialOrd for HexCoord {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HexCoord {
    fn cmp(&self, other: &Self) -> Ordering {
        self.r.cmp(&other.r).then(self.q.cmp(&other.q))
    }
}

impl HexCoord {
    /// The origin `(0, 0)`.
    pub const ORIGIN: HexCoord = HexCoord { q: 0, r: 0 };

    /// Creates a coordinate.
    pub const fn new(q: i32, r: i32) -> Self {
        HexCoord { q, r }
    }

    /// The implicit third cube coordinate.
    pub const fn s(self) -> i32 {
        -self.q - self.r
    }

    /// Neighbour in the given direction.
    pub const fn neighbor(self, dir: HexDir) -> HexCoord {
        let (dq, dr) = dir.delta();
        HexCoord {
            q: self.q + dq,
            r: self.r + dr,
        }
    }

    /// The six neighbours in [`HexDir::ALL`] order.
    pub fn neighbors(self) -> [HexCoord; 6] {
        HexDir::ALL.map(|d| self.neighbor(d))
    }

    /// Hex distance (number of steps) between two coordinates.
    pub fn distance(self, other: HexCoord) -> u32 {
        let dq = (self.q - other.q).unsigned_abs();
        let dr = (self.r - other.r).unsigned_abs();
        let ds = (self.s() - other.s()).unsigned_abs();
        dq.max(dr).max(ds)
    }

    /// Cells at exactly `radius` steps from `self`, starting at the `West` corner and then
    /// walking NE, E, SE, SW, W, NW (a closed loop of adjacent cells). `radius == 0` yields just `self`.
    pub fn ring(self, radius: u32) -> Vec<HexCoord> {
        if radius == 0 {
            return vec![self];
        }
        let n = radius as i32;
        let (wq, wr) = HexDir::West.delta();
        let mut cur = HexCoord {
            q: self.q + wq * n,
            r: self.r + wr * n,
        };
        let mut out = Vec::with_capacity(6 * radius as usize);
        // Walking from the west corner, these directions trace the ring.
        for dir in [
            HexDir::NorthEast,
            HexDir::East,
            HexDir::SouthEast,
            HexDir::SouthWest,
            HexDir::West,
            HexDir::NorthWest,
        ] {
            for _ in 0..radius {
                out.push(cur);
                cur = cur.neighbor(dir);
            }
        }
        out
    }

    /// All cells within `radius` steps: the centre, then ring 1, ring 2, ... in ring order.
    pub fn spiral(self, radius: u32) -> Vec<HexCoord> {
        let mut out = Vec::with_capacity(hex_count(radius) as usize);
        for r in 0..=radius {
            out.extend(self.ring(r));
        }
        out
    }

    /// Mixes this coordinate into a state hash.
    pub fn hash_into(self, h: &mut Fnv1a64) {
        h.write_i32(self.q);
        h.write_i32(self.r);
    }
}

/// Number of cells in a hexagonal disc of the given radius: `3r(r+1) + 1`.
pub const fn hex_count(radius: u32) -> u32 {
    3 * radius * (radius + 1) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbors_are_at_distance_one_and_opposites_cancel() {
        let c = HexCoord::new(3, -2);
        for (i, n) in c.neighbors().iter().enumerate() {
            assert_eq!(c.distance(*n), 1);
            let d = HexDir::ALL[i];
            assert_eq!(n.neighbor(d.opposite()), c);
        }
    }

    #[test]
    fn distance_is_symmetric_and_zero_on_self() {
        let a = HexCoord::new(-4, 7);
        let b = HexCoord::new(2, -1);
        assert_eq!(a.distance(a), 0);
        assert_eq!(a.distance(b), b.distance(a));
        assert_eq!(a.distance(b), 8);
    }

    #[test]
    fn ring_sizes_and_distances() {
        let c = HexCoord::new(1, 1);
        assert_eq!(c.ring(0), vec![c]);
        for radius in 1..=6u32 {
            let ring = c.ring(radius);
            assert_eq!(ring.len(), 6 * radius as usize);
            assert!(ring.iter().all(|h| c.distance(*h) == radius));
            let mut sorted = ring.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), ring.len(), "ring has duplicates");
            // consecutive cells on a ring are adjacent (and it closes)
            for w in ring.windows(2) {
                assert_eq!(w[0].distance(w[1]), 1);
            }
            assert_eq!(ring[ring.len() - 1].distance(ring[0]), 1);
        }
    }

    #[test]
    fn spiral_covers_the_disc_exactly_once() {
        let c = HexCoord::ORIGIN;
        for radius in 0..=8u32 {
            let spiral = c.spiral(radius);
            assert_eq!(spiral.len() as u32, hex_count(radius));
            assert!(spiral.iter().all(|h| c.distance(*h) <= radius));
            let mut sorted = spiral.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), spiral.len());
        }
    }

    #[test]
    fn ordering_is_row_major() {
        let mut v = vec![
            HexCoord::new(1, 1),
            HexCoord::new(0, 1),
            HexCoord::new(5, 0),
        ];
        v.sort();
        assert_eq!(
            v,
            vec![
                HexCoord::new(5, 0),
                HexCoord::new(0, 1),
                HexCoord::new(1, 1)
            ]
        );
    }

    /// Golden hash: the canonical spiral order must never change silently.
    #[test]
    fn spiral_golden_hash() {
        let mut h = Fnv1a64::new();
        for c in HexCoord::ORIGIN.spiral(5) {
            c.hash_into(&mut h);
        }
        assert_eq!(h.finish(), GOLDEN_SPIRAL_5);
    }

    /// Recorded from the first run once the ring/spiral order was reviewed and the geometry tests passed.
    const GOLDEN_SPIRAL_5: u64 = 15_458_225_558_626_279_333;
}
