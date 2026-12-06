/** Small faceted surface models in map coordinates. Heights are measured in hex radii. */
import { DepositKind } from './core';
import type { BuildingKey, SurfaceLayerKey } from './protocol';
import { SUN } from './relief';

type Vertex = readonly [number, number, number];
type Mapping = readonly [Vertex, Vertex, Vertex];
const CERAMIC = 0;
export const SILICON = 1;
const STEEL = 2;
const OCHRE = 3;

/** Vertical component relative to the horizontal direction used by the terrain. */
export const BUILDING_SUN_HEIGHT = 0.65;

export interface Face {
  vertices: readonly Vertex[];
  color: string;
  material: number;
  mapping: Mapping;
}

function shade(color: string, factor: number): string {
  const channels = [1, 3, 5].map((offset) =>
    Math.round(parseInt(color.slice(offset, offset + 2), 16) * factor)
      .toString(16)
      .padStart(2, '0'),
  );
  return `#${channels.join('')}`;
}

function surface(
  vertices: readonly Vertex[],
  mapping: Mapping,
  color: string,
  material: number,
): Face {
  const [[x, y, z], [rx, ry, rz], [dx, dy, dz]] = mapping;
  const [ux, uy, uz] = [rx - x, ry - y, rz - z];
  const [vx, vy, vz] = [dx - x, dy - y, dz - z];
  const nx = uy * vz - uz * vy;
  const ny = uz * vx - ux * vz;
  const nz = ux * vy - uy * vx;
  const light =
    (nx * SUN.x + ny * SUN.y + nz * BUILDING_SUN_HEIGHT) /
    (Math.hypot(nx, ny, nz) * Math.hypot(1, BUILDING_SUN_HEIGHT));
  return { vertices, mapping, material, color: shade(color, 0.52 + 0.48 * Math.max(0, light)) };
}

function quad(
  vertices: readonly [Vertex, Vertex, Vertex, Vertex],
  color: string,
  material: number,
): Face {
  return surface(vertices, [vertices[0], vertices[1], vertices[3]], color, material);
}

function triangle(
  vertices: readonly [Vertex, Vertex, Vertex],
  color: string,
  material: number,
): Face {
  return surface(vertices, vertices, color, material);
}

function box(
  x: number,
  y: number,
  z: number,
  w: number,
  d: number,
  h: number,
  color: string,
  material = STEEL,
): Face[] {
  const a: Vertex = [x, y, z];
  const b: Vertex = [x + w, y, z];
  const c: Vertex = [x + w, y + d, z];
  const e: Vertex = [x, y + d, z];
  const top = ([px, py, pz]: Vertex): Vertex => [px, py, pz + h];
  return [
    quad([a, b, top(b), top(a)], color, material),
    quad([b, c, top(c), top(b)], color, material),
    quad([c, e, top(e), top(c)], color, material),
    quad([e, a, top(a), top(e)], color, material),
    quad([top(a), top(b), top(c), top(e)], color, material),
  ];
}

/** A faceted pressure vessel or tank with a flat top. */
function cylinder(
  x: number,
  y: number,
  z: number,
  radius: number,
  height: number,
  color: string,
  material = STEEL,
): Face[] {
  const segments = 12;
  const bottom: Vertex[] = [];
  const top: Vertex[] = [];
  for (let i = 0; i < segments; i++) {
    const angle = (i * Math.PI * 2) / segments;
    const px = x + Math.cos(angle) * radius;
    const py = y + Math.sin(angle) * radius;
    bottom.push([px, py, z]);
    top.push([px, py, z + height]);
  }
  const faces: Face[] = [];
  for (let i = 0; i < segments; i++) {
    const next = (i + 1) % segments;
    const a = bottom[i];
    const b = bottom[next];
    const c = top[next];
    const d = top[i];
    if (a && b && c && d) faces.push(quad([a, b, c, d], color, material));
  }
  const roof = z + height;
  faces.push(
    surface(
      top,
      [
        [x - radius, y - radius, roof],
        [x + radius, y - radius, roof],
        [x - radius, y + radius, roof],
      ],
      color,
      material,
    ),
  );
  return faces;
}

