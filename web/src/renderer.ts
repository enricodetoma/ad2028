/**
 * The only surface the UI uses to draw a map (AGENTS.md §2). No component touches a canvas or a
 * WebGL object directly, so the backend can change (Canvas 2D today, Three.js or PixiJS later)
 * without touching the UI.
 */
import type { MapData, Tile } from './core';

/** Camera: `(cx, cy)` is the world point at the viewport centre, `scale` is CSS pixels per hex size. */
export interface ViewState {
  cx: number;
  cy: number;
  scale: number;
}

export interface Scene {
  map: MapData;
  hover: { q: number; r: number } | null;
}

export interface MapRenderer {
  /** Attaches the renderer's DOM element to `container` and returns it (the pointer event target). */
  mount(container: HTMLElement): HTMLElement;
  /** Viewport size in CSS pixels. */
  resize(width: number, height: number): void;
  setView(view: ViewState): void;
  /** Draws the scene with the current view. */
  draw(scene: Scene): void;
  /** The tile under a viewport point (CSS pixels, relative to the canvas), or `null`. */
  pick(map: MapData, x: number, y: number): Tile | null;
  /** The view that shows the whole map. */
  fit(map: MapData): ViewState;
  dispose(): void;
}
