//! The lunar surface: a hexagonal disc of tiles centred on the South Pole.
//!
//! Tiles are stored row-major (by `r`, then `q`), which is exactly [`HexCoord`]'s `Ord`.

use crate::hash::Fnv1a64;
use crate::hex::HexCoord;
use crate::ids::PlayerId;

/// Ground type. Codes are stable and used by saves, hashes and (later) locale keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Terrain {
    /// Flat regolith plain.
    Plain = 0,
    /// Rough elevated ground.
    Highland = 1,
    /// Interior of a crater (permanently shadowed).
    CraterFloor = 2,
    /// Crater rim.
    CraterRim = 3,
    /// Local summit; always in eternal light.
    Peak = 4,
    /// Liquid hydrocarbon sea or lake basin on Titan (non-buildable except harvesters).
    HydrocarbonSea = 5,
    /// Disrupted icy chaos terrain on Europa (non-buildable except subsurface plume docks).
    ChaosIce = 6,
    /// Nitrogen ice sheets on Pluto.
    NitrogenGlacier = 7,
}

impl Terrain {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Whether a base can be founded here.
    pub const fn is_buildable(self) -> bool {
        matches!(self, Terrain::Plain | Terrain::Highland)
    }
}

/// Illumination class of a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Light {
    /// Normal day/night cycle.
    Variable = 0,
    /// Sunlit (almost) permanently: ideal for solar power.
    EternalLight = 1,
    /// Never sunlit: cold traps that hold water ice.
    PermanentShadow = 2,
    /// Thick cryogenic photochemical haze (zero effective solar power on Titan).
    DenseHaze = 3,
    /// Weak inner Main Belt sunlight (~13% of Earth flux on Ceres).
    DimSolar = 4,
    /// Faint Jovian sunlight (~3.7% of Earth flux on Europa; zero solar array yield).
    JovianDim = 5,
    /// Negligible sunlight at Pluto.
    DeepFreeze = 6,
}

impl Light {
    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Kind of resource deposit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DepositKind {
    /// Water ice (oxygen, water, propellant).
    WaterIce = 0,
    /// Helium-3 (fusion fuel, trade).
    Helium3 = 1,
    /// Metals and construction minerals.
    Minerals = 2,
    /// Martian geothermal vent (storm-proof energy).
    Geothermal = 3,
    /// Liquid methane/ethane shoreline or basin on Titan.
    HydrocarbonLake = 4,
    /// Equatorial macromolecular tholin dunes on Titan.
    TholinDunes = 5,
    /// Cryovolcanic fracture vent into Titan's subsurface water–ammonia ocean.
    CryoVent = 6,
    /// Bright sodium-carbonate brine evaporite dome on Ceres (Occator / Cerealia Facula).
    BrineFacula = 7,
    /// Indigenous aliphatic organic-bearing ammoniated clay on Ceres (Ernutet Crater).
    OrganicClay = 8,
    /// Tidally flexed double-ridge tectonic crack on Europa (`TidalHarness` site).
    LineaeCrack = 9,
    /// Cryovolcanic brine plume vent through Europa's ice shell (`CryobotDock` site).
    PlumeVent = 10,
    /// Nitrogen, methane and carbon monoxide ices.
    NitrogenIce = 11,
    /// Pluto's dark organic-rich deposits.
    DeepTholin = 12,
    /// A cryovolcanic caldera.
    CryoCaldera = 13,
}

impl DepositKind {
    /// All deposit kinds in code order.
    pub const ALL: [DepositKind; 14] = [
        DepositKind::WaterIce,
        DepositKind::Helium3,
        DepositKind::Minerals,
        DepositKind::Geothermal,
        DepositKind::HydrocarbonLake,
        DepositKind::TholinDunes,
        DepositKind::CryoVent,
        DepositKind::BrineFacula,
        DepositKind::OrganicClay,
        DepositKind::LineaeCrack,
        DepositKind::PlumeVent,
        DepositKind::NitrogenIce,
        DepositKind::DeepTholin,
        DepositKind::CryoCaldera,
    ];

    /// Stable numeric code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Stable snake_case key.
    pub const fn key(self) -> &'static str {
        match self {
            DepositKind::WaterIce => "water_ice",
            DepositKind::Helium3 => "helium3",
            DepositKind::Minerals => "minerals",
            DepositKind::Geothermal => "geothermal",
            DepositKind::HydrocarbonLake => "hydrocarbon_lake",
            DepositKind::TholinDunes => "tholin_dunes",
            DepositKind::CryoVent => "cryo_vent",
            DepositKind::BrineFacula => "brine_facula",
            DepositKind::OrganicClay => "organic_clay",
            DepositKind::LineaeCrack => "lineae_crack",
            DepositKind::PlumeVent => "plume_vent",
            DepositKind::NitrogenIce => "nitrogen_ice",
            DepositKind::DeepTholin => "deep_tholin",
            DepositKind::CryoCaldera => "cryo_caldera",
        }
    }
}

/// A resource deposit on a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Deposit {
    /// What it contains.
    pub kind: DepositKind,
    /// Remaining amount (always > 0 when generated).
    pub amount: u16,
}

/// One hex of the lunar surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile {
    /// Ground type.
    pub terrain: Terrain,
    /// Illumination class.
    pub light: Light,
    /// Elevation in metres relative to the mean plain.
    pub elevation: i16,
    /// Resource deposit, if any.
    pub deposit: Option<Deposit>,
}

impl Tile {
    const FLAT: Tile = Tile {
        terrain: Terrain::Plain,
        light: Light::Variable,
        elevation: 0,
        deposit: None,
    };
}