const MODELS: Record<BuildingKey, readonly Face[]> = {
  base: [
    ...box(-0.55, -0.4, 0, 1.1, 0.8, 0.08, '#89939a'),
    ...cylinder(-0.12, 0, 0.08, 0.31, 0.28, '#d9dedc', CERAMIC),
    ...cylinder(-0.12, 0, 0.36, 0.23, 0.12, '#eef1ed', CERAMIC),
    ...cylinder(-0.12, 0, 0.48, 0.13, 0.045, '#7094a4'),
    ...box(0.12, -0.12, 0.08, 0.32, 0.24, 0.18, '#bbc5c7', CERAMIC),
    ...box(0.37, -0.17, 0.08, 0.16, 0.34, 0.22, '#d7dedb', CERAMIC),
    ...box(0.41, -0.19, 0.16, 0.08, 0.03, 0.1, '#e4ab54', OCHRE),
    ...cylinder(-0.42, 0.25, 0.08, 0.08, 0.18, '#e8e7da', CERAMIC),
    ...cylinder(-0.42, -0.25, 0.08, 0.08, 0.18, '#e8e7da', CERAMIC),
  ],
  solar_array: [
    ...box(-0.25, -0.18, 0, 0.5, 0.36, 0.06, '#aab4b5'),
    ...cylinder(0, 0, 0.06, 0.08, 0.25, '#aab9bd'),
    quad(
      [
        [-0.57, -0.31, 0.42],
        [0.57, -0.31, 0.42],
        [0.57, 0.32, 0.24],
        [-0.57, 0.32, 0.24],
      ],
      '#3b5268',
      SILICON,
    ),
  ],
  regolith_mine: [
    ...box(-0.55, -0.37, 0, 1.1, 0.74, 0.07, '#797c79'),
    ...box(-0.5, -0.3, 0.07, 0.43, 0.5, 0.28, '#c3c7bf'),
    ...box(-0.43, -0.22, 0.35, 0.22, 0.23, 0.05, '#8d9997'),
    ...box(-0.45, 0.19, 0.17, 0.14, 0.025, 0.1, '#466a7a'),
    ...box(0.08, -0.23, 0.07, 0.07, 0.07, 0.58, '#d7a64f', OCHRE),
    ...box(0.4, -0.23, 0.07, 0.07, 0.07, 0.58, '#d7a64f', OCHRE),
    ...box(0.08, 0.15, 0.07, 0.07, 0.07, 0.58, '#d7a64f', OCHRE),
    ...box(0.4, 0.15, 0.07, 0.07, 0.07, 0.58, '#d7a64f', OCHRE),
    ...box(0.08, -0.23, 0.65, 0.39, 0.45, 0.06, '#bd944c', OCHRE),
    ...cylinder(0.275, 0, 0.07, 0.09, 0.48, '#8d999a'),
    ...cylinder(0.275, 0, 0.55, 0.048, 0.1, '#aeb8b8'),
    ...box(0.15, 0.07, 0.07, 0.27, 0.24, 0.1, '#806b58'),
  ],
  outpost: [
    ...box(-0.48, -0.32, 0, 0.96, 0.64, 0.07, '#858f92'),
    ...cylinder(-0.1, 0, 0.07, 0.24, 0.24, '#d2d9d5', CERAMIC),
    ...cylinder(-0.1, 0, 0.31, 0.18, 0.06, '#eef0e8', CERAMIC),
    ...box(0.16, -0.12, 0.07, 0.25, 0.24, 0.18, '#b9c3c3', CERAMIC),
    ...cylinder(-0.36, -0.2, 0.07, 0.045, 0.53, '#a6b3b7'),
    ...box(-0.43, -0.27, 0.59, 0.14, 0.14, 0.04, '#d2ad64', OCHRE),
  ],
  habitat: [
    ...box(-0.53, -0.34, 0, 1.06, 0.68, 0.07, '#859096'),
    ...cylinder(-0.26, 0, 0.07, 0.22, 0.3, '#dce2dd', CERAMIC),
    ...cylinder(0.26, 0, 0.07, 0.22, 0.3, '#dce2dd', CERAMIC),
    ...box(-0.09, -0.11, 0.14, 0.18, 0.22, 0.18, '#c3cfcc', CERAMIC),
    ...cylinder(-0.26, 0, 0.37, 0.13, 0.04, '#7494a4'),
    ...cylinder(0.26, 0, 0.37, 0.13, 0.04, '#7494a4'),
    ...box(-0.08, 0.1, 0.14, 0.16, 0.19, 0.17, '#abbabd', CERAMIC),
    ...box(-0.09, 0.21, 0.07, 0.18, 0.13, 0.07, '#7e8f93'),
  ],
  ice_miner: [
    ...box(-0.5, -0.36, 0, 1, 0.72, 0.07, '#829096'),
    ...box(-0.48, -0.27, 0.07, 0.37, 0.48, 0.23, '#cad7d9', CERAMIC),
    ...cylinder(-0.3, -0.04, 0.3, 0.13, 0.12, '#84b3c7'),
    ...box(0.14, -0.2, 0.07, 0.07, 0.07, 0.58, '#aebfc2'),
    ...box(0.38, -0.2, 0.07, 0.07, 0.07, 0.58, '#aebfc2'),
    ...box(0.14, 0.14, 0.07, 0.07, 0.07, 0.58, '#aebfc2'),
    ...box(0.38, 0.14, 0.07, 0.07, 0.07, 0.58, '#aebfc2'),
    ...box(0.14, -0.2, 0.65, 0.31, 0.41, 0.06, '#c2d6d9'),
    ...cylinder(0.3, 0, 0.07, 0.085, 0.54, '#94b9c8'),
    ...cylinder(0.3, 0, 0.61, 0.048, 0.04, '#bdcdd0'),
  ],
  electrolyzer: [
    ...box(-0.53, -0.35, 0, 1.06, 0.7, 0.07, '#859093'),
    ...box(-0.48, -0.27, 0.07, 0.45, 0.5, 0.32, '#ced8d6', CERAMIC),
    ...box(-0.4, -0.2, 0.39, 0.25, 0.24, 0.06, '#819a9f'),
    ...cylinder(0.17, -0.16, 0.07, 0.12, 0.43, '#bdcbce', CERAMIC),
    ...cylinder(0.17, 0.15, 0.07, 0.12, 0.43, '#a6c4cf', CERAMIC),
    ...box(0.29, -0.22, 0.18, 0.14, 0.45, 0.06, '#d1aa65', OCHRE),
  ],
  greenhouse: [
    ...box(-0.53, -0.35, 0, 1.06, 0.7, 0.08, '#89938d'),
    ...box(-0.45, -0.27, 0.08, 0.9, 0.54, 0.22, '#698a83'),
    quad(
      [
        [-0.45, -0.27, 0.3],
        [0.45, -0.27, 0.3],
        [0.45, 0, 0.47],
        [-0.45, 0, 0.47],
      ],
      '#68a49b',
      STEEL,
    ),
    quad(
      [
        [-0.45, 0, 0.47],
        [0.45, 0, 0.47],
        [0.45, 0.27, 0.3],
        [-0.45, 0.27, 0.3],
      ],
      '#68a49b',
      STEEL,
    ),
    triangle(
      [
        [-0.45, 0.27, 0.3],
        [-0.45, -0.27, 0.3],
        [-0.45, 0, 0.47],
      ],
      '#abd0bc',
      STEEL,
    ),
    triangle(
      [
        [0.45, -0.27, 0.3],
        [0.45, 0.27, 0.3],
        [0.45, 0, 0.47],
      ],
      '#abd0bc',
      STEEL,
    ),
    ...box(-0.45, -0.02, 0.466, 0.9, 0.04, 0.025, '#d9dfd4', CERAMIC),
    ...box(-0.14, 0.25, 0.08, 0.28, 0.1, 0.19, '#cbd7ce', CERAMIC),
  ],
  he3_extractor: [
    ...box(-0.52, -0.35, 0, 1.04, 0.7, 0.07, '#807e7b'),
    ...box(-0.49, -0.25, 0.07, 0.38, 0.45, 0.26, '#c7c7c0', CERAMIC),
    ...cylinder(0.15, -0.1, 0.07, 0.15, 0.4, '#b5babb'),
    ...cylinder(0.15, -0.1, 0.47, 0.1, 0.07, '#d6aa61', OCHRE),
    ...cylinder(0.37, 0.13, 0.07, 0.09, 0.32, '#c2c8c7'),
    ...box(-0.1, 0.06, 0.18, 0.4, 0.07, 0.07, '#d2a956', OCHRE),
    ...box(-0.42, -0.2, 0.33, 0.2, 0.2, 0.08, '#899a9b'),
  ],
  factory: [
    ...box(-0.55, -0.37, 0, 1.1, 0.74, 0.07, '#7f8889'),
    ...box(-0.46, -0.27, 0.07, 0.8, 0.54, 0.32, '#b5beb9', CERAMIC),
    ...box(-0.4, -0.22, 0.39, 0.3, 0.44, 0.08, '#8c9b99'),
    ...box(0.02, -0.22, 0.39, 0.23, 0.44, 0.08, '#8c9b99'),
    ...cylinder(0.43, -0.19, 0.07, 0.07, 0.59, '#9da8a8'),
    ...cylinder(0.43, 0.08, 0.07, 0.07, 0.46, '#a9b1ae'),
    ...cylinder(0.43, -0.19, 0.64, 0.079, 0.025, '#d0b278', OCHRE),
    ...cylinder(0.43, 0.08, 0.51, 0.079, 0.025, '#d0b278', OCHRE),
    ...box(-0.27, 0.26, 0.12, 0.23, 0.03, 0.17, '#607c84'),
  ],
  launchpad: [
    ...cylinder(0, 0, 0, 0.59, 0.09, '#7d8584'),
    ...cylinder(0, 0, 0.09, 0.37, 0.035, '#bdab78', OCHRE),
    ...box(-0.47, -0.3, 0.09, 0.13, 0.13, 0.64, '#b5bdb8'),
    ...box(-0.47, 0.17, 0.09, 0.13, 0.13, 0.64, '#b5bdb8'),
    ...box(-0.47, -0.3, 0.73, 0.13, 0.6, 0.07, '#d4b36d', OCHRE),
    ...cylinder(0.05, 0, 0.125, 0.1, 0.35, '#e2e5de', CERAMIC),
    ...cylinder(0.05, 0, 0.475, 0.055, 0.09, '#a8bcc0'),
  ],
  mass_driver: [
    ...box(-0.62, -0.27, 0, 1.24, 0.54, 0.08, '#778487'),
    ...box(-0.58, -0.22, 0.08, 1.16, 0.08, 0.14, '#a5b0ad'),
    ...box(-0.58, 0.14, 0.08, 1.16, 0.08, 0.14, '#a5b0ad'),
    ...box(-0.52, -0.12, 0.08, 1.04, 0.24, 0.06, '#526873'),
    ...[-0.53, -0.11, 0.31].flatMap((x) => [
      ...box(x, -0.22, 0.22, 0.09, 0.08, 0.145, '#ccb06a', OCHRE),
      ...box(x, 0.14, 0.22, 0.09, 0.08, 0.145, '#ccb06a', OCHRE),
      ...box(x, -0.22, 0.365, 0.09, 0.44, 0.045, '#ccb06a', OCHRE),
    ]),
    ...box(-0.48, 0.22, 0.08, 0.28, 0.16, 0.23, '#c5cfca', CERAMIC),
  ],
  shipyard: [
    ...box(-0.53, -0.36, 0, 1.06, 0.72, 0.07, '#778388'),
    ...box(-0.5, -0.3, 0.07, 0.08, 0.08, 0.58, '#c4a46b', OCHRE),
    ...box(0.42, -0.3, 0.07, 0.08, 0.08, 0.58, '#c4a46b', OCHRE),
    ...box(-0.5, 0.22, 0.07, 0.08, 0.08, 0.58, '#c4a46b', OCHRE),
    ...box(0.42, 0.22, 0.07, 0.08, 0.08, 0.58, '#c4a46b', OCHRE),
    ...box(-0.5, -0.3, 0.65, 1, 0.08, 0.07, '#d6b36b', OCHRE),
    ...box(-0.5, 0.22, 0.65, 1, 0.08, 0.07, '#d6b36b', OCHRE),
    ...box(-0.5, -0.3, 0.65, 0.08, 0.6, 0.07, '#d6b36b', OCHRE),
    ...box(0.42, -0.3, 0.65, 0.08, 0.6, 0.07, '#d6b36b', OCHRE),
    ...box(-0.28, -0.1, 0.07, 0.1, 0.2, 0.05, '#8e9f9f'),
    ...box(0.18, -0.1, 0.07, 0.1, 0.2, 0.05, '#8e9f9f'),
    ...box(-0.32, -0.14, 0.12, 0.64, 0.28, 0.2, '#c4cfd0', CERAMIC),
    ...cylinder(-0.2, 0, 0.32, 0.09, 0.12, '#839da7'),
    ...cylinder(0.2, 0, 0.32, 0.09, 0.12, '#839da7'),
  ],
  moxie_plant: [
    ...box(-0.42, -0.3, 0, 0.84, 0.6, 0.14, '#7d8a91'),
    ...cylinder(-0.18, 0, 0.14, 0.16, 0.32, '#cdd6db', CERAMIC),
    ...cylinder(0.2, 0, 0.14, 0.14, 0.28, '#5eb5e0', CERAMIC),
    ...box(-0.08, -0.08, 0.24, 0.18, 0.16, 0.12, '#e2a354', OCHRE),
    ...box(-0.32, -0.27, 0.14, 0.38, 0.12, 0.22, '#91a6a9'),
    ...cylinder(-0.18, 0, 0.46, 0.11, 0.045, '#647f87'),
    ...cylinder(0.2, 0, 0.42, 0.075, 0.055, '#b3dae2', CERAMIC),
  ],
  sabatier_plant: [
    ...box(-0.45, -0.36, 0, 0.9, 0.72, 0.12, '#6f7c85'),
    ...cylinder(-0.2, -0.1, 0.12, 0.17, 0.36, '#d99a4e', OCHRE),
    ...cylinder(0.2, 0.1, 0.12, 0.17, 0.36, '#d99a4e', OCHRE),
    ...box(-0.24, -0.06, 0.32, 0.48, 0.12, 0.1, '#a9b8be'),
    ...box(-0.32, 0.11, 0.12, 0.23, 0.18, 0.16, '#8b9a9d'),
    ...cylinder(-0.2, -0.1, 0.48, 0.1, 0.065, '#b8c2bd'),
    ...cylinder(0.2, 0.1, 0.48, 0.1, 0.065, '#b8c2bd'),
  ],
  geothermal_plant: [
    ...box(-0.46, -0.34, 0, 0.92, 0.68, 0.1, '#686e75'),
    ...box(-0.34, -0.22, 0.1, 0.68, 0.44, 0.24, '#9ea8ae'),
    ...cylinder(-0.16, 0, 0.34, 0.11, 0.32, '#e38047', OCHRE),
    ...cylinder(0.16, 0, 0.34, 0.09, 0.22, '#c8d2d8', CERAMIC),
    ...box(0.12, 0.16, 0.1, 0.29, 0.14, 0.1, '#b66e48', OCHRE),
    ...cylinder(-0.16, 0, 0.66, 0.077, 0.055, '#6d777a'),
  ],
  reactor: [
    ...box(-0.48, -0.44, 0, 0.96, 0.88, 0.1, '#606d7a'),
    ...cylinder(0, 0, 0.1, 0.32, 0.42, '#91b4c7', CERAMIC),
    ...cylinder(0, 0, 0.52, 0.2, 0.16, '#a8c7d0'),
    ...cylinder(0, 0, 0.68, 0.18, 0.035, '#5d8290'),
    ...box(-0.44, -0.1, 0.1, 0.88, 0.2, 0.2, '#b0bdc4'),
    ...box(-0.41, -0.37, 0.1, 0.71, 0.12, 0.23, '#6b7e88'),
  ],
  mars_launchpad: [
    ...box(-0.5, -0.42, 0, 1.0, 0.84, 0.12, '#7d6358'),
    ...box(-0.42, -0.34, 0.12, 0.84, 0.68, 0.08, '#ad7f63', OCHRE),
    ...box(-0.32, -0.32, 0.2, 0.12, 0.12, 0.54, '#c4cfd4', CERAMIC),
    ...box(-0.32, 0.12, 0.2, 0.12, 0.12, 0.54, '#c4cfd4', CERAMIC),
    ...box(-0.32, -0.32, 0.74, 0.12, 0.56, 0.055, '#cf9c63', OCHRE),
    ...cylinder(0.05, 0.04, 0.2, 0.14, 0.48, '#e6ecee', CERAMIC),
    ...cylinder(0.05, 0.04, 0.68, 0.084, 0.09, '#a2b6bb'),
  ],
  atmo_processor: [
    ...box(-0.5, -0.4, 0, 1.0, 0.8, 0.12, '#6b757d'),
    ...cylinder(-0.24, -0.1, 0.12, 0.16, 0.48, '#83b89a', CERAMIC),
    ...cylinder(0.14, 0.1, 0.12, 0.16, 0.54, '#83b89a', CERAMIC),
    ...cylinder(0.28, -0.16, 0.12, 0.12, 0.42, '#b8c8cd'),
    ...box(-0.4, 0.14, 0.12, 0.23, 0.19, 0.21, '#8eaaa1'),
    ...cylinder(-0.24, -0.1, 0.6, 0.095, 0.045, '#456e66'),
    ...cylinder(0.14, 0.1, 0.66, 0.095, 0.045, '#456e66'),
  ],
  methane_harvester: [
    ...box(-0.48, -0.44, 0, 0.96, 0.88, 0.1, '#586975'),
    ...cylinder(-0.18, -0.08, 0.1, 0.2, 0.38, '#d98a3b', CERAMIC),
    ...cylinder(0.2, 0.12, 0.1, 0.18, 0.34, '#d98a3b', CERAMIC),
    ...box(-0.36, 0.05, 0.1, 0.72, 0.16, 0.16, '#8fa3b0'),
  ],
  tholin_refinery: [
    ...box(-0.5, -0.42, 0, 1.0, 0.84, 0.12, '#735743'),
    ...cylinder(-0.2, 0, 0.12, 0.22, 0.44, '#c77a3e', OCHRE),
    ...cylinder(0.22, -0.12, 0.12, 0.14, 0.56, '#e2b278', CERAMIC),
    ...box(0.05, 0.08, 0.12, 0.34, 0.24, 0.24, '#9a806e'),
  ],
  cryo_turbine: [
    ...box(-0.36, -0.36, 0, 0.72, 0.72, 0.08, '#657582'),
    ...cylinder(0, 0, 0.08, 0.12, 0.54, '#dce6ec', CERAMIC),
    ...box(-0.42, -0.06, 0.52, 0.84, 0.12, 0.08, '#f0f5f7', CERAMIC),
    ...box(-0.06, -0.42, 0.52, 0.12, 0.84, 0.08, '#f0f5f7', CERAMIC),
  ],
  rtg_array: [
    ...box(-0.46, -0.4, 0, 0.92, 0.8, 0.1, '#58606c'),
    ...cylinder(-0.2, 0, 0.1, 0.15, 0.36, '#d9a44a'),
    ...cylinder(0.2, 0, 0.1, 0.15, 0.36, '#d9a44a'),
    ...box(-0.38, -0.32, 0.22, 0.76, 0.64, 0.05, '#a0adb8'),
  ],
  aero_hub: [
    ...box(-0.46, -0.42, 0, 0.92, 0.84, 0.09, '#5e6b78'),
    ...cylinder(0, 0, 0.09, 0.11, 0.52, '#c8d6de'),
    ...box(-0.4, -0.18, 0.56, 0.8, 0.36, 0.16, '#eab676', CERAMIC),
  ],
  ocean_drill: [
    ...box(-0.5, -0.44, 0, 1.0, 0.88, 0.12, '#475f70'),
    ...cylinder(0, 0, 0.12, 0.2, 0.52, '#6cbcd9', CERAMIC),
    ...cylinder(0, 0, 0.64, 0.09, 0.16, '#dbe8ed'),
    ...box(-0.4, -0.32, 0.12, 0.2, 0.64, 0.24, '#7f99a8'),
  ],
  titan_spaceport: [
    ...box(-0.52, -0.44, 0, 1.04, 0.88, 0.12, '#626875'),
    ...box(-0.42, -0.34, 0.12, 0.84, 0.68, 0.08, '#d49a56', OCHRE),
    ...box(-0.34, -0.32, 0.2, 0.12, 0.12, 0.58, '#cfd9de', CERAMIC),
    ...cylinder(0.06, 0.04, 0.2, 0.15, 0.52, '#f0f4f5', CERAMIC),
    ...cylinder(0.06, 0.04, 0.72, 0.09, 0.1, '#d98a3b'),
  ],
  brine_extractor: [
    ...box(-0.5, -0.42, 0, 1.0, 0.84, 0.1, '#58626e'),
    ...cylinder(-0.14, 0, 0.1, 0.22, 0.44, '#c8dce6', CERAMIC),
    ...cylinder(-0.14, 0, 0.54, 0.11, 0.18, '#eef6fa'),
    ...box(0.18, -0.24, 0.1, 0.24, 0.48, 0.26, '#7a94a6'),
  ],
  organic_clay_lab: [
    ...box(-0.52, -0.42, 0, 1.04, 0.84, 0.1, '#5a5f66'),
    ...cylinder(-0.16, 0, 0.1, 0.26, 0.34, '#b8a894', CERAMIC),
    ...box(0.16, -0.26, 0.1, 0.28, 0.52, 0.3, '#8fb89f', CERAMIC),
    ...cylinder(0.3, 0, 0.4, 0.08, 0.16, '#dbe8e0'),
  ],
  solar_concentrator: [
    ...box(-0.48, -0.4, 0, 0.96, 0.8, 0.08, '#535863'),
    ...cylinder(0, 0, 0.08, 0.14, 0.22, '#9aa5b5'),
    ...box(-0.42, -0.34, 0.3, 0.84, 0.68, 0.06, '#3b6ba6', SILICON),
    ...box(-0.12, -0.12, 0.36, 0.24, 0.24, 0.22, '#e6eef5'),
  ],
  belt_drydock: [
    ...box(-0.56, -0.46, 0, 1.12, 0.92, 0.12, '#4d535e'),
    ...box(-0.48, -0.38, 0.12, 0.96, 0.16, 0.42, '#a3aebd', CERAMIC),
    ...box(-0.48, 0.22, 0.12, 0.96, 0.16, 0.42, '#a3aebd', CERAMIC),
    ...cylinder(0.05, 0, 0.12, 0.16, 0.56, '#dce6ed', CERAMIC),
  ],
  ice_vault_habitat: [
    ...box(-0.52, -0.42, 0, 1.04, 0.84, 0.1, '#4c6780'),
    ...cylinder(-0.14, 0, 0.1, 0.3, 0.26, '#a5cde3', CERAMIC),
    ...cylinder(-0.14, 0, 0.36, 0.2, 0.1, '#d7eef9', CERAMIC),
    ...box(0.2, -0.22, 0.1, 0.26, 0.44, 0.24, '#79a5c4', CERAMIC),
  ],
  radiolysis_collector: [
    ...box(-0.48, -0.4, 0, 0.96, 0.8, 0.08, '#4f6275'),
    ...cylinder(-0.2, 0, 0.08, 0.16, 0.48, '#7ad1e8', CERAMIC),
    ...cylinder(0.2, -0.15, 0.08, 0.12, 0.38, '#5eb8d9'),
    ...cylinder(0.2, 0.18, 0.08, 0.12, 0.38, '#5eb8d9'),
  ],
  tidal_harness: [
    ...box(-0.54, -0.42, 0, 1.08, 0.84, 0.1, '#5d4a46'),
    ...box(-0.44, -0.26, 0.1, 0.28, 0.52, 0.44, '#c77e5b', OCHRE),
    ...box(0.16, -0.26, 0.1, 0.28, 0.52, 0.44, '#c77e5b', OCHRE),
    ...box(-0.16, -0.1, 0.28, 0.32, 0.2, 0.18, '#8be0f0'),
  ],
  cryobot_dock: [
    ...box(-0.5, -0.42, 0, 1.0, 0.84, 0.1, '#45596b'),
    ...cylinder(0, 0, 0.1, 0.22, 0.46, '#90d8f2', CERAMIC),
    ...cylinder(0, 0, 0.56, 0.1, 0.2, '#e2f6ff'),
  ],
  astro_bio_lab: [
    ...box(-0.54, -0.44, 0, 1.08, 0.88, 0.1, '#4d5d6e'),
    ...cylinder(-0.18, 0, 0.1, 0.24, 0.36, '#e3eef5', CERAMIC),
    ...box(0.14, -0.26, 0.1, 0.3, 0.52, 0.32, '#80c2a8', CERAMIC),
    ...cylinder(0.28, 0, 0.42, 0.09, 0.16, '#c7f0df'),
  ],
  glacier_extractor: [
    ...box(-0.49, -0.37, 0, 0.98, 0.74, 0.13, '#7f7061', OCHRE),
    ...cylinder(0, 0, 0.12, 0.18, 0.59, '#e1c4a0'),
    ...box(-0.34, -0.29, 0.14, 0.2, 0.58, 0.48, '#ce924d', OCHRE),
  ],
  cryo_caldera_tap: [
    ...box(-0.46, -0.38, 0, 0.92, 0.76, 0.16, '#79514f'),
    ...cylinder(-0.22, 0, 0.13, 0.17, 0.47, '#efbc9a', CERAMIC),
    ...cylinder(0.23, 0, 0.13, 0.12, 0.38, '#bab2af'),
    ...box(-0.24, -0.1, 0.43, 0.48, 0.2, 0.13, '#b8c2c7'),
  ],
  kuiper_beacon: [
    ...box(-0.39, -0.34, 0, 0.78, 0.68, 0.12, '#746d67'),
    ...cylinder(0, 0, 0.12, 0.09, 0.77, '#d7c6bb'),
    ...box(-0.2, -0.1, 0.7, 0.4, 0.2, 0.19, '#f3a978', OCHRE),
  ],
  interstellar_drydock: [
    ...box(-0.58, -0.38, 0, 1.16, 0.76, 0.12, '#63565b'),
    ...box(-0.53, -0.27, 0.12, 0.14, 0.54, 0.59, '#bb8065', OCHRE),
    ...box(0.39, -0.27, 0.12, 0.14, 0.54, 0.59, '#bb8065', OCHRE),
    ...box(-0.54, -0.25, 0.67, 1.08, 0.12, 0.12, '#e6b795'),
    ...box(-0.41, -0.12, 0.31, 0.82, 0.24, 0.22, '#e0e0e3', CERAMIC),
  ],
  jovian_launchpad: [
    ...box(-0.54, -0.46, 0, 1.08, 0.92, 0.12, '#4a5766'),
    ...box(-0.36, -0.34, 0.12, 0.14, 0.14, 0.62, '#a7c4d9', CERAMIC),
    ...cylinder(0.08, 0.02, 0.12, 0.16, 0.54, '#e6f2fa', CERAMIC),
    ...cylinder(0.08, 0.02, 0.66, 0.09, 0.12, '#73c6eb'),
  ],
  compute_core: [
    ...box(-0.5, -0.5, 0, 1.0, 1.0, 0.12, '#2d3548'),
    ...cylinder(0, 0, 0.12, 0.36, 0.42, '#3d4f7a', STEEL),
    ...cylinder(0, 0, 0.54, 0.24, 0.22, '#6be3ff', CERAMIC),
    ...box(-0.42, -0.08, 0.12, 0.14, 0.16, 0.38, '#4e6694'),
    ...box(0.28, -0.08, 0.12, 0.14, 0.16, 0.38, '#4e6694'),
  ],
  point_defense: [
    ...box(-0.48, -0.48, 0, 0.96, 0.96, 0.14, '#444b54'),
    ...cylinder(0, 0, 0.14, 0.3, 0.28, '#8d99a6', CERAMIC),
    ...box(-0.1, -0.38, 0.34, 0.2, 0.54, 0.16, '#cfd8e3', STEEL),
    ...cylinder(0.22, 0.18, 0.22, 0.11, 0.32, '#f08c42'),
  ],
};

