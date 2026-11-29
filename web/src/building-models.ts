/** Small faceted surface models in map coordinates. Heights are measured in hex radii. */
import { DepositKind } from './core';
import type { BuildingKey } from './protocol';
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
};

export function buildingModel(kind: BuildingKey): readonly Face[] | undefined {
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
};

export function depositModel(kind: DepositKind): readonly Face[] {
  return DEPOSITS[kind];
}
