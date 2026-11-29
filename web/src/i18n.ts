/**
 * Minimal i18n: flat `domain.thing.aspect` keys, `{name}` placeholders, `Intl` for numbers.
 * `locales/en.json` is the source of truth and defines the key type; the other locales must
 * have exactly the same keys and placeholders (`npm run check:locales`, wired into CI).
 * Plurals use the ICU subset `{count, plural, one {# turn} other {# turns}}` (`#` is the formatted
 * number), resolved with `Intl.PluralRules`; every locale must provide the categories it needs.
 */
import en from '../../locales/en.json';
import it from '../../locales/it.json';

export type MessageKey = keyof typeof en;

export const MESSAGES = { en, it } as const;
export type Locale = keyof typeof MESSAGES;

/** Adding a language: add `locales/<code>.json`, import it above, list it here and in `MESSAGES`. */
export const LOCALES: readonly Locale[] = ['en', 'it'];

export const DEFAULT_LOCALE: Locale = 'en';

export function isLocale(value: unknown): value is Locale {
  return typeof value === 'string' && (LOCALES as readonly string[]).includes(value);
}

/** Best supported locale for a list of BCP 47 tags (e.g. `navigator.languages`). */
export function pickLocale(preferred: readonly string[]): Locale {
  for (const tag of preferred) {
    const base = tag.toLowerCase().split('-')[0];
    if (isLocale(base)) return base;
  }
  return DEFAULT_LOCALE;
}

export type Params = Record<string, string | number>;

export interface Translator {
  readonly locale: Locale;
  t(key: MessageKey, params?: Params): string;
  /** Locale-aware integer/decimal formatting. */
  number(value: number): string;
}

const PLURAL = /\{(\w+),\s*plural,\s*((?:\w+\s*\{[^{}]*\}\s*)+)\}/g;
const BRANCH = /(\w+)\s*\{([^{}]*)\}/g;

/** Resolves `{n, plural, ...}` blocks and then simple `{name}` placeholders. */
export function formatMessage(
  template: string,
  params: Params | undefined,
  locale: Locale,
  format: Intl.NumberFormat,
): string {
  if (params === undefined) return template;
  const rules = new Intl.PluralRules(locale);
  const withPlurals = template.replace(PLURAL, (whole, name: string, branches: string) => {
    const value = params[name];
    if (typeof value !== 'number') return whole;
    const table = new Map<string, string>();
    for (const m of branches.matchAll(BRANCH)) table.set(m[1] ?? '', m[2] ?? '');
    const exact = table.get(`=${value}`);
    const chosen = exact ?? table.get(rules.select(value)) ?? table.get('other') ?? '';
    return chosen.replace(/#/g, format.format(value));
  });
  return withPlurals.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const value = params[name];
    if (value === undefined) return whole;
    return typeof value === 'number' ? format.format(value) : value;
  });
}

/** Accents every letter and pads ~40 % so overflow and hardcoded text stand out (`?pseudo=1`). */
export function pseudoize(text: string): string {
  const map: Record<string, string> = {
    a: 'à',
    e: 'é',
    i: 'î',
    o: 'ö',
    u: 'û',
    A: 'Å',
    E: 'É',
    I: 'Î',
    O: 'Ö',
    U: 'Û',
    c: 'ç',
    n: 'ñ',
    y: 'ý',
  };
  // Keep `{placeholders}` and ICU plural syntax intact: only transform text outside braces.
  let depth = 0;
  let out = '';
  for (const ch of text) {
    if (ch === '{') depth++;
    if (depth === 0) out += map[ch] ?? ch;
    else out += ch;
    if (ch === '}') depth = Math.max(0, depth - 1);
  }
  const pad = '~'.repeat(Math.ceil(text.replace(/\{[^}]*\}/g, '').length * 0.4));
  return `[${out}${pad}]`;
}

export function createTranslator(locale: Locale, options: { pseudo?: boolean } = {}): Translator {
  const messages: Record<string, string> = MESSAGES[locale];
  const fallback: Record<string, string> = MESSAGES[DEFAULT_LOCALE];
  const format = new Intl.NumberFormat(locale);
  return {
    locale,
    t(key, params) {
      const template = messages[key] ?? fallback[key] ?? key;
      const text = formatMessage(template, params, locale, format);
      return options.pseudo ? pseudoize(text) : text;
    },
    number: (value) => format.format(value),
  };
}
