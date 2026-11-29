//! Tunables for the lunar surface generator. Placeholder balance values: tune with the sim CLI.

/// Smallest supported map radius (in hexes from the pole). Crowded small maps (e.g. 8 players at
/// this radius) can fail with `NoValidStarts`; callers must handle that error.
pub const MIN_RADIUS: u32 = 10;
/// Largest supported map radius.
pub const MAX_RADIUS: u32 = 60;
/// Default map radius (1801 hexes).
pub const DEFAULT_RADIUS: u32 = 24;
/// Fewest players the generator accepts.
pub const MIN_PLAYERS: u8 = 1;
/// Most players the generator accepts.
pub const MAX_PLAYERS: u8 = 8;

/// PRNG stream selector reserved for map generation.
pub const STREAM_MAPGEN: u64 = 0x4144_3238;
/// Generation attempts (each with an independent sub-stream) before giving up.
pub const MAX_ATTEMPTS: u8 = 16;

/// One crater per this many hexes (at least [`MIN_CRATERS`]).
pub const CRATER_DENSITY_DIV: u32 = 90;
/// Lower bound on crater count.
pub const MIN_CRATERS: u32 = 4;
/// Smallest crater radius in hexes.
pub const CRATER_MIN_RADIUS: i32 = 2;
/// Largest crater radius for a map of the given radius.
pub const fn crater_max_radius(map_radius: u32) -> i32 {
    let r = (map_radius / 5) as i32;
    if r < 3 {
        3
    } else {
        r
    }
}
/// Crater depth range (metres).
pub const CRATER_DEPTH_MIN: i32 = 250;
/// Crater depth range (metres).
pub const CRATER_DEPTH_MAX: i32 = 650;
/// Rim height range (metres).
pub const CRATER_RIM_MIN: i32 = 80;
/// Rim height range (metres).
pub const CRATER_RIM_MAX: i32 = 260;

/// One highland massif per this many hexes.
pub const HIGHLAND_DENSITY_DIV: u32 = 150;
/// Highland massif radius range.
pub const HIGHLAND_MIN_RADIUS: i32 = 3;
/// Highland massif radius range.
pub const HIGHLAND_MAX_RADIUS: i32 = 7;
/// Highland massif height range (metres).
pub const HIGHLAND_HEIGHT_MIN: i32 = 400;
/// Highland massif height range (metres).
pub const HIGHLAND_HEIGHT_MAX: i32 = 1200;
/// Uniform per-hex elevation noise amplitude (metres).
pub const NOISE_AMPLITUDE: i32 = 35;

/// Elevation at which non-crater ground becomes highland.
pub const HIGHLAND_MIN_ELEV: i32 = 220;
/// Minimum elevation for a local maximum to count as a peak.
pub const PEAK_MIN_ELEV: i32 = 650;
/// Non-floor hexes at or above this elevation receive eternal light.
pub const LIGHT_MIN_ELEV: i32 = 520;
/// Guaranteed number of eternal-light hexes: base + per player.
pub const ETERNAL_LIGHT_BASE: usize = 2;
/// See [`ETERNAL_LIGHT_BASE`].
pub const ETERNAL_LIGHT_PER_PLAYER: usize = 2;

/// Chance (per-mille) that a permanently shadowed hex holds water ice.
pub const ICE_CHANCE_PM: u32 = 450;
/// Extra chance within a third of the radius from the pole.
pub const ICE_POLE_BONUS_PM: u32 = 250;
/// Water ice deposit size range.
pub const ICE_AMOUNT: (i32, i32) = (30, 90);
/// Helium-3 chance (per-mille) on plains and highlands.
pub const HE3_CHANCE_PM: u32 = 30;
/// Helium-3 deposit size range.
pub const HE3_AMOUNT: (i32, i32) = (10, 40);
/// Mineral chance (per-mille) on rough ground (highland, crater rim).
pub const MINERALS_ROUGH_PM: u32 = 80;
/// Mineral chance (per-mille) on plains.
pub const MINERALS_PLAIN_PM: u32 = 20;
/// Mineral deposit size range.
pub const MINERALS_AMOUNT: (i32, i32) = (20, 80);

/// Start sites sit on a ring at `radius * NUM / DEN` from the pole.
pub const START_RING_NUM: u32 = 2;
/// See [`START_RING_NUM`].
pub const START_RING_DEN: u32 = 3;
/// Minimum distance between start sites: `max(START_MIN_SEP_FLOOR, radius / START_MIN_SEP_DIV)`.
pub const START_MIN_SEP_DIV: u32 = 3;
/// See [`START_MIN_SEP_DIV`].
pub const START_MIN_SEP_FLOOR: u32 = 6;
/// A start site needs water ice within this many hexes...
pub const START_ICE_RADIUS: u32 = 3;
/// ...Helium-3 within this many...
pub const START_HE3_RADIUS: u32 = 6;
/// ...minerals within this many...
pub const START_MINERALS_RADIUS: u32 = 3;
/// ...and eternal light within this many.
pub const START_LIGHT_RADIUS: u32 = 8;