const MARS_COLONY = [
  ...box(-0.53, -0.35, 0, 1.06, 0.7, 0.08, '#947669'),
  ...cylinder(-0.1, 0, 0.08, 0.32, 0.31, '#e2d0bd', CERAMIC),
  ...cylinder(-0.1, 0, 0.39, 0.24, 0.085, '#e9e4d5', CERAMIC),
  ...cylinder(-0.1, 0, 0.475, 0.125, 0.048, '#789ba9'),
  ...box(0.19, -0.14, 0.08, 0.3, 0.28, 0.24, '#bbc9c8', CERAMIC),
  ...box(0.465, -0.095, 0.14, 0.045, 0.19, 0.13, '#cf925c', OCHRE),
  ...box(0.37, -0.13, 0.08, 0.18, 0.26, 0.055, '#9c998e'),
  ...cylinder(-0.4, -0.22, 0.08, 0.075, 0.22, '#b9cbd0'),
  ...cylinder(-0.4, 0.22, 0.08, 0.075, 0.22, '#b9cbd0'),
];

const TITAN_COLONY = [
  ...box(-0.54, -0.36, 0, 1.08, 0.72, 0.09, '#6d5e50'),
  ...cylinder(-0.08, 0, 0.09, 0.34, 0.32, '#e3be8a', CERAMIC),
  ...cylinder(-0.08, 0, 0.41, 0.22, 0.1, '#f0d8b1', CERAMIC),
  ...box(0.2, -0.15, 0.09, 0.28, 0.3, 0.24, '#92b6c7', CERAMIC),
  ...cylinder(-0.42, -0.22, 0.09, 0.08, 0.26, '#e08b36'),
  ...cylinder(-0.42, 0.22, 0.09, 0.08, 0.26, '#e08b36'),
];

