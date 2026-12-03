#!/usr/bin/env node
// Fails if the production bundle exceeds its size budget (gzip). The lazily loaded Three.js chunk is
// budgeted separately: the surface view must never pay for it. Run after `npm run build` in web/.
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

const dist = join(dirname(fileURLToPath(import.meta.url)), '..', 'web', 'dist');
const assets = join(dist, 'assets');

const BUDGETS = {
  // Everything a first visit downloads before the game is playable (HTML, CSS, JS, worker, WASM).
  initialGzipKiB: 310,
  // The WebAssembly engine alone.
  wasmGzipKiB: 220,
  // The lazily loaded Three.js orbit view.
  orbitGzipKiB: 160,
  marsTerrainGzipKiB: 25,
  titanTerrainGzipKiB: 25,
  odysseyIconsGzipKiB: 36,
  interstellarIconsGzipKiB: 32,
  // Any single initial JS chunk.
  jsChunkGzipKiB: 60,
};

const gz = (file) => gzipSync(readFileSync(file)).length / 1024;
const files = readdirSync(assets).filter((f) => !f.endsWith('.map'));
const sizes = Object.fromEntries(files.map((f) => [f, gz(join(assets, f))]));
const isOrbit = (f) =>
  f.startsWith('orbit-view') || f.startsWith('mars-globe') || f.startsWith('titan-globe');
const isMarsTerrain = (f) => f.startsWith('mars-terrain');
const isTitanTerrain = (f) => f.startsWith('titan-terrain');
const isOdysseyIcons = (f) => f.startsWith('odyssey-icons');
const isInterstellarIcons = (f) => f.startsWith('interstellar-icons');
const isOptIn = (f) =>
  isOrbit(f) ||
  f.startsWith('lunar-terrain') ||
  isMarsTerrain(f) ||
  isTitanTerrain(f) ||
  isOdysseyIcons(f) ||
  isInterstellarIcons(f);
const initial = files.filter((f) => !isOptIn(f));
const initialTotal = initial.reduce((n, f) => n + (sizes[f] ?? 0), 0) + gz(join(dist, 'index.html'));
const wasm = files.filter((f) => f.endsWith('.wasm')).reduce((n, f) => n + (sizes[f] ?? 0), 0);
const orbit = files.filter(isOrbit).reduce((n, f) => n + (sizes[f] ?? 0), 0);
const marsTerrain = files.filter(isMarsTerrain).reduce((n, f) => n + (sizes[f] ?? 0), 0);
const titanTerrain = files.filter(isTitanTerrain).reduce((n, f) => n + (sizes[f] ?? 0), 0);
const odysseyIcons = files.filter(isOdysseyIcons).reduce((n, f) => n + (sizes[f] ?? 0), 0);
const interstellarIcons = files.filter(isInterstellarIcons).reduce((n, f) => n + (sizes[f] ?? 0), 0);
const biggestJs = Math.max(0, ...initial.filter((f) => f.endsWith('.js')).map((f) => sizes[f] ?? 0));

const rows = [
  ['initial download', initialTotal, BUDGETS.initialGzipKiB],
  ['wasm engine', wasm, BUDGETS.wasmGzipKiB],
  ['orbit view (lazy)', orbit, BUDGETS.orbitGzipKiB],
  ['Mars terrain (lazy)', marsTerrain, BUDGETS.marsTerrainGzipKiB],
  ['Titan terrain (lazy)', titanTerrain, BUDGETS.titanTerrainGzipKiB],
  ['Ceres and Europa illustrations (on demand)', odysseyIcons, BUDGETS.odysseyIconsGzipKiB],
  ['Enceladus and Pluto illustrations (on demand)', interstellarIcons, BUDGETS.interstellarIconsGzipKiB],
  ['largest initial js chunk', biggestJs, BUDGETS.jsChunkGzipKiB],
];
let failed = false;
for (const [name, size, budget] of rows) {
  const ok = size <= budget;
  failed ||= !ok;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}: ${size.toFixed(1)} KiB gzip (budget ${budget})`);
}
process.exit(failed ? 1 : 0);