/// A generated crater (kept for later systems such as scenarios and UI hints).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crater {
    /// Centre hex.
    pub center: HexCoord,
    /// Radius in hexes; hexes strictly inside are the floor.
    pub radius: u8,
    /// Depth in metres.
    pub depth: u16,
}

/// A starting location assigned to a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartSite {
    /// Owner of the site.
    pub player: PlayerId,
    /// Where the base is founded.
    pub coord: HexCoord,
}

/// The generated lunar surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LunarMap {
    radius: u32,
    row_starts: Vec<u32>,
    tiles: Vec<Tile>,
    craters: Vec<Crater>,
    starts: Vec<StartSite>,
    attempt: u8,
}

impl LunarMap {
    /// A flat disc of the given radius (all plain), ready to be filled by the generator.
    pub(crate) fn flat(radius: u32) -> LunarMap {
        let rr = radius as i32;
        let mut row_starts = Vec::with_capacity(2 * radius as usize + 1);
        let mut total: u32 = 0;
        for r in -rr..=rr {
            row_starts.push(total);
            total += row_len(radius, r);
        }
        LunarMap {
            radius,
            row_starts,
            tiles: vec![Tile::FLAT; total as usize],
            craters: Vec::new(),
            starts: Vec::new(),
            attempt: 0,
        }
    }

    /// Radius in hexes from the pole.
    pub fn radius(&self) -> u32 {
        self.radius
    }

    /// All tiles in row-major order (same order as [`LunarMap::coords`]).
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    /// Generated craters.
    pub fn craters(&self) -> &[Crater] {
        &self.craters
    }

    /// Start sites, one per player in player-id order.
    pub fn starts(&self) -> &[StartSite] {
        &self.starts
    }

    /// Which generation attempt succeeded (0 = first).
    pub fn attempt(&self) -> u8 {
        self.attempt
    }

    /// Number of tiles.
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    /// Whether the map has no tiles (never true for a generated map).
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Whether the coordinate lies on the map.
    pub fn contains(&self, c: HexCoord) -> bool {
        self.index_of(c).is_some()
    }

    /// Row-major index of a coordinate, or `None` if off the map.
    pub fn index_of(&self, c: HexCoord) -> Option<usize> {
        let rr = self.radius as i32;
        if c.r < -rr || c.r > rr {
            return None;
        }
        let qmin = (-rr).max(-rr - c.r);
        let qmax = rr.min(rr - c.r);
        if c.q < qmin || c.q > qmax {
            return None;
        }
        let start = *self.row_starts.get((c.r + rr) as usize)?;
        Some(start as usize + (c.q - qmin) as usize)
    }

    /// Tile at a coordinate.
    pub fn get(&self, c: HexCoord) -> Option<&Tile> {
        self.tiles.get(self.index_of(c)?)
    }

    pub(crate) fn tiles_mut(&mut self) -> &mut [Tile] {
        &mut self.tiles
    }

    pub(crate) fn set_craters(&mut self, craters: Vec<Crater>) {
        self.craters = craters;
    }

    pub(crate) fn set_starts(&mut self, starts: Vec<StartSite>) {
        self.starts = starts;
    }

    pub(crate) fn set_attempt(&mut self, attempt: u8) {
        self.attempt = attempt;
    }

    /// Row-major start index of each row.
    pub fn row_starts(&self) -> &[u32] {
        &self.row_starts
    }

    /// Every coordinate of the disc in row-major order.
    pub fn coords(&self) -> Vec<HexCoord> {
        let rr = self.radius as i32;
        let mut out = Vec::with_capacity(self.tiles.len());
        for r in -rr..=rr {
            for q in (-rr).max(-rr - r)..=rr.min(rr - r) {
                out.push(HexCoord::new(q, r));
            }
        }
        out
    }

    /// Hash of the complete map state, for golden tests and save integrity checks.
    pub fn state_hash(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_u32(self.radius);
        h.write_u8(self.attempt);
        for t in &self.tiles {
            h.write_u8(t.terrain.code());
            h.write_u8(t.light.code());
            h.write_i32(i32::from(t.elevation));
            match t.deposit {
                Some(d) => {
                    h.write_u8(d.kind.code());
                    h.write_u32(u32::from(d.amount));
                }
                None => h.write_u8(0xff),
            }
        }
        for c in &self.craters {
            c.center.hash_into(&mut h);
            h.write_u8(c.radius);
            h.write_u32(u32::from(c.depth));
        }
        for s in &self.starts {
            h.write_u8(s.player.0);
            s.coord.hash_into(&mut h);
        }
        h.finish()
    }
}

/// Number of hexes in row `r` of a disc of the given radius.
fn row_len(radius: u32, r: i32) -> u32 {
    2 * radius + 1 - r.unsigned_abs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::hex_count;

    #[test]
    fn index_matches_coord_order_and_size() {
        for radius in [1u32, 2, 5, 10] {
            let map = LunarMap::flat(radius);
            assert_eq!(map.len() as u32, hex_count(radius));
            let coords = map.coords();
            assert_eq!(coords.len(), map.len());
            for (i, c) in coords.iter().enumerate() {
                assert_eq!(map.index_of(*c), Some(i));
            }
            let mut sorted = coords.clone();
            sorted.sort();
            assert_eq!(
                sorted, coords,
                "row-major order must equal HexCoord ordering"
            );
        }
    }

    #[test]
    fn off_map_coordinates_are_rejected() {
        let map = LunarMap::flat(3);
        assert!(map.contains(HexCoord::ORIGIN));
        assert!(map.contains(HexCoord::new(3, 0)));
        assert!(!map.contains(HexCoord::new(4, 0)));
        assert!(!map.contains(HexCoord::new(3, 1)));
        assert!(!map.contains(HexCoord::new(0, -4)));
    }
}