const CERES_COLONY = [
  ...box(-0.54, -0.36, 0, 1.08, 0.72, 0.09, '#555b66'),
  ...cylinder(-0.08, 0, 0.09, 0.32, 0.3, '#cfd8e0', CERAMIC),
  ...cylinder(-0.08, 0, 0.39, 0.2, 0.1, '#eef5fa', CERAMIC),
  ...box(0.2, -0.15, 0.09, 0.28, 0.3, 0.22, '#7d98ad', CERAMIC),
  ...cylinder(-0.4, -0.22, 0.09, 0.08, 0.24, '#9ab2c4'),
  ...cylinder(-0.4, 0.22, 0.09, 0.08, 0.24, '#9ab2c4'),
];

const EUROPA_COLONY = [
  ...box(-0.54, -0.36, 0, 1.08, 0.72, 0.09, '#49637a'),
  ...cylinder(-0.08, 0, 0.09, 0.32, 0.28, '#b8dcf0', CERAMIC),
  ...cylinder(-0.08, 0, 0.37, 0.2, 0.1, '#e8f6ff', CERAMIC),
  ...box(0.2, -0.15, 0.09, 0.28, 0.3, 0.22, '#7db4d6', CERAMIC),
  ...cylinder(-0.4, -0.22, 0.09, 0.08, 0.24, '#88d0ec'),
  ...cylinder(-0.4, 0.22, 0.09, 0.08, 0.24, '#88d0ec'),
];

