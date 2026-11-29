import './style.css';
import { CanvasMapRenderer, PLAYER_COLORS } from './canvas-renderer';
import {
  DepositKind,
  LIMITS,
  Light,
  MapGenError,
  Terrain,
  generateMap,
  loadCore,
  type MapData,
  type Tile,
} from './core';
import {
  LOCALES,
  createTranslator,
  isLocale,
  pickLocale,
  type Locale,
  type MessageKey,
  type Translator,
} from './i18n';
import { MapViewController } from './map-view';

const U64_MAX = 2n ** 64n - 1n;
const DEFAULTS = { seed: '2028', players: 4, radius: 24 };
const LANG_STORAGE_KEY = 'ad2028.lang';

const TERRAIN_KEYS: Record<Terrain, MessageKey> = {
  [Terrain.Plain]: 'terrain.plain',
  [Terrain.Highland]: 'terrain.highland',
  [Terrain.CraterFloor]: 'terrain.crater_floor',
  [Terrain.CraterRim]: 'terrain.crater_rim',
  [Terrain.Peak]: 'terrain.peak',
};
const LIGHT_KEYS: Record<Light, MessageKey> = {
  [Light.Variable]: 'light.variable',
  [Light.EternalLight]: 'light.eternal_light',
  [Light.PermanentShadow]: 'light.permanent_shadow',
};
const DEPOSIT_KEYS: Record<DepositKind, MessageKey> = {
  [DepositKind.WaterIce]: 'deposit.water_ice',
  [DepositKind.Helium3]: 'deposit.helium3',
  [DepositKind.Minerals]: 'deposit.minerals',
};
const ERROR_KEYS: Record<MapGenError['code'], MessageKey> = {
  'map_gen.invalid_radius': 'error.map_gen.invalid_radius',
  'map_gen.invalid_player_count': 'error.map_gen.invalid_player_count',
  'map_gen.no_valid_starts': 'error.map_gen.no_valid_starts',
};

function el<T extends HTMLElement>(id: string): T {
  const found = document.getElementById(id);
  if (!found) throw new Error(`missing element #${id}`);
  return found as T;
}

function storedLocale(): Locale | undefined {
  try {
    const value = localStorage.getItem(LANG_STORAGE_KEY);
    return isLocale(value) ? value : undefined;
  } catch {
    return undefined;
  }
}

function storeLocale(locale: Locale): void {
  try {
    localStorage.setItem(LANG_STORAGE_KEY, locale);
  } catch {
    // Private mode or blocked storage: the language simply is not remembered.
  }
}

/** Parses the seed field; `undefined` if it is not a u64. */
function parseSeed(text: string): bigint | undefined {
  if (!/^\d+$/.test(text.trim())) return undefined;
  const value = BigInt(text.trim());
  return value <= U64_MAX ? value : undefined;
}

function randomSeed(): bigint {
  const words = new Uint32Array(2);
  crypto.getRandomValues(words);
  return (BigInt(words[0] ?? 0) << 32n) | BigInt(words[1] ?? 0);
}

function clampInt(text: string, min: number, max: number, fallback: number): number {
  const n = Number.parseInt(text, 10);
  return Number.isFinite(n) ? Math.max(min, Math.min(max, n)) : fallback;
}

