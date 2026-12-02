import { describe, expect, it } from 'vitest';
import { SOUNDS, outputGain, soundForTurn } from './audio';
import { CHORD_SECONDS, Music, PROGRESSION, TITAN_PROGRESSION, chordAt, musicGain } from './music';
import { DEFAULT_SETTINGS, clampSettings, loadSettings, saveSettings } from './settings';

describe('settings', () => {
  it('clamp and default every field', () => {
    expect(clampSettings({})).toEqual(DEFAULT_SETTINGS);
    expect(clampSettings({ volume: 500, scale: 10, sound: true })).toEqual({
      sound: true,
      music: false,
      volume: 100,
      scale: 80,
      perspective: true,
      grid: true,
      terrainTextures: true,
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
    const custom = {
      sound: true,
      music: true,
      volume: 30,
      scale: 120,
      perspective: false,
      grid: false,
      terrainTextures: false,
    };
    saveSettings(custom, storage);
    expect(loadSettings(storage)).toEqual(custom);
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

describe('music', () => {
  it('is silent when off and very quiet when on', () => {
    expect(musicGain({ music: false, volume: 100 })).toBe(0);
    expect(musicGain({ music: true, volume: 0 })).toBe(0);
    expect(musicGain({ music: true, volume: 100 })).toBeLessThanOrEqual(0.1);
  });

  it('loops a progression of sane chords', () => {
    expect(CHORD_SECONDS).toBeGreaterThan(2);
    for (const chord of PROGRESSION) {
      expect(chord.length).toBeGreaterThanOrEqual(3);
      for (const f of chord) {
        expect(f).toBeGreaterThan(40);
        expect(f).toBeLessThan(800);
      }
    }
    expect(chordAt(0)).toEqual(chordAt(PROGRESSION.length));
    expect(chordAt(-1)).toEqual(chordAt(PROGRESSION.length - 1));
  });

  it('provides a distinct Titan ambient chord variation and tolerates missing AudioContext', () => {
    expect(TITAN_PROGRESSION).not.toEqual(PROGRESSION);
    for (const chord of TITAN_PROGRESSION) {
      expect(chord.length).toBeGreaterThanOrEqual(3);
      for (const f of chord) {
        expect(f).toBeGreaterThan(40);
        expect(f).toBeLessThan(800);
      }
    }
    expect(chordAt(0, 'titan')).toEqual(chordAt(TITAN_PROGRESSION.length, 'titan'));
    expect(chordAt(0, 'titan')).not.toEqual(chordAt(0, 'moon'));
    const music = new Music(DEFAULT_SETTINGS);
    expect(() => music.setLayer('titan')).not.toThrow();
  });
});
