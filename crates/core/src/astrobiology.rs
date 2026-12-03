//! Astrobiology search pillars and the interstellar technologies they unlock.
//!
//! Each pillar yields inconclusive evidence regarding extraterrestrial life while unlocking
//! concrete engineering breakthroughs needed to travel beyond the Solar System.

use crate::hash::Fnv1a64;

/// A Solar System astrobiology investigation pillar. Codes are stable (`astrobiology.pillar.<key>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum AstrobiologyPillar {
    /// Ceres brine & organic-clay prebiotic assay.
    Ceres = 0,
    /// Europa sub-ice ocean & plume chirality assay.
    Europa = 1,
    /// Enceladus hydrothermal plume mass spectrometry.
    Enceladus = 2,
    /// Titan cryogenic lake & water-ammonia ocean chemistry.
    Titan = 3,
    /// Pluto cryovolcanic caldera & tholin synthesis.
    Pluto = 4,
}

impl AstrobiologyPillar {
    /// Total number of astrobiology pillars.
    pub const COUNT: usize = 5;

    /// All pillars in code order.
    pub const ALL: [AstrobiologyPillar; Self::COUNT] = [
        AstrobiologyPillar::Ceres,
        AstrobiologyPillar::Europa,
        AstrobiologyPillar::Enceladus,
        AstrobiologyPillar::Titan,
        AstrobiologyPillar::Pluto,
    ];

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Pillar from its stable numeric code.
    pub const fn from_code(c: u8) -> Option<AstrobiologyPillar> {
        match c {
            0 => Some(AstrobiologyPillar::Ceres),
            1 => Some(AstrobiologyPillar::Europa),
            2 => Some(AstrobiologyPillar::Enceladus),
            3 => Some(AstrobiologyPillar::Titan),
            4 => Some(AstrobiologyPillar::Pluto),
            _ => None,
        }
    }

    /// Stable snake_case key; locale keys are `astrobiology.pillar.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            AstrobiologyPillar::Ceres => "ceres",
            AstrobiologyPillar::Europa => "europa",
            AstrobiologyPillar::Enceladus => "enceladus",
            AstrobiologyPillar::Titan => "titan",
            AstrobiologyPillar::Pluto => "pluto",
        }
    }

    /// The interstellar engineering breakthrough unlocked by completing this pillar.
    pub const fn tech(self) -> InterstellarTech {
        match self {
            AstrobiologyPillar::Ceres => InterstellarTech::BioRegenEcology,
            AstrobiologyPillar::Europa => InterstellarTech::RadiotrophicShielding,
            AstrobiologyPillar::Enceladus => InterstellarTech::CryoCatalyticPropulsion,
            AstrobiologyPillar::Titan => InterstellarTech::CryoMetabolicStasis,
            AstrobiologyPillar::Pluto => InterstellarTech::SglExoplanetLock,
        }
    }
}

/// An enabling technology for interstellar travel derived from astrobiology research.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum InterstellarTech {
    /// Bioregenerative mineral-microbial life support (unlocked by Ceres).
    BioRegenEcology = 0,
    /// Bio-inspired cosmic-ray & radiation shielding (unlocked by Europa).
    RadiotrophicShielding = 1,
    /// Chemosynthetic cryo-catalytic propellant reprocessing (unlocked by Enceladus).
    CryoCatalyticPropulsion = 2,
    /// Azotosome-inspired cryogenic dormancy & tholin hull composites (unlocked by Titan).
    CryoMetabolicStasis = 3,
    /// Solar Gravitational Lens exoplanet lock & interstellar drydock clearance (unlocked by Pluto).
    SglExoplanetLock = 4,
}

impl InterstellarTech {
    /// Total number of interstellar breakthroughs.
    pub const COUNT: usize = 5;

    /// All breakthroughs in code order.
    pub const ALL: [InterstellarTech; Self::COUNT] = [
        InterstellarTech::BioRegenEcology,
        InterstellarTech::RadiotrophicShielding,
        InterstellarTech::CryoCatalyticPropulsion,
        InterstellarTech::CryoMetabolicStasis,
        InterstellarTech::SglExoplanetLock,
    ];

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Tech from its stable numeric code.
    pub const fn from_code(c: u8) -> Option<InterstellarTech> {
        match c {
            0 => Some(InterstellarTech::BioRegenEcology),
            1 => Some(InterstellarTech::RadiotrophicShielding),
            2 => Some(InterstellarTech::CryoCatalyticPropulsion),
            3 => Some(InterstellarTech::CryoMetabolicStasis),
            4 => Some(InterstellarTech::SglExoplanetLock),
            _ => None,
        }
    }

