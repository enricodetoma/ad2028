/**
 * Typed wrapper around the Rust core compiled to WebAssembly.
 *
 * The rest of the client only sees the types below; it never touches raw WASM memory or the
 * generated glue in `./wasm`. The core emits codes, never text: names come from the locale files.
 */
import init, { MapView, code_table } from './wasm/ad2028_wasm.js';

/** Terrain codes, mirroring `ad2028_core::Terrain::code`. */
export const Terrain = {
  Plain: 0,
  Highland: 1,
  CraterFloor: 2,
  CraterRim: 3,
  Peak: 4,
  HydrocarbonSea: 5,
  ChaosIce: 6,
  NitrogenGlacier: 7,
} as const;
export type Terrain = (typeof Terrain)[keyof typeof Terrain];

/** Light codes, mirroring `ad2028_core::Light::code`. */
export const Light = {
  Variable: 0,
  EternalLight: 1,
  PermanentShadow: 2,
  DenseHaze: 3,
  DimSolar: 4,
  JovianDim: 5,
  DeepFreeze: 6,
} as const;
export type Light = (typeof Light)[keyof typeof Light];

/** Deposit codes, mirroring `ad2028_core::DepositKind::code`. */
export const DepositKind = {
  WaterIce: 0,
  Helium3: 1,
  Minerals: 2,
  Geothermal: 3,
  HydrocarbonLake: 4,
  TholinDunes: 5,
  CryoVent: 6,
  BrineFacula: 7,
  OrganicClay: 8,
  LineaeCrack: 9,
  PlumeVent: 10,
  NitrogenIce: 11,
  DeepTholin: 12,
  CryoCaldera: 13,
} as const;
export type DepositKind = (typeof DepositKind)[keyof typeof DepositKind];

export interface Tile {
  q: number;
  r: number;
  /** False for hexes a player has never seen (fog of war); always true in the map preview. */
  known: boolean;
  terrain: Terrain;
  light: Light;
  /** Metres relative to the mean plain. */
  elevation: number;
  deposit: { kind: DepositKind; amount: number } | null;
}

export interface StartSite {
  /** Player id (0-based, as in the core). */
  player: number;
  q: number;
  r: number;
}

export interface MapData {
  radius: number;
  /** Row-major, same order as the core. */
  tiles: readonly Tile[];
  starts: readonly StartSite[];
  /** 16 hex digits, see `LunarMap::state_hash`. */
  hash: string;
}

/** Locale key suffixes of the core's map generation failures (`error.<code>`). */
export type MapGenErrorCode =
  'map_gen.invalid_radius' | 'map_gen.invalid_player_count' | 'map_gen.no_valid_starts';

const MAP_GEN_ERROR_CODES: readonly string[] = [
  'map_gen.invalid_radius',
  'map_gen.invalid_player_count',
  'map_gen.no_valid_starts',
];

export class MapGenError extends Error {
  readonly code: MapGenErrorCode;

  constructor(code: MapGenErrorCode) {
    super(code);
    this.name = 'MapGenError';
    this.code = code;
  }
}

/** Error codes the core can return for a bad map request. */
export function isMapGenErrorCode(value: unknown): value is MapGenErrorCode {
  return typeof value === 'string' && MAP_GEN_ERROR_CODES.includes(value);
}

/** Smallest and largest supported radius and player counts (`data/mapgen.rs`). */
export const LIMITS = { minRadius: 10, maxRadius: 60, minPlayers: 1, maxPlayers: 8 } as const;

let ready: Promise<void> | undefined;

/**
 * Loads and initialises the WASM module once. Pass `module` (bytes) in tests, where `fetch` of a
 * `file:` URL is not available; in the browser the generated glue fetches the `.wasm` itself.
 */
export function loadCore(module?: BufferSource): Promise<void> {
  ready ??= init(module === undefined ? undefined : { module_or_path: module }).then(() => {
    assertCodeTable();
  });
  return ready;
}

/** The TypeScript enums above must match the core's stable codes; fail loudly if they drift. */
function assertCodeTable(): void {
  const table = Array.from(code_table());
  const sections = [Object.values(Terrain), Object.values(Light), Object.values(DepositKind)];
  const expected = [...sections.map((codes) => codes.length), ...sections.flat()];
  if (table.join(',') !== expected.join(',')) {
    throw new Error(`core/client code table mismatch: ${table.join(',')} vs ${expected.join(',')}`);
  }
}

/** Generates a lunar map. Call `loadCore()` first. Throws `MapGenError` with a stable code. */
export function generateMap(seed: bigint, radius: number, players: number): MapData {
  let view: MapView;
  try {
    view = MapView.generate(seed, radius, players);
  } catch (e) {
    if (isMapGenErrorCode(e)) throw new MapGenError(e);
    throw e;
  }
  try {
    const coords = view.coords();
    const bytes = view.tile_bytes();
    const elevations = view.elevations();
    const n = view.len();
    const tiles: Tile[] = [];
    for (let i = 0; i < n; i++) {
      const depositCode = bytes[4 * i + 2] ?? 0;
      tiles.push({
        q: coords[2 * i] ?? 0,
        r: coords[2 * i + 1] ?? 0,
        known: true,
        terrain: (bytes[4 * i] ?? 0) as Terrain,
        light: (bytes[4 * i + 1] ?? 0) as Light,
        elevation: elevations[i] ?? 0,
        deposit:
          depositCode === 0
            ? null
            : { kind: (depositCode - 1) as DepositKind, amount: bytes[4 * i + 3] ?? 0 },
      });
    }
    const flat = view.starts();
    const starts: StartSite[] = [];
    for (let i = 0; i + 2 < flat.length; i += 3) {
      starts.push({ player: flat[i] ?? 0, q: flat[i + 1] ?? 0, r: flat[i + 2] ?? 0 });
    }
    return { radius: view.radius(), tiles, starts, hash: view.state_hash() };
  } finally {
    view.free();
  }
}

/** Row-major index of `(q, r)` in `MapData.tiles`, or -1 off the map. Mirrors `LunarMap::index_of`. */
export function indexOf(radius: number, q: number, r: number): number {
  if (r < -radius || r > radius) return -1;
  const qmin = Math.max(-radius, -radius - r);
  const qmax = Math.min(radius, radius - r);
  if (q < qmin || q > qmax) return -1;
  let start = 0;
  for (let row = -radius; row < r; row++) start += 2 * radius + 1 - Math.abs(row);
  return start + (q - qmin);
}
