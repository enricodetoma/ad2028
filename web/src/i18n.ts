/**
 * Minimal i18n: flat `domain.thing.aspect` keys, `{name}` placeholders, `Intl` for numbers.
 * `locales/en.json` is the source of truth and defines the key type; the other locales must
 * have exactly the same keys and placeholders (`npm run check:locales`, wired into CI).
 * Plural forms are not needed yet; add ICU plural support when the first string requires it.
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

export function createTranslator(locale: Locale): Translator {
  const messages: Record<string, string> = MESSAGES[locale];
  const fallback: Record<string, string> = MESSAGES[DEFAULT_LOCALE];
  const format = new Intl.NumberFormat(locale);
  return {
    locale,
    t(key, params) {
      const template = messages[key] ?? fallback[key] ?? key;
      if (params === undefined) return template;
      return template.replace(/\{(\w+)\}/g, (whole, name: string) => {
        const value = params[name];
        if (value === undefined) return whole;
        return typeof value === 'number' ? format.format(value) : value;
      });
    },
    number: (value) => format.format(value),
  };
}
