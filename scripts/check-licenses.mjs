#!/usr/bin/env node
// Fails if a *production* npm dependency (web/ or server/) has a license outside the allow-list.
// Dev tools are not shipped, so they are not checked here. Run after `npm ci`.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const ALLOWED = new Set(['MIT', 'ISC', 'BSD-2-Clause', 'BSD-3-Clause', 'Apache-2.0', '0BSD', 'BlueOak-1.0.0', 'Unlicense']);
let bad = 0;
for (const pkg of ['web', 'server']) {
  const lock = JSON.parse(readFileSync(join(root, pkg, 'package-lock.json'), 'utf8'));
  const prod = Object.entries(lock.packages ?? {}).filter(([name, p]) => name !== '' && !p.dev && !p.devOptional);
  for (const [name, p] of prod) {
    const license = String(p.license ?? 'UNKNOWN');
    const ok = license.split(/\s+(?:OR|AND)\s+|[()]/).map((s) => s.trim()).filter(Boolean).some((l) => ALLOWED.has(l));
    if (!ok) {
      bad++;
      console.error(`${pkg}: ${name} has license "${license}"`);
    }
  }
  console.log(`${pkg}: ${prod.length} production packages checked`);
}
process.exit(bad === 0 ? 0 : 1);
