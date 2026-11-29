import { describe, expect, it } from 'vitest';
import { createTranslator, pickLocale } from './i18n';

describe('i18n', () => {
  it('picks the first supported language and falls back to English', () => {
    expect(pickLocale(['it-IT', 'en'])).toBe('it');
    expect(pickLocale(['fr', 'de'])).toBe('en');
    expect(pickLocale([])).toBe('en');
  });

  it('interpolates placeholders and formats numbers with the locale', () => {
    const en = createTranslator('en');
    const it = createTranslator('it');
    expect(en.t('info.elevation', { value: 12345 })).toBe('12,345 m');
    expect(it.t('info.elevation', { value: 12345 })).toBe('12.345 m');
  });

  it('keeps unknown placeholders visible instead of dropping them', () => {
    expect(createTranslator('en').t('info.elevation', { other: 1 })).toBe('{value} m');
  });
});
