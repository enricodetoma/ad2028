//! Tunables for the Pluto and Charon chapter's surface generator.

/// Independent map seed salt.
pub const PLUTO_SEED_SALT: u64 = 0x504C_5554_4F32_3032;
/// Compact multiplayer maps with larger fallback radii for crowded games.
pub const PLUTO_RADII: [u32; 5] = [6, 8, 10, 14, 18];
/// Minimum distance between a glacier basin and a landing site.
pub const GLACIER_START_BUFFER: u32 = 2;
/// Deposit abundance for the early colony.
pub const DEPOSIT_AMOUNT: (i32, i32) = (100, 180);
