/**
 * Silhouette of every structure kind. Used by the canvas renderer and by the DOM legend/build
 * menu, so a building is recognisable by shape and never only by colour (AGENTS.md §5).
 * Polygons are in a -1..1 box; `null` means a circle.
 */
import type { BuildingKey } from './protocol';

export type Polygon = readonly (readonly [number, number])[];

const SHAPES: Record<BuildingKey, Polygon | null> = {
  base: null,
  outpost: [
    [0, -0.9],
    [0.85, 0.7],
    [-0.85, 0.7],
  ],
  habitat: [
    [0, -0.95],
    [0.9, -0.2],
    [0.9, 0.85],
    [-0.9, 0.85],
    [-0.9, -0.2],
  ],
  solar_array: [
    [-1, -0.45],
    [1, -0.45],
    [1, 0.45],
    [-1, 0.45],
  ],
  ice_miner: [
    [0, -1],
    [0.8, 0],
    [0, 1],
    [-0.8, 0],
  ],
  electrolyzer: [
    [-0.5, -0.87],
    [0.5, -0.87],
    [1, 0],
    [0.5, 0.87],
    [-0.5, 0.87],
    [-1, 0],
  ],
  greenhouse: [
    [-0.95, 0.7],
    [-0.8, -0.1],
    [-0.35, -0.7],
    [0.35, -0.7],
    [0.8, -0.1],
    [0.95, 0.7],
  ],
  regolith_mine: [
    [-0.55, -0.8],
    [0.55, -0.8],
    [1, 0.8],
    [-1, 0.8],
  ],
  he3_extractor: [
    [-0.9, -0.7],
    [0.9, -0.7],
    [0, 0.95],
  ],
  factory: [
    [-0.9, 0.85],
    [-0.9, -0.2],
    [-0.3, -0.7],
    [-0.3, -0.2],
    [0.3, -0.7],
    [0.3, -0.2],
    [0.9, -0.7],
    [0.9, 0.85],
  ],
  launchpad: [
    [0, -1],
    [0.7, -0.1],
    [0.3, -0.1],
    [0.3, 0.9],
    [-0.3, 0.9],
    [-0.3, -0.1],
    [-0.7, -0.1],
  ],
  mass_driver: [
    [-1, -0.28],
    [0.65, -0.28],
    [1, -0.7],
    [1, 0.7],
    [0.65, 0.28],
    [-1, 0.28],
  ],
  shipyard: [
    [0, -1],
    [0.3, -0.3],
    [1, -0.3],
    [0.42, 0.15],
    [0.62, 0.9],
    [0, 0.48],
    [-0.62, 0.9],
    [-0.42, 0.15],
    [-1, -0.3],
    [-0.3, -0.3],
  ],
  moxie_plant: [
    [-0.75, -0.6],
    [0.75, -0.6],
    [0.95, 0],
    [0.75, 0.6],
    [-0.75, 0.6],
    [-0.95, 0],
  ],
  sabatier_plant: [
    [-0.85, -0.75],
    [0, -0.95],
    [0.85, -0.75],
    [0.85, 0.75],
    [-0.85, 0.75],
  ],
  geothermal_plant: [
    [-0.9, 0.8],
    [-0.4, -0.9],
    [0.4, -0.9],
    [0.9, 0.8],
    [0.35, 0.8],
    [0.2, 0.15],
    [-0.2, 0.15],
    [-0.35, 0.8],
  ],
  reactor: [
    [0, -1],
    [0.85, -0.5],
    [0.85, 0.5],
    [0, 1],
    [-0.85, 0.5],
    [-0.85, -0.5],
  ],
  mars_launchpad: [
    [0, -1],
    [0.85, 0.05],
    [0.4, 0.05],
    [0.65, 0.9],
    [-0.65, 0.9],
    [-0.4, 0.05],
    [-0.85, 0.05],
  ],
  atmo_processor: [
    [-0.95, 0.85],
    [-0.95, -0.35],
    [-0.55, -0.85],
    [-0.15, -0.35],
    [-0.15, -0.85],
    [0.25, -0.35],
    [0.25, -0.85],
    [0.95, -0.35],
    [0.95, 0.85],
  ],
};

export function shapeOf(kind: BuildingKey): Polygon | null {
  return SHAPES[kind];
}

/** SVG `points` attribute for a 20×20 icon box (null for the circle). */
export function svgPoints(kind: BuildingKey): string | null {
  const poly = SHAPES[kind];
  if (!poly) return null;
  return poly.map(([x, y]) => `${(10 + x * 8).toFixed(2)},${(10 + y * 8).toFixed(2)}`).join(' ');
}
