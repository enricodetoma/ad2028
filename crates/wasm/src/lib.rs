//! Thin WebAssembly API of the A.D. 2028 core for the TypeScript client.
//!
//! Rules (see `AGENTS.md` §2 and §4.2):
//! * no game logic lives here, only conversion between core types and flat typed arrays;
//! * no human-readable text crosses the boundary: errors are stable codes (`map_gen.*`);
//! * the client never reaches into raw WASM memory, it uses the typed wrapper in `web/src/core.ts`.

#![recursion_limit = "512"]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod game;

use ad2028_core::{generate, DepositKind, Light, LunarMap, MapGenError, MapParams, Terrain};
use wasm_bindgen::prelude::*;

/// Stable error code for a failed map generation (maps 1:1 to `MapGenError`).
const fn error_code(e: MapGenError) -> &'static str {
    match e {
        MapGenError::InvalidRadius => "map_gen.invalid_radius",
        MapGenError::InvalidPlayerCount => "map_gen.invalid_player_count",
        MapGenError::NoValidStarts => "map_gen.no_valid_starts",
    }
}

/// A generated lunar map, exposed to JavaScript as flat arrays.
#[wasm_bindgen]
pub struct MapView {
    map: LunarMap,
}

#[wasm_bindgen]
impl MapView {
    /// Generates a map. Rejects with a `map_gen.*` code string on failure.
    ///
    /// The seed is a `BigInt` on the JavaScript side.
    pub fn generate(seed: u64, radius: u32, players: u8) -> Result<MapView, JsValue> {
        let params = MapParams {
            seed,
            radius,
            players,
        };
        generate(&params)
            .map(|map| MapView { map })
            .map_err(|e| JsValue::from_str(error_code(e)))
    }

    /// Radius of the map in hexes.
    pub fn radius(&self) -> u32 {
        self.map.radius()
    }

    /// Number of tiles.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether the map has no tiles (never true for a generated map).
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Axial coordinates of every tile in row-major order, flattened as `[q0, r0, q1, r1, ...]`.
    pub fn coords(&self) -> Vec<i32> {
        self.map.coords().iter().flat_map(|c| [c.q, c.r]).collect()
    }

    /// Four bytes per tile, same order as `coords`: terrain code, light code,
    /// deposit kind code plus one (0 = no deposit), deposit amount (saturated to 255).
    pub fn tile_bytes(&self) -> Vec<u8> {
        self.map
            .tiles()
            .iter()
            .flat_map(|t| {
                let (kind, amount) = match t.deposit {
                    Some(d) => (
                        d.kind.code().saturating_add(1),
                        u8::try_from(d.amount).unwrap_or(u8::MAX),
                    ),
                    None => (0, 0),
                };
                [t.terrain.code(), t.light.code(), kind, amount]
            })
            .collect()
    }

    /// Elevation in metres of every tile, same order as `coords`.
    pub fn elevations(&self) -> Vec<i16> {
        self.map.tiles().iter().map(|t| t.elevation).collect()
    }

    /// Start sites flattened as `[player, q, r, ...]`, in player-id order.
    pub fn starts(&self) -> Vec<i32> {
        self.map
            .starts()
            .iter()
            .flat_map(|s| [i32::from(s.player.0), s.coord.q, s.coord.r])
            .collect()
    }

    /// Hash of the whole map (see `LunarMap::state_hash`) as 16 lowercase hex digits.
    pub fn state_hash(&self) -> String {
        format!("{:016x}", self.map.state_hash())
    }
}

/// Stable numeric codes shared with the client, in one place so the TypeScript side can assert them.
///
/// Returned as `[terrain codes..., light codes..., deposit codes...]` separated by the counts
/// `[n_terrain, n_light, n_deposit]` at the front.
#[wasm_bindgen]
pub fn code_table() -> Vec<u8> {
    let terrain = [
        Terrain::Plain,
        Terrain::Highland,
        Terrain::CraterFloor,
        Terrain::CraterRim,
        Terrain::Peak,
        Terrain::HydrocarbonSea,
        Terrain::ChaosIce,
        Terrain::NitrogenGlacier,
    ]
    .map(Terrain::code);
    let light = [
        Light::Variable,
        Light::EternalLight,
        Light::PermanentShadow,
        Light::DenseHaze,
        Light::DimSolar,
        Light::JovianDim,
        Light::DeepFreeze,
    ]
    .map(Light::code);
    let deposit = [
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
    ]
    .map(DepositKind::code);
    let mut out = vec![terrain.len() as u8, light.len() as u8, deposit.len() as u8];
    out.extend(terrain);
    out.extend(light);
    out.extend(deposit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrays_have_consistent_lengths() {
        let view = MapView::generate(2028, 12, 2).expect("generation failed");
        let n = view.len();
        assert_eq!(view.coords().len(), 2 * n);
        assert_eq!(view.tile_bytes().len(), 4 * n);
        assert_eq!(view.elevations().len(), n);
        assert_eq!(view.starts().len(), 3 * 2);
        assert_eq!(view.state_hash().len(), 16);
    }

    #[test]
    fn error_codes_are_stable() {
        assert_eq!(
            error_code(MapGenError::NoValidStarts),
            "map_gen.no_valid_starts"
        );
        assert_eq!(
            error_code(MapGenError::InvalidRadius),
            "map_gen.invalid_radius"
        );
        assert_eq!(
            error_code(MapGenError::InvalidPlayerCount),
            "map_gen.invalid_player_count"
        );
    }

    #[test]
    fn code_table_is_self_describing() {
        let t = code_table();
        assert_eq!(&t[..3], &[8, 7, 14]);
        assert_eq!(t.len(), 3 + 8 + 7 + 14);
    }
}
