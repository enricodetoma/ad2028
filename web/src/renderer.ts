/**
 * The only surface the UI uses to draw a map (AGENTS.md §2). No component touches a canvas or a
 * WebGL object directly, so the backend can change (Canvas 2D today, Three.js or PixiJS later)
 * without touching the UI.
 */
import type { MapData, Tile } from './core';
import type {
  BuildingKey,
  CeresHazardKey,
  DustLevelKey,
  EuropaCycleKey,
  SurfaceLayerKey,
  TitanWeatherKey,
} from './protocol';
import type { Camera } from './projection';

/**
 * Camera: `(cx, cy)` is the world point at the viewport centre, `scale` is CSS pixels per hex size,
 * `angle` rotates the view about its centre and `tilt` squashes it (1 = top-down).
 */
export type ViewState = Camera;

/** A structure to draw on the map. */
export interface StructureMark {
  q: number;
  r: number;
  kind: BuildingKey;
  owner: number;
  /** Still under construction: drawn dashed and faded. */
  building: boolean;
  /** A drafted order that has not been sent yet: drawn as an outline only. */
  ghost: boolean;
}

/** Game layer on top of the terrain. All absent in the plain map preview. */
export interface Overlay {
  structures: readonly StructureMark[];
  /** Indexed like `map.tiles`: currently within vision. Explored-but-not-visible hexes are veiled. */
  visible: readonly boolean[];
  /** Indices of `map.tiles` offered as valid placement sites. */
  highlights: ReadonlySet<number>;
  selected: { q: number; r: number } | null;
  /** Teammates' map pings (concentric rings in the pinger's colour). */
  pings?: readonly { q: number; r: number; owner: number }[];
}

export interface Scene {
  map: MapData;
  hover: { q: number; r: number } | null;
  overlay?: Overlay;
  terrainTextures?: boolean;
  layer?: SurfaceLayerKey;
  dustLevel?: DustLevelKey;
  titanWeather?: TitanWeatherKey;
  ceresHazard?: CeresHazardKey;
  europaCycle?: EuropaCycleKey;
  plutoFreeze?: boolean;
}

export interface MapRenderer {
  /** Attaches the pointer event target. The renderer requests a redraw when an asset loads. */
  mount(container: HTMLElement, invalidate: () => void): HTMLElement;
  /** Viewport size in CSS pixels. */
  resize(width: number, height: number): void;
  setView(view: ViewState): void;
  /** Draws the scene with the current view. */
  draw(scene: Scene): void;
  /** The tile under a viewport point (CSS pixels, relative to the canvas), or `null`; raised hexes occlude those behind. */
  pick(map: MapData, x: number, y: number): Tile | null;
  /** Draw the hex grid (gaps and outlines between hexes) or merge the hexes into one surface. */
  setGrid(on: boolean): void;
  /** The view that shows the whole map at the given tilt (angle 0). */
  fit(map: MapData, tilt: number): ViewState;
  dispose(): void;
}
