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

describe('plurals', () => {
  it('picks the right ICU branch per locale', () => {
    const en = createTranslator('en');
    expect(en.t('build.turns', { turns: 1 })).toBe('1 turn');
    expect(en.t('build.turns', { turns: 2 })).toBe('2 turns');
    expect(en.t('turn.pending', { count: 0 })).toBe('0 orders queued');
    const it = createTranslator('it');
    expect(it.t('build.turns', { turns: 1 })).toBe('1 turno');
    expect(it.t('build.turns', { turns: 3 })).toBe('3 turni');
    expect(it.t('rival.goals', { count: 1 })).toBe('1 obiettivo su 4');
  });

  it('formats the number inside the branch with the locale', () => {
    expect(createTranslator('en').t('build.turns', { turns: 1200 })).toBe('1,200 turns');
  });
});

describe('pseudo-locale', () => {
  it('accents and expands text but keeps placeholders and plurals working', () => {
    const tr = createTranslator('en', { pseudo: true });
    const text = tr.t('build.turns', { turns: 2 });
    expect(text.startsWith('[') && text.endsWith(']')).toBe(true);
    expect(text).toContain('2');
    expect(text.length).toBeGreaterThan('2 turns'.length);
    expect(tr.t('turn.label', { turn: 7 })).toContain('7');
    expect(tr.t('app.title')).not.toBe('A.D. 2028'.padEnd(20));
  });
});
