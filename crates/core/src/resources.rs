//! Resource kinds and stockpiles. Integer only; arithmetic is checked or saturating.

use crate::hash::Fnv1a64;

/// A resource. Codes are stable (saves, hashes, locale key mapping `resource.<name>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum ResourceKind {
    /// Breathable oxygen.
    Oxygen = 0,
    /// Water.
    Water = 1,
    /// Food.
    Food = 2,
    /// Electrical energy.
    Energy = 3,
    /// Credits (Earth-side budget).
    Credits = 4,
    /// Regolith minerals and metals.
    Minerals = 5,
    /// Rocket propellant.
    Propellant = 6,
    /// Helium-3.
    Helium3 = 7,
    /// Cryogenic liquid hydrocarbons (methane/ethane, Phase 3 Titan).
    Hydrocarbons = 8,
    /// Astrobiological sample & telemetry data (Solar Odyssey).
    BioData = 9,
}

impl ResourceKind {
    /// Number of resource kinds.
    pub const COUNT: usize = 10;

    /// All kinds in code order.
    pub const ALL: [ResourceKind; Self::COUNT] = [
        ResourceKind::Oxygen,
        ResourceKind::Water,
        ResourceKind::Food,
        ResourceKind::Energy,
        ResourceKind::Credits,
        ResourceKind::Minerals,
        ResourceKind::Propellant,
        ResourceKind::Helium3,
        ResourceKind::Hydrocarbons,
        ResourceKind::BioData,
    ];

    /// Stable snake_case key; locale keys are `resource.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            ResourceKind::Oxygen => "oxygen",
            ResourceKind::Water => "water",
            ResourceKind::Food => "food",
            ResourceKind::Energy => "energy",
            ResourceKind::Credits => "credits",
            ResourceKind::Minerals => "minerals",
            ResourceKind::Propellant => "propellant",
            ResourceKind::Helium3 => "helium3",
            ResourceKind::Hydrocarbons => "hydrocarbons",
            ResourceKind::BioData => "bio_data",
        }
    }

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// An amount of every resource. Used for stockpiles, costs and incomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Stock([i64; ResourceKind::COUNT]);

impl Stock {
    /// Nothing of anything.
    pub const ZERO: Stock = Stock([0; ResourceKind::COUNT]);

    /// Returns a copy with `kind` set to `amount` (for building const tables).
    #[allow(clippy::indexing_slicing)] // the discriminant is always < COUNT
    pub const fn with(mut self, kind: ResourceKind, amount: i64) -> Stock {
        self.0[kind as usize] = amount;
        self
    }

    /// Amount of one resource.
    pub fn get(&self, kind: ResourceKind) -> i64 {
        self.0.get(kind as usize).copied().unwrap_or(0)
    }

    /// Whether every component is at least the matching component of `cost`.
    pub fn covers(&self, cost: &Stock) -> bool {
        self.0
            .iter()
            .zip(cost.0.iter())
            .all(|(have, need)| have >= need)
    }

    /// Component-wise subtraction; `None` on overflow.
    pub fn checked_sub(&self, other: &Stock) -> Option<Stock> {
        let mut out = [0i64; ResourceKind::COUNT];
        for (o, (a, b)) in out.iter_mut().zip(self.0.iter().zip(other.0.iter())) {
            *o = a.checked_sub(*b)?;
        }
        Some(Stock(out))
    }

    /// Component-wise addition clamped to `[i64::MIN, cap]`; never overflows.
    pub fn saturating_add_capped(&self, other: &Stock, cap: i64) -> Stock {
        let mut out = [0i64; ResourceKind::COUNT];
        for (o, (a, b)) in out.iter_mut().zip(self.0.iter().zip(other.0.iter())) {
            *o = a.saturating_add(*b).min(cap);
        }
        Stock(out)
    }

    /// Component-wise multiplication by a count; saturating.
    pub fn saturating_scale(&self, k: i64) -> Stock {
        let mut out = [0i64; ResourceKind::COUNT];
        for (o, a) in out.iter_mut().zip(self.0.iter()) {
            *o = a.saturating_mul(k);
        }
        Stock(out)
    }

    /// Component-wise halving (truncates toward zero), used for demolition refunds.
    pub fn half(&self) -> Stock {
        let mut out = self.0;
        for v in &mut out {
            *v /= 2;
        }
        Stock(out)
    }

    /// Component-wise multiplication by `permille / 1000`, truncating toward zero; saturating.
    pub fn scaled_permille(&self, permille: i64) -> Stock {
        let mut out = self.0;
        for v in &mut out {
            *v = crate::fixed::mul_div(*v, permille, 1000).unwrap_or(i64::MAX);
        }
        Stock(out)
    }

    /// Component-wise addition clamped to `[i64::MIN, i64::MAX]` (no cap).
    pub fn saturating_add(&self, other: &Stock) -> Stock {
        self.saturating_add_capped(other, i64::MAX)
    }

    /// Iterates `(kind, amount)` in code order.
    pub fn iter(&self) -> impl Iterator<Item = (ResourceKind, i64)> + '_ {
        ResourceKind::ALL
            .iter()
            .copied()
            .zip(self.0.iter().copied())
    }

    /// Mixes the stock into a state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        for v in &self.0 {
            h.write_i64(*v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_get_and_covers() {
        let s = Stock::ZERO
            .with(ResourceKind::Minerals, 50)
            .with(ResourceKind::Credits, 10);
        assert_eq!(s.get(ResourceKind::Minerals), 50);
        assert_eq!(s.get(ResourceKind::Oxygen), 0);
        let cost = Stock::ZERO.with(ResourceKind::Minerals, 40);
        assert!(s.covers(&cost));
        assert!(!cost.covers(&s));
    }

    #[test]
    fn sub_and_add_behave() {
        let a = Stock::ZERO.with(ResourceKind::Water, 5);
        let b = Stock::ZERO.with(ResourceKind::Water, 8);
        assert_eq!(
            a.checked_sub(&b).map(|s| s.get(ResourceKind::Water)),
            Some(-3)
        );
        let big = Stock::ZERO.with(ResourceKind::Water, i64::MIN);
        assert_eq!(b.checked_sub(&big), None);
        let sum = a.saturating_add_capped(&b, 10);
        assert_eq!(sum.get(ResourceKind::Water), 10);
        assert_eq!(a.saturating_scale(3).get(ResourceKind::Water), 15);
    }

    #[test]
    fn iter_follows_code_order() {
        let kinds: Vec<u8> = Stock::ZERO.iter().map(|(k, _)| k.code()).collect();
        assert_eq!(kinds, (0..ResourceKind::COUNT as u8).collect::<Vec<_>>());
    }
}
