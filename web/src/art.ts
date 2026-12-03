/**
 * Original vector art made for this project (licensed MIT like the rest of the repository, see
 * `docs/art/style.md`): an emblem per superpower and an icon per resource. Everything is a simple
 * geometric shape, so meaning never depends on colour alone; the accessible name always comes from
 * the surrounding text (the SVGs are `aria-hidden`).
 */
import { h, svg } from './dom';
import type {
  BuildingKey,
  CeresGoalKey,
  EuropaGoalKey,
  ResourceKey,
  SuperpowerKey,
} from './protocol';

type DepartureGoalKey = import('./protocol').PlutoGoalKey;
type OrbitalCraftKey = import('./protocol').SatelliteKey;
const DEPARTURE_CELLS: Partial<Record<BuildingKey | OrbitalCraftKey, number>> &
  Record<DepartureGoalKey, number> = {
  plume_skimmer: 0,
  enceladus_refuel_depot: 1,
  plume_spectrometer: 2,
  charon_optical_relay: 3,
  sgl_precursor: 4,
  glacier_extractor: 5,
  cryo_caldera_tap: 6,
  kuiper_beacon: 7,
  interstellar_drydock: 8,
  kuiper_outpost: 9,
  astrobiology_synthesis: 10,
  beyond_the_solar_system: 11,
};

export function interstellarIcon(
  key: BuildingKey | OrbitalCraftKey | DepartureGoalKey,
): HTMLSpanElement | undefined {
  const cell = DEPARTURE_CELLS[key];
  if (cell === undefined) return undefined;
  const icon = h('span', { class: 'odyssey-icon interstellar-icon', 'aria-hidden': 'true' });
  icon.style.backgroundPosition = `${((cell % 4) * 100) / 3}% ${Math.floor(cell / 4) * 50}%`;
  return icon;
}

type OdysseyGoalKey = CeresGoalKey | EuropaGoalKey;

// Cell indices in assets/odyssey-icons.webp, left to right and top to bottom.
const ODYSSEY_CELLS: Partial<Record<BuildingKey, number>> & Record<OdysseyGoalKey, number> = {
  brine_extractor: 0,
  organic_clay_lab: 1,
  solar_concentrator: 2,
  belt_drydock: 3,
  ice_vault_habitat: 4,
  radiolysis_collector: 5,
  tidal_harness: 6,
  cryobot_dock: 7,
  astro_bio_lab: 8,
  jovian_launchpad: 9,
  ceres_foothold: 10,
  belt_stepping_stone: 11,
  ceres_prebiotic_survey: 12,
  shielded_sub_ice_colony: 13,
  jovian_infrastructure: 14,
  europa_ocean_life_search: 15,
};

export function odysseyIcon(key: OdysseyGoalKey): HTMLSpanElement;
export function odysseyIcon(key: BuildingKey): HTMLSpanElement | undefined;
export function odysseyIcon(key: BuildingKey | OdysseyGoalKey): HTMLSpanElement | undefined {
  const cell = ODYSSEY_CELLS[key];
  if (cell === undefined) return undefined;
  const column = cell % 4;
  const row = Math.floor(cell / 4);
  const icon = h('span', { class: 'odyssey-icon', 'aria-hidden': 'true' });
  icon.style.backgroundPosition = `${(column * 100) / 3}% ${(row * 100) / 3}%`;
  return icon;
}

type Shapes = readonly SVGElement[];

const INK = '#0b0e16';

function frame(size: number, ...shapes: Shapes): SVGElement {
  return svg(
    'svg',
    {
      width: String(size),
      height: String(size),
      viewBox: '0 0 24 24',
      'aria-hidden': 'true',
      class: 'art',
    },
    ...shapes,
  );
}

const poly = (points: string, fill: string, extra: Record<string, string> = {}): SVGElement =>
  svg('polygon', {
    points,
    fill,
    stroke: INK,
    'stroke-width': '1',
    'stroke-linejoin': 'round',
    ...extra,
  });
const circ = (
  cx: number,
  cy: number,
  r: number,
  fill: string,
  extra: Record<string, string> = {},
): SVGElement =>
  svg('circle', {
    cx: String(cx),
    cy: String(cy),
    r: String(r),
    fill,
    stroke: INK,
    'stroke-width': '1',
    ...extra,
  });
const rect = (x: number, y: number, w: number, h: number, fill: string): SVGElement =>
  svg('rect', {
    x: String(x),
    y: String(y),
    width: String(w),
    height: String(h),
    fill,
    stroke: INK,
    'stroke-width': '1',
  });
const line = (x1: number, y1: number, x2: number, y2: number, stroke: string): SVGElement =>
  svg('line', {
    x1: String(x1),
    y1: String(y1),
    x2: String(x2),
    y2: String(y2),
    stroke,
    'stroke-width': '1.6',
    'stroke-linecap': 'round',
  });