export function buildingModel(
  kind: BuildingKey,
  layer: SurfaceLayerKey | boolean = false,
): readonly Face[] | undefined {
  if (kind === 'base') {
    if (layer === true || layer === 'mars') return MARS_COLONY;
    if (layer === 'titan') return TITAN_COLONY;
    if (layer === 'ceres') return CERES_COLONY;
    if (layer === 'europa') return EUROPA_COLONY;
    if (layer === 'pluto') return MARS_COLONY;
  }
  return MODELS[kind];
}

/** Taper a ground footprint into an offset peak, keeping the mineral's shape when it rotates. */
function shard(foot: readonly Vertex[], peak: Vertex, color: string): Face[] {
  return foot.flatMap((vertex, i) => {
    const next = foot[(i + 1) % foot.length];
    return next ? [triangle([vertex, next, peak], color, STEEL)] : [];
  });
}

const DEPOSITS: Record<DepositKind, readonly Face[]> = {
  [DepositKind.WaterIce]: [
    ...shard(
      [
        [0, -0.37, 0],
        [0.22, -0.06, 0],
        [-0.04, 0.25, 0],
        [-0.24, -0.03, 0],
      ],
      [-0.08, -0.12, 0.48],
      '#a5ddff',
    ),
    ...shard(
      [
        [0.23, -0.02, 0],
        [0.4, 0.19, 0],
        [0.2, 0.35, 0],
        [0.05, 0.17, 0],
      ],
      [0.22, 0.15, 0.29],
      '#76c3fa',
    ),
  ],
  // The magenta inclusions preserve the map cue for helium-3-bearing regolith.
  [DepositKind.Helium3]: [
    ...shard(
      [
        [0, -0.4, 0],
        [0.36, 0.22, 0],
        [-0.38, 0.21, 0],
      ],
      [-0.13, 0.02, 0.24],
      '#ba789e',
    ),
    ...shard(
      [
        [0.13, -0.18, 0.08],
        [0.32, 0.16, 0],
        [0.06, 0.14, 0.13],
      ],
      [0.11, 0.05, 0.29],
      '#f68ab7',
    ),
  ],
  [DepositKind.Minerals]: [
    ...box(-0.31, -0.25, 0, 0.59, 0.44, 0.13, '#cc8551'),
    ...shard(
      [
        [-0.31, -0.25, 0.13],
        [0.28, -0.25, 0.13],
        [0.28, 0.19, 0.13],
        [-0.31, 0.19, 0.13],
      ],
      [0.17, -0.1, 0.28],
      '#f7aa59',
    ),
    ...shard(
      [
        [-0.29, 0.1, 0],
        [0.01, 0.1, 0.08],
        [-0.03, 0.36, 0],
        [-0.32, 0.32, 0],
      ],
      [-0.2, 0.23, 0.18],
      '#ce8855',
    ),
  ],
  [DepositKind.Geothermal]: [
    ...shard(
      [
        [-0.34, -0.17, 0],
        [0.34, -0.23, 0],
        [0.31, 0.25, 0],
        [-0.25, 0.33, 0],
      ],
      [0.02, 0, 0.13],
      '#925641',
    ),
    ...shard(
      [
        [-0.22, -0.15, 0.05],
        [0.25, 0, 0.05],
        [0.16, 0.09, 0.05],
        [-0.25, -0.08, 0.05],
      ],
      [0, 0, 0.145],
      '#ffaf68',
    ),
    ...shard(
      [
        [-0.32, -0.08, 0.04],
        [-0.14, 0.06, 0.09],
        [-0.33, 0.18, 0],
      ],
      [-0.25, 0.02, 0.21],
      '#68473e',
    ),
    ...shard(
      [
        [0.09, -0.22, 0.04],
        [0.29, -0.13, 0.04],
        [0.18, -0.05, 0.09],
      ],
      [0.19, -0.14, 0.19],
      '#765047',
    ),
  ],
  [DepositKind.HydrocarbonLake]: [
    ...box(-0.36, -0.3, 0, 0.72, 0.6, 0.04, '#d98a3b'),
    ...box(-0.22, -0.18, 0.04, 0.44, 0.36, 0.03, '#f0b865'),
  ],
  [DepositKind.TholinDunes]: [
    ...shard(
      [
        [-0.36, -0.22, 0],
        [0.34, -0.28, 0],
        [0.32, 0.26, 0],
        [-0.3, 0.28, 0],
      ],
      [-0.04, -0.05, 0.24],
      '#c76f3b',
    ),
    ...shard(
      [
        [-0.08, 0.02, 0],
        [0.36, 0.1, 0],
        [0.18, 0.36, 0],
      ],
      [0.15, 0.16, 0.17],
      '#e39458',
    ),
  ],
  [DepositKind.CryoVent]: [
    ...cylinder(-0.08, -0.06, 0, 0.24, 0.14, '#4e798c'),
    ...cylinder(-0.08, -0.06, 0.14, 0.14, 0.22, '#7ecde6'),
    ...cylinder(0.18, 0.14, 0, 0.14, 0.18, '#66b2cc'),
  ],
  [DepositKind.BrineFacula]: [
    ...shard(
      [
        [0, -0.38, 0],
        [0.34, 0, 0],
        [0, 0.38, 0],
        [-0.34, 0, 0],
      ],
      [0, 0, 0.34],
      '#f2f7fa',
    ),
    ...shard(
      [
        [0.14, -0.2, 0],
        [0.4, 0.16, 0],
        [0.06, 0.32, 0],
      ],
      [0.2, 0.08, 0.2],
      '#cde2ed',
    ),
  ],
  [DepositKind.OrganicClay]: [
    ...shard(
      [
        [-0.34, -0.22, 0],
        [0.24, -0.32, 0],
        [0.36, 0.2, 0],
        [-0.22, 0.32, 0],
      ],
      [0, 0, 0.2],
      '#7a6d5e',
    ),
    ...shard(
      [
        [-0.14, 0.06, 0],
        [0.34, 0.02, 0],
        [0.18, 0.34, 0],
      ],
      [0.12, 0.14, 0.15],
      '#6b997c',
    ),
  ],
  [DepositKind.LineaeCrack]: [
    ...shard(
      [
        [-0.4, -0.14, 0],
        [0.4, -0.24, 0],
        [0.36, 0.06, 0],
        [-0.36, 0.16, 0],
      ],
      [0, -0.04, 0.24],
      '#b86b4d',
    ),
    ...shard(
      [
        [-0.32, 0.12, 0],
        [0.34, 0.08, 0],
        [0.26, 0.32, 0],
        [-0.28, 0.34, 0],
      ],
      [0.02, 0.2, 0.18],
      '#8c4e38',
    ),
  ],
  [DepositKind.NitrogenIce]: [
    ...cylinder(-0.09, 0, 0, 0.28, 0.09, '#f4e3bf'),
    ...cylinder(0.08, -0.04, 0.09, 0.21, 0.07, '#fff3d8'),
  ],
  [DepositKind.DeepTholin]: [
    ...cylinder(0, 0, 0, 0.29, 0.1, '#633945'),
    ...cylinder(-0.11, 0.1, 0.1, 0.14, 0.08, '#96616c'),
  ],
  [DepositKind.CryoCaldera]: [
    ...cylinder(0, 0, 0, 0.33, 0.13, '#a4766e'),
    ...cylinder(0, 0, 0.13, 0.24, 0.09, '#644753'),
    ...cylinder(0, 0, 0.22, 0.11, 0.06, '#95d8e0'),
  ],
  [DepositKind.PlumeVent]: [
    ...cylinder(-0.04, -0.02, 0, 0.24, 0.12, '#5a82a6'),
    ...cylinder(-0.04, -0.02, 0.12, 0.14, 0.26, '#a6e5ff'),
    ...cylinder(0.18, 0.14, 0, 0.12, 0.2, '#d4f4ff'),
  ],
};

export function depositModel(kind: DepositKind): readonly Face[] {
  return DEPOSITS[kind];
}