function readHash(): { seed: string; players: number; radius: number } {
  const params = new URLSearchParams(location.hash.replace(/^#/, ''));
  return {
    seed: params.get('seed') ?? DEFAULTS.seed,
    players: clampInt(
      params.get('players') ?? '',
      LIMITS.minPlayers,
      LIMITS.maxPlayers,
      DEFAULTS.players,
    ),
    radius: clampInt(
      params.get('radius') ?? '',
      LIMITS.minRadius,
      LIMITS.maxRadius,
      DEFAULTS.radius,
    ),
  };
}

function svgIcon(draw: (svg: SVGSVGElement) => void): SVGSVGElement {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('width', '20');
  svg.setAttribute('height', '20');
  svg.setAttribute('viewBox', '0 0 20 20');
  svg.setAttribute('aria-hidden', 'true');
  draw(svg);
  return svg;
}

function shape(
  svg: SVGSVGElement,
  tag: 'polygon' | 'circle' | 'rect' | 'line',
  attrs: Record<string, string>,
): void {
  const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  svg.appendChild(node);
}

const HEX_POINTS = '10,1.5 17.5,5.75 17.5,14.25 10,18.5 2.5,14.25 2.5,5.75';

async function main(): Promise<void> {
  let tr: Translator = createTranslator(storedLocale() ?? pickLocale(navigator.languages));
  let map: MapData | undefined;
  let hovered: Tile | null = null;

  const langSelect = el<HTMLSelectElement>('lang');
  const seedInput = el<HTMLInputElement>('seed');
  const playersInput = el<HTMLInputElement>('players');
  const radiusInput = el<HTMLInputElement>('radius');
  const errorBox = el('error');

  const initial = readHash();
  seedInput.value = initial.seed;
  playersInput.value = String(initial.players);
  radiusInput.value = String(initial.radius);

  const view = new MapViewController(el('map'), new CanvasMapRenderer(), {
    onHover: (tile) => {
      hovered = tile;
      renderInfo();
    },
  });

  function showError(key: MessageKey | undefined): void {
    errorBox.hidden = key === undefined;
    errorBox.textContent = key === undefined ? '' : tr.t(key);
  }

  function renderInfo(): void {
    const box = el('info');
    box.replaceChildren();
    const start =
      hovered && map ? map.starts.find((s) => s.q === hovered?.q && s.r === hovered?.r) : undefined;
    if (!hovered) {
      const p = document.createElement('p');
      p.className = 'muted';
      p.textContent = tr.t('info.hint');
      box.appendChild(p);
      return;
    }
    const title = document.createElement('p');
    title.textContent = tr.t('info.coords', { q: hovered.q, r: hovered.r });
    box.appendChild(title);
    const dl = document.createElement('dl');
    dl.className = 'info';
    const rows: [MessageKey, string][] = [
      ['info.terrain', tr.t(TERRAIN_KEYS[hovered.terrain])],
      ['info.light', tr.t(LIGHT_KEYS[hovered.light])],
      ['info.elevation_label', tr.t('info.elevation', { value: hovered.elevation })],
      [
        'info.deposit',
        hovered.deposit
          ? tr.t('info.deposit_value', {
              kind: tr.t(DEPOSIT_KEYS[hovered.deposit.kind]),
              amount: hovered.deposit.amount,
            })
          : tr.t('info.none'),
      ],
    ];
    for (const [labelKey, value] of rows) {
      const dt = document.createElement('dt');
      dt.textContent = tr.t(labelKey);
      const dd = document.createElement('dd');
      dd.textContent = value;
      dl.append(dt, dd);
    }
    box.appendChild(dl);
    if (start) {
      const p = document.createElement('p');
      p.textContent = tr.t('info.start', { player: start.player + 1 });
      box.appendChild(p);
    }
  }

  function renderLegend(): void {
    const list = el('legend');
    list.replaceChildren();
    const add = (icon: SVGSVGElement, key: MessageKey): void => {
      const li = document.createElement('li');
      li.append(icon, document.createTextNode(tr.t(key)));
      list.appendChild(li);
    };
    const terrainColors: [Terrain, string][] = [
      [Terrain.Plain, '#84868e'],
      [Terrain.Highland, '#a6a094'],
      [Terrain.CraterFloor, '#3a3f4e'],
      [Terrain.CraterRim, '#6c6868'],
      [Terrain.Peak, '#d6d2c8'],
    ];
    for (const [terrain, color] of terrainColors) {
      add(
        svgIcon((s) => shape(s, 'polygon', { points: HEX_POINTS, fill: color })),
        TERRAIN_KEYS[terrain],
      );
    }
    add(
      svgIcon((s) => {
        shape(s, 'polygon', { points: HEX_POINTS, fill: '#84868e' });
        shape(s, 'polygon', {
          points: '10,5 14,7.3 14,12.7 10,15 6,12.7 6,7.3',
          fill: 'none',
          stroke: '#ffe066',
          'stroke-width': '1.6',
        });
      }),
      'light.eternal_light',
    );
    add(
      svgIcon((s) => {
        shape(s, 'polygon', { points: HEX_POINTS, fill: '#3a3f4e' });
        for (const x of [4, 8, 12, 16]) {
          shape(s, 'line', {
            x1: String(x),
            y1: '17',
            x2: String(x + 4),
            y2: '3',
            stroke: '#bed2ff',
            'stroke-opacity': '0.6',
          });
        }
      }),
      'light.permanent_shadow',
    );
    add(
      svgIcon((s) =>
        shape(s, 'polygon', {
          points: '10,3 16,10 10,17 4,10',
          fill: '#74c0fc',
          stroke: '#0b0e16',
        }),
      ),
      'deposit.water_ice',
    );
    add(
      svgIcon((s) =>
        shape(s, 'polygon', {
          points: '10,3.5 16.5,16 3.5,16',
          fill: '#f783ac',
          stroke: '#0b0e16',
        }),
      ),
      'deposit.helium3',
    );
    add(
      svgIcon((s) =>
        shape(s, 'rect', {
          x: '4.5',
          y: '4.5',
          width: '11',
          height: '11',
          fill: '#ffa94d',
          stroke: '#0b0e16',
        }),
      ),
      'deposit.minerals',
    );
    add(
      svgIcon((s) =>
        shape(s, 'circle', {
          cx: '10',
          cy: '10',
          r: '7',
          fill: PLAYER_COLORS[0],
          stroke: '#0b0e16',
          'stroke-width': '1.5',
        }),
      ),
      'legend.start',
    );
  }

  function renderSummary(): void {
    if (!map) return;
    el('summary').textContent = tr.t('map.summary', {
      count: map.tiles.length,
      players: map.starts.length,
    });
    el('hash').textContent = tr.t('map.hash', { hash: map.hash });
  }

  function applyTranslations(): void {
    document.documentElement.lang = tr.locale;
    document.title = tr.t('app.title');
    for (const node of document.querySelectorAll<HTMLElement>('[data-i18n]')) {
      node.textContent = tr.t(node.dataset['i18n'] as MessageKey);
    }
    for (const node of document.querySelectorAll<HTMLElement>('[data-i18n-aria-label]')) {
      node.setAttribute('aria-label', tr.t(node.dataset['i18nAriaLabel'] as MessageKey));
    }
    langSelect.replaceChildren(
      ...LOCALES.map((code) => {
        const option = document.createElement('option');
        option.value = code;
        option.textContent = tr.t(`lang.name.${code}`);
        option.selected = code === tr.locale;
        return option;
      }),
    );
    renderLegend();
    renderInfo();
    renderSummary();
  }

  function generate(): void {
    const seed = parseSeed(seedInput.value);
    if (seed === undefined) {
      showError('error.invalid_seed');
      return;
    }
    const players = clampInt(
      playersInput.value,
      LIMITS.minPlayers,
      LIMITS.maxPlayers,
      DEFAULTS.players,
    );
    const radius = clampInt(radiusInput.value, LIMITS.minRadius, LIMITS.maxRadius, DEFAULTS.radius);
    playersInput.value = String(players);
    radiusInput.value = String(radius);
    try {
      map = generateMap(seed, radius, players);
    } catch (e) {
      if (e instanceof MapGenError) {
        showError(ERROR_KEYS[e.code]);
        return;
      }
      throw e;
    }
    showError(undefined);
    history.replaceState(null, '', `#seed=${seed}&players=${players}&radius=${radius}`);
    view.setMap(map);
    renderSummary();
    renderInfo();
  }

  langSelect.addEventListener('change', () => {
    if (!isLocale(langSelect.value)) return;
    tr = createTranslator(langSelect.value);
    storeLocale(tr.locale);
    applyTranslations();
    showError(undefined);
  });
  el('controls').addEventListener('submit', (e) => {
    e.preventDefault();
    generate();
  });
  el('random').addEventListener('click', () => {
    seedInput.value = randomSeed().toString();
    generate();
  });

  applyTranslations();
  try {
    await loadCore();
  } catch (e) {
    console.error(e);
    showError('error.core_load');
    return;
  }
  generate();
}

void main();