/** One drawing per superpower; each has its own silhouette so it is recognisable in greyscale too. */
const EMBLEMS: Record<SuperpowerKey, () => Shapes> = {
  // Star over a stripe: a launch-minded power.
  usa: () => [
    circ(12, 12, 10.5, '#274c9a'),
    poly('12,4 14,10 20,10 15,14 17,20 12,16 7,20 9,14 4,10 10,10', '#f2f4fa'),
  ],
  // A tall gate and a rising bar: fast construction.
  china: () => [
    circ(12, 12, 10.5, '#b3262b'),
    rect(6, 14, 12, 3, '#ffd43b'),
    rect(8, 7, 2.6, 8, '#ffd43b'),
    rect(13.4, 7, 2.6, 8, '#ffd43b'),
    rect(7, 5.5, 10, 2.2, '#ffd43b'),
  ],
  // A ring of stars: solar and cooperation.
  eu: () => [
    circ(12, 12, 10.5, '#1f3f9c'),
    ...Array.from({ length: 8 }, (_, i) => {
      const a = (i / 8) * Math.PI * 2;
      return circ(12 + Math.cos(a) * 6.5, 12 + Math.sin(a) * 6.5, 1.5, '#ffd43b');
    }),
  ],
  // A wheel with spokes: building economy.
  india: () => [
    circ(12, 12, 10.5, '#e68a2e'),
    circ(12, 12, 6, 'none', { stroke: '#ffffff', 'stroke-width': '1.6' }),
    ...Array.from({ length: 6 }, (_, i) => {
      const a = (i / 6) * Math.PI * 2;
      return line(12, 12, 12 + Math.cos(a) * 6, 12 + Math.sin(a) * 6, '#ffffff');
    }),
    circ(12, 12, 1.6, '#ffffff'),
  ],
  // A hexagon and a rising chart: private capital.
  private_consortium: () => [
    poly('12,1.5 21.2,6.75 21.2,17.25 12,22.5 2.8,17.25 2.8,6.75', '#3a3f4e'),
    poly('6,16 10,11 13,14 18,7 18,10 13,17 10,14 6,19', '#69db7c'),
  ],
};

/** One drawing per resource: a shape of its own. */
const ICONS: Record<ResourceKey, () => Shapes> = {
  oxygen: () => [circ(12, 12, 8, '#74c0fc'), circ(12, 12, 3.2, '#07090f', { stroke: 'none' })],
  water: () => [poly('12,2.5 19,13 17,19.5 12,21.5 7,19.5 5,13', '#4dabf7')],
  food: () => [
    circ(12, 14, 7, '#8ce99a'),
    line(12, 7, 12, 3, '#8ce99a'),
    line(12, 5, 16, 3.5, '#8ce99a'),
  ],
  energy: () => [poly('14,2 6,13 11,13 9,22 18,10 12.5,10', '#ffe066')],
  credits: () => [circ(12, 12, 9, '#f1c40f'), rect(10.8, 6.5, 2.4, 11, '#7a5c00')],
  minerals: () => [poly('4,19 8,8 14,6 20,12 18,19', '#ffa94d')],
  propellant: () => [
    poly('12,2 17,10 17,20 7,20 7,10', '#da77f2'),
    poly('9,20 12,24 15,20', '#ff8787'),
  ],
  helium3: () => [
    poly('12,3 22,20 2,20', '#f783ac'),
    circ(12, 15, 2.6, '#07090f', { stroke: 'none' }),
  ],
  hydrocarbons: () => [
    poly('12,2.5 18.5,11 16.5,19.5 12,22 7.5,19.5 5.5,11', '#e08b36'),
    circ(12, 14.5, 2.5, '#2b1605', { stroke: 'none' }),
  ],
  bio_data: () => [
    line(7, 4, 17, 20, '#20c997'),
    line(17, 4, 7, 20, '#3bc9db'),
    line(8.5, 8, 15.5, 8, '#a5f3fc'),
    line(8.5, 16, 15.5, 16, '#a5f3fc'),
    circ(7, 4, 2.2, '#20c997'),
    circ(17, 4, 2.2, '#3bc9db'),
    circ(7, 20, 2.2, '#3bc9db'),
    circ(17, 20, 2.2, '#20c997'),
  ],
};

export function emblem(key: SuperpowerKey, size = 22): SVGElement {
  return frame(size, ...EMBLEMS[key]());
}

export function resourceIcon(key: ResourceKey, size = 16): SVGElement {
  return frame(size, ...ICONS[key]());
}

export const EMBLEM_KEYS = Object.keys(EMBLEMS) as SuperpowerKey[];
export const ICON_KEYS = Object.keys(ICONS) as ResourceKey[];
