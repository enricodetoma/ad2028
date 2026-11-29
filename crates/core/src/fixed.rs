//! Fixed-point ratios. Floating point is forbidden in this crate.

/// A ratio expressed in thousandths (per-mille): `1000` means 1.0, `250` means 0.25.
///
/// Rounding rule used everywhere: integer division truncates **toward zero**.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Permille(pub i32);

impl Permille {
    /// Number of units that make up 1.0.
    pub const SCALE: i32 = 1000;
    /// 0.0
    pub const ZERO: Permille = Permille(0);
    /// 1.0
    pub const ONE: Permille = Permille(Self::SCALE);

    /// Builds the ratio `num / den`, or `None` if `den` is zero or the result overflows.
    pub fn from_ratio(num: i64, den: i64) -> Option<Permille> {
        let v = mul_div(num, i64::from(Self::SCALE), den)?;
        i32::try_from(v).ok().map(Permille)
    }

    /// Multiplies two ratios, truncating toward zero. `None` on overflow.
    pub fn checked_mul(self, other: Permille) -> Option<Permille> {
        let v = mul_div(
            i64::from(self.0),
            i64::from(other.0),
            i64::from(Self::SCALE),
        )?;
        i32::try_from(v).ok().map(Permille)
    }

    /// Applies the ratio to an integer quantity, truncating toward zero. `None` on overflow.
    pub fn apply(self, value: i64) -> Option<i64> {
        mul_div(value, i64::from(self.0), i64::from(Self::SCALE))
    }

    /// Clamps the ratio to `[min, max]`.
    pub fn clamp(self, min: Permille, max: Permille) -> Permille {
        Permille(self.0.clamp(min.0, max.0))
    }

    /// Saturating addition.
    pub fn saturating_add(self, other: Permille) -> Permille {
        Permille(self.0.saturating_add(other.0))
    }
}

/// Computes `a * b / c` with a 128-bit intermediate, truncating toward zero.
/// Returns `None` if `c == 0` or the result does not fit in `i64`.
pub fn mul_div(a: i64, b: i64, c: i64) -> Option<i64> {
    if c == 0 {
        return None;
    }
    let wide = i128::from(a).checked_mul(i128::from(b))? / i128::from(c);
    i64::try_from(wide).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_ratio_basic() {
        assert_eq!(Permille::from_ratio(1, 4), Some(Permille(250)));
        assert_eq!(Permille::from_ratio(1, 3), Some(Permille(333)));
        assert_eq!(Permille::from_ratio(1, 0), None);
    }

    #[test]
    fn mul_truncates_toward_zero() {
        assert_eq!(
            Permille(500).checked_mul(Permille(500)),
            Some(Permille(250))
        );
        assert_eq!(
            Permille(-333).checked_mul(Permille(500)),
            Some(Permille(-166))
        );
    }

    #[test]
    fn apply_scales_quantities() {
        assert_eq!(Permille(250).apply(1000), Some(250));
        assert_eq!(Permille(1500).apply(7), Some(10));
        assert_eq!(Permille::ONE.apply(i64::MAX), Some(i64::MAX));
    }

    #[test]
    fn mul_div_overflow_is_none() {
        assert_eq!(mul_div(i64::MAX, i64::MAX, 1), None);
        assert_eq!(mul_div(1, 1, 0), None);
    }
}
