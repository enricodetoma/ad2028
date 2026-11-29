#!/usr/bin/env node
// Fails if any locale differs from locales/en.json (the source of truth) in its keys or in the
// `{placeholder}` names of any message. See AGENTS.md §4.2.
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = join(dirname(fileURLToPath(import.meta.url)), '..', 'locales');
const load = (file) => JSON.parse(readFileSync(join(dir, file), 'utf8'));
const PLURAL = /\{(\w+),\s*plural,\s*((?:\w+\s*\{[^{}]*\}\s*)+)\}/g;
// Placeholder names of a message: simple `{name}` and the variable of every plural block.
const placeholders = (s) => {
  const names = new Set();
  for (const m of s.matchAll(PLURAL)) names.add(m[1]);
  const rest = s.replace(PLURAL, '');
  for (const m of rest.matchAll(/\{(\w+)\}/g)) names.add(m[1]);
  return [...names].sort();
};
// Plural categories each plural block provides; `other` is mandatory, and the categories a locale
// needs for whole numbers (Intl.PluralRules) must be present.
const pluralErrors = (file, locale, key, s) => {
  const errs = [];
  const needed = new Set(
    Array.from({ length: 200 }, (_, n) => new Intl.PluralRules(locale).select(n)),
  );
  for (const m of s.matchAll(PLURAL)) {
    const cats = new Set([...m[2].matchAll(/(\w+)\s*\{/g)].map((b) => b[1]));
    if (!cats.has('other')) errs.push(`${file}: "${key}" plural block lacks "other"`);
    for (const c of needed) {
      if (!cats.has(c)) errs.push(`${file}: "${key}" plural block lacks category "${c}" for ${locale}`);
    }
  }
  return errs;
};

const source = load('en.json');
const errors = [];

for (const [key, value] of Object.entries(source)) {
  if (typeof value !== 'string') errors.push(`en.json: "${key}" is not a string`);
  else errors.push(...pluralErrors('en.json', 'en', key, value));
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
    errors.push(...pluralErrors(file, file.replace('.json', ''), key, value));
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
