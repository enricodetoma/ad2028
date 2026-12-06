/**
 * Sound effects synthesised with the Web Audio API (no audio assets, so nothing to license).
 * Audio starts only after a user gesture, honours the settings, and never carries information that is
 * not also shown on screen (the event log and banners always say the same thing in text).
 */
import type { Settings } from './settings';

export type SoundName = 'click' | 'build' | 'turn' | 'good' | 'bad' | 'goal' | 'ping';

interface Note {
  /** Hz */
  freq: number;
  /** seconds from the start of the sound */
  at: number;
  /** seconds */
  dur: number;
  type?: OscillatorType;
  gain?: number;
}

export const SOUNDS: Record<SoundName, readonly Note[]> = {
  click: [{ freq: 660, at: 0, dur: 0.05, type: 'square', gain: 0.4 }],
  build: [
    { freq: 220, at: 0, dur: 0.08, type: 'triangle' },
    { freq: 330, at: 0.07, dur: 0.12, type: 'triangle' },
  ],
  turn: [
    { freq: 392, at: 0, dur: 0.1, type: 'sine' },
    { freq: 523, at: 0.09, dur: 0.16, type: 'sine' },
  ],
  good: [
    { freq: 523, at: 0, dur: 0.1, type: 'sine' },
    { freq: 659, at: 0.1, dur: 0.1, type: 'sine' },
    { freq: 784, at: 0.2, dur: 0.18, type: 'sine' },
  ],
  bad: [
    { freq: 196, at: 0, dur: 0.18, type: 'sawtooth', gain: 0.5 },
    { freq: 147, at: 0.16, dur: 0.24, type: 'sawtooth', gain: 0.5 },
  ],
  goal: [
    { freq: 523, at: 0, dur: 0.12, type: 'triangle' },
    { freq: 659, at: 0.12, dur: 0.12, type: 'triangle' },
    { freq: 784, at: 0.24, dur: 0.12, type: 'triangle' },
    { freq: 1047, at: 0.36, dur: 0.3, type: 'triangle' },
  ],
  ping: [{ freq: 880, at: 0, dur: 0.12, type: 'sine', gain: 0.6 }],
};

/** Output gain (0..1) for a settings volume; sounds are quiet by design (a 0.25 ceiling). */
export function outputGain(s: Pick<Settings, 'sound' | 'volume'>): number {
  return s.sound ? (s.volume / 100) * 0.25 : 0;
}

export class Sfx {
  private ctx: AudioContext | undefined;

  constructor(private settings: Settings) {}

  update(settings: Settings): void {
    this.settings = settings;
  }

  /** Plays a sound if sound is on. Creating the context here (inside a click handler) satisfies autoplay rules. */
  play(name: SoundName): void {
    const master = outputGain(this.settings);
    if (master === 0 || typeof AudioContext === 'undefined') return;
    try {
      this.ctx ??= new AudioContext();
      const ctx = this.ctx;
      if (ctx.state === 'suspended') void ctx.resume();
      const t0 = ctx.currentTime;
      for (const n of SOUNDS[name]) {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.type = n.type ?? 'sine';
        osc.frequency.value = n.freq;
        const peak = master * (n.gain ?? 1);
        gain.gain.setValueAtTime(0.0001, t0 + n.at);
        gain.gain.exponentialRampToValueAtTime(Math.max(0.0002, peak), t0 + n.at + 0.01);
        gain.gain.exponentialRampToValueAtTime(0.0001, t0 + n.at + n.dur);
        osc.connect(gain).connect(ctx.destination);
        osc.start(t0 + n.at);
        osc.stop(t0 + n.at + n.dur + 0.02);
      }
    } catch {
      // Audio is optional: a browser without Web Audio simply stays silent.
    }
  }
}

/** Which sound summarises a turn's events (the text log says the same in words). */
export function soundForTurn(
  types: readonly string[],
  severities: readonly ('bad' | 'good' | 'info')[],
): SoundName {
  if (
    types.includes('goal_completed') ||
    types.includes('phase1_completed') ||
    types.includes('martian_pioneer') ||
    types.includes('mars_goal_completed') ||
    types.includes('phase2_completed') ||
    types.includes('mars_campaign_won') ||
    types.includes('titan_goal_completed') ||
    types.includes('phase3_completed') ||
    types.includes('saturnian_pioneer') ||
    types.includes('titan_campaign_won') ||
    types.includes('asi_crisis_won') ||
    types.includes('asi_base_purged')
  ) {
    return 'goal';
  }
  if (severities.includes('bad')) return 'bad';
  if (severities.includes('good')) return 'good';
  return 'turn';
}
