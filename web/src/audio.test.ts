import { describe, expect, it } from 'vitest';
import { SOUNDS, outputGain, soundForTurn } from './audio';
import { DEFAULT_SETTINGS, clampSettings, loadSettings, saveSettings } from './settings';

describe('settings', () => {
  it('clamp and default every field', () => {
    expect(clampSettings({})).toEqual(DEFAULT_SETTINGS);
    expect(clampSettings({ volume: 500, scale: 10, sound: true })).toEqual({
      sound: true,
      volume: 100,
      scale: 80,
    });
    expect(clampSettings({ volume: Number.NaN, sound: 'yes' as unknown as boolean }).sound).toBe(
      false,
    );
  });

  it('round-trip through storage and survive missing or corrupt storage', () => {
    const mem = new Map<string, string>();
    const storage = {
      getItem: (k: string) => mem.get(k) ?? null,
      setItem: (k: string, v: string) => void mem.set(k, v),
    };
    saveSettings({ sound: true, volume: 30, scale: 120 }, storage);
    expect(loadSettings(storage)).toEqual({ sound: true, volume: 30, scale: 120 });
    mem.set('ad2028.settings', '{not json');
    expect(loadSettings(storage)).toEqual(DEFAULT_SETTINGS);
    expect(
      loadSettings({
        getItem: () => {
          throw new Error('blocked');
        },
      }),
    ).toEqual(DEFAULT_SETTINGS);
    expect(() =>
      saveSettings(DEFAULT_SETTINGS, {
        setItem: () => {
          throw new Error('blocked');
        },
      }),
    ).not.toThrow();
  });
});

describe('audio', () => {
  it('is silent when off and capped when on', () => {
    expect(outputGain({ sound: false, volume: 100 })).toBe(0);
    expect(outputGain({ sound: true, volume: 0 })).toBe(0);
    expect(outputGain({ sound: true, volume: 100 })).toBeLessThanOrEqual(0.25);
  });

  it('defines every sound with sane notes', () => {
    for (const notes of Object.values(SOUNDS)) {
      expect(notes.length).toBeGreaterThan(0);
      for (const n of notes) {
        expect(n.freq).toBeGreaterThan(50);
        expect(n.freq).toBeLessThan(4000);
        expect(n.dur).toBeGreaterThan(0);
        expect(n.dur).toBeLessThan(1);
      }
    }
  });

  it('picks the sound that matches the strongest event of the turn', () => {
    expect(soundForTurn(['goal_completed', 'life_support_shortage'], ['good', 'bad'])).toBe('goal');
    expect(soundForTurn(['life_support_shortage'], ['bad'])).toBe('bad');
    expect(soundForTurn(['climate_eased'], ['good'])).toBe('good');
    expect(soundForTurn(['construction_started'], ['info'])).toBe('turn');
  });
});
