/** User settings (audio, interface scale), persisted in `localStorage` and never part of game state. */

export interface Settings {
  /** Sound effects on or off. Off by default until the player turns them on. */
  sound: boolean;
  /** Ambient music on or off. Off by default. */
  music: boolean;
  /** 0..100 (shared by sound effects and music). */
  volume: number;
  /** Interface text scale in percent (80..140). */
  scale: number;
  /** Oblique map view with raised terrain (default) or the flat top-down board. */
  perspective: boolean;
  /** Draw the hex grid on the map. */
  grid: boolean;
  /** Draw the prototype terrain textures on the lunar map. */
  terrainTextures: boolean;
}

export const DEFAULT_SETTINGS: Settings = {
  sound: false,
  music: false,
  volume: 50,
  scale: 100,
  perspective: true,
  grid: true,
  terrainTextures: true,
};
const KEY = 'ad2028.settings';

export function clampSettings(s: Partial<Settings>): Settings {
  const num = (v: unknown, lo: number, hi: number, d: number): number =>
    typeof v === 'number' && Number.isFinite(v) ? Math.max(lo, Math.min(hi, Math.round(v))) : d;
  return {
    sound: typeof s.sound === 'boolean' ? s.sound : DEFAULT_SETTINGS.sound,
    music: typeof s.music === 'boolean' ? s.music : DEFAULT_SETTINGS.music,
    volume: num(s.volume, 0, 100, DEFAULT_SETTINGS.volume),
    scale: num(s.scale, 80, 140, DEFAULT_SETTINGS.scale),
    perspective: typeof s.perspective === 'boolean' ? s.perspective : DEFAULT_SETTINGS.perspective,
    grid: typeof s.grid === 'boolean' ? s.grid : DEFAULT_SETTINGS.grid,
    terrainTextures:
      typeof s.terrainTextures === 'boolean' ? s.terrainTextures : DEFAULT_SETTINGS.terrainTextures,
  };
}

export function loadSettings(
  storage: Pick<Storage, 'getItem'> | undefined = safeStorage(),
): Settings {
  try {
    const raw = storage?.getItem(KEY);
    return clampSettings(raw ? (JSON.parse(raw) as Partial<Settings>) : {});
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

export function saveSettings(
  s: Settings,
  storage: Pick<Storage, 'setItem'> | undefined = safeStorage(),
): void {
  try {
    storage?.setItem(KEY, JSON.stringify(s));
  } catch {
    // Blocked storage: the settings simply are not remembered.
  }
}

function safeStorage(): Storage | undefined {
  try {
    return typeof localStorage === 'undefined' ? undefined : localStorage;
  } catch {
    return undefined;
  }
}