    /// Stable snake_case key; locale keys are `astrobiology.tech.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            InterstellarTech::BioRegenEcology => "bio_regen_ecology",
            InterstellarTech::RadiotrophicShielding => "radiotrophic_shielding",
            InterstellarTech::CryoCatalyticPropulsion => "cryo_catalytic_propulsion",
            InterstellarTech::CryoMetabolicStasis => "cryo_metabolic_stasis",
            InterstellarTech::SglExoplanetLock => "sgl_exoplanet_lock",
        }
    }

    /// Bitmask bit for `AstrobiologyProgress::unlocked_techs`.
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
}

/// Per-player astrobiology research state across all five pillars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct AstrobiologyProgress {
    /// Accumulated integer assay progress per pillar.
    pub pillar_progress: [i64; AstrobiologyPillar::COUNT],
    /// Turn on which each pillar reached its inconclusive finding and unlocked its tech.
    pub completed: [Option<u32>; AstrobiologyPillar::COUNT],
    /// Bitmask of unlocked [`InterstellarTech`] values (`1 << tech.code()`).
    pub unlocked_techs: u8,
}

impl AstrobiologyProgress {
    /// Whether `tech` has been unlocked.
    pub const fn has_tech(&self, tech: InterstellarTech) -> bool {
        (self.unlocked_techs & tech.bit()) != 0
    }

    /// Whether `pillar` has completed its astrobiological investigation.
    pub fn is_pillar_done(&self, pillar: AstrobiologyPillar) -> bool {
        self.completed
            .get(usize::from(pillar.code()))
            .is_some_and(Option::is_some)
    }

    /// Marks `pillar` completed on `turn` and unlocks its associated tech.
    /// Returns `true` only on the initial transition from incomplete to complete.
    pub fn unlock_pillar(&mut self, pillar: AstrobiologyPillar, turn: u32) -> bool {
        let idx = usize::from(pillar.code());
        let Some(slot) = self.completed.get_mut(idx) else {
            return false;
        };
        if slot.is_some() {
            return false;
        }
        *slot = Some(turn);
        self.unlocked_techs |= pillar.tech().bit();
        true
    }

    /// Number of completed pillars (`0..=5`).
    pub fn pillars_done_count(&self) -> u8 {
        let mut n = 0u8;
        for c in &self.completed {
            if c.is_some() {
                n = n.saturating_add(1);
            }
        }
        n
    }

    /// Whether all five pillars (and all five interstellar breakthroughs) are unlocked.
    pub fn all_unlocked(&self) -> bool {
        let full_mask = (1u8 << InterstellarTech::COUNT) - 1;
        (self.unlocked_techs & full_mask) == full_mask
    }

    /// Mixes astrobiology state into a deterministic state hash.
    pub fn hash_into(&self, h: &mut Fnv1a64) {
        for v in &self.pillar_progress {
            h.write_i64(*v);
        }
        for c in &self.completed {
            h.write_u32(c.unwrap_or(0));
        }
        h.write_u8(self.unlocked_techs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pillar_codes_and_unlocks_are_consistent() {
        let mut p = AstrobiologyProgress::default();
        assert_eq!(p.pillars_done_count(), 0);
        assert!(!p.all_unlocked());
        for (i, pillar) in AstrobiologyPillar::ALL.iter().copied().enumerate() {
            assert_eq!(usize::from(pillar.code()), i);
            assert_eq!(AstrobiologyPillar::from_code(pillar.code()), Some(pillar));
            assert!(p.unlock_pillar(pillar, (i as u32) + 10));
            assert!(!p.unlock_pillar(pillar, 99));
            assert!(p.is_pillar_done(pillar));
            assert!(p.has_tech(pillar.tech()));
        }
        assert_eq!(p.pillars_done_count(), 5);
        assert!(p.all_unlocked());
    }
}
