#!/usr/bin/env node
// Fails if any locale differs from locales/en.json (the source of truth) in its keys or in the
// `{placeholder}` names of any message. See AGENTS.md §4.2.
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = join(dirname(fileURLToPath(import.meta.url)), '..', 'locales');
const load = (file) => JSON.parse(readFileSync(join(dir, file), 'utf8'));
const placeholders = (s) => [...new Set([...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))].sort();

const source = load('en.json');
const errors = [];

for (const [key, value] of Object.entries(source)) {
  if (typeof value !== 'string') errors.push(`en.json: "${key}" is not a string`);
}

const files = readdirSync(dir).filter((f) => f.endsWith('.json') && f !== 'en.json');
for (const file of files) {
  const other = load(file);
  for (const key of Object.keys(source)) {
    if (!(key in other)) errors.push(`${file}: missing key "${key}"`);
  }
  for (const key of Object.keys(other)) {
    if (!(key in source)) errors.push(`${file}: extra key "${key}" (not in en.json)`);
  }
  for (const [key, value] of Object.entries(other)) {
    if (typeof value !== 'string') {
      errors.push(`${file}: "${key}" is not a string`);
      continue;
    }
    const want = placeholders(String(source[key] ?? ''));
    const have = placeholders(value);
    if (key in source && want.join() !== have.join()) {
      errors.push(`${file}: "${key}" placeholders {${have}} differ from en.json {${want}}`);
    }
  }
}

if (errors.length > 0) {
  console.error(errors.join('\n'));
  process.exit(1);
}
console.log(`ok: ${files.length + 1} locales, ${Object.keys(source).length} keys, placeholders match`);
