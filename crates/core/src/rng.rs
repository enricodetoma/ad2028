//! PCG32 (XSH-RR, 64-bit state), implemented in-repo so results never depend on a dependency version.

use core::num::NonZeroU32;

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

/// The single seeded PRNG owned by the game state. `Clone` snapshots its exact position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

impl Pcg32 {
    /// Creates a generator from a `seed` and a `stream` selector (both fully deterministic).
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut rng = Pcg32 {
            state: 0,
            inc: (stream << 1) | 1,
        };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    /// Mixes the exact generator position into a state hash.
    pub fn hash_into(&self, h: &mut crate::hash::Fnv1a64) {
        h.write_u64(self.state);
        h.write_u64(self.inc);
    }

    /// Next uniformly distributed `u32`.
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Next uniformly distributed `u64` (two draws).
    pub fn next_u64(&mut self) -> u64 {
        let hi = u64::from(self.next_u32());
        let lo = u64::from(self.next_u32());
        (hi << 32) | lo
    }

    /// Uniform value in `0..bound` without modulo bias.
    pub fn below(&mut self, bound: NonZeroU32) -> u32 {
        let bound = bound.get();
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let r = self.next_u32();
            if r >= threshold {
                return r % bound;
            }
        }
    }

    /// Uniform index in `0..len`, or `None` if `len` is zero or does not fit in `u32`.
    pub fn pick_index(&mut self, len: usize) -> Option<usize> {
        let bound = NonZeroU32::new(u32::try_from(len).ok()?)?;
        Some(self.below(bound) as usize)
    }

    /// Uniform value in the inclusive range `lo..=hi`. If `hi < lo` the bounds are swapped.
    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        let (lo, hi) = if hi < lo { (hi, lo) } else { (lo, hi) };
        let span = (i64::from(hi) - i64::from(lo) + 1) as u64;
        if span > u64::from(u32::MAX) {
            // Full i32 range: every u32 maps to exactly one value.
            return lo.wrapping_add(self.next_u32() as i32);
        }
        let bound = NonZeroU32::new(span as u32).unwrap_or(NonZeroU32::MIN);
        lo.wrapping_add(self.below(bound) as i32)
    }

    /// `true` with probability `num / den` (always `false` if `den` is zero or `num == 0`).
    pub fn chance(&mut self, num: u32, den: u32) -> bool {
        match NonZeroU32::new(den) {
            Some(den) => self.below(den) < num,
            None => false,
        }
    }

    /// In-place Fisher–Yates shuffle.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        let mut i = items.len();
        while i > 1 {
            let bound = NonZeroU32::new(i as u32).unwrap_or(NonZeroU32::MIN);
            let j = self.below(bound) as usize;
            i -= 1;
            items.swap(i, j);
        }
    }

    /// Derives an independent generator (e.g. for map generation) and advances `self`.
    pub fn fork(&mut self, label: u64) -> Pcg32 {
        let seed = self.next_u64();
        Pcg32::new(seed, label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference vector from the official `pcg32-demo` (seed 42, stream 54).
    #[test]
    fn matches_reference_vector() {
        let mut rng = Pcg32::new(42, 54);
        let got: Vec<u32> = (0..6).map(|_| rng.next_u32()).collect();
        assert_eq!(
            got,
            [
                0xa15c_02b7,
                0x7b47_f409,
                0xba1d_3330,
                0x83d2_f293,
                0xbfa4_784b,
                0xcbed_606e
            ]
        );
    }

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Pcg32::new(7, 1);
        let mut b = Pcg32::new(7, 1);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut c = Pcg32::new(7, 2);
        assert_ne!(Pcg32::new(7, 1).next_u64(), c.next_u64());
    }

    #[test]
    fn below_stays_in_range() {
        let mut rng = Pcg32::new(1, 1);
        let bound = NonZeroU32::new(6).unwrap();
        let mut seen = [false; 6];
        for _ in 0..1000 {
            let v = rng.below(bound) as usize;
            seen[v] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn range_is_inclusive_and_handles_swapped_bounds() {
        let mut rng = Pcg32::new(3, 3);
        for _ in 0..1000 {
            let v = rng.range_i32(5, -5);
            assert!((-5..=5).contains(&v));
        }
        assert_eq!(rng.range_i32(4, 4), 4);
        let _ = rng.range_i32(i32::MIN, i32::MAX);
    }

    #[test]
    fn chance_edges() {
        let mut rng = Pcg32::new(9, 9);
        assert!(!rng.chance(0, 10));
        assert!(!rng.chance(1, 0));
        assert!(rng.chance(10, 10));
    }

    #[test]
    fn shuffle_is_a_deterministic_permutation() {
        let mut a: Vec<u32> = (0..20).collect();
        let mut b = a.clone();
        Pcg32::new(5, 5).shuffle(&mut a);
        Pcg32::new(5, 5).shuffle(&mut b);
        assert_eq!(a, b);
        let mut sorted = a.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..20).collect::<Vec<_>>());
        assert_ne!(a, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn fork_advances_parent_and_is_deterministic() {
        let mut p1 = Pcg32::new(1, 1);
        let mut p2 = Pcg32::new(1, 1);
        let mut f1 = p1.fork(10);
        let mut f2 = p2.fork(10);
        assert_eq!(f1.next_u64(), f2.next_u64());
        assert_eq!(p1, p2);
        assert_ne!(p1, Pcg32::new(1, 1));
    }
}
