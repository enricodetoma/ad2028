/**
 * Generative ambient music made for this project: slow pad chords synthesised with the Web Audio API
 * (no recordings, nothing to license). It is off by default, starts only after a user gesture, follows
 * the volume setting and never carries information the screen does not also show.
 */
import type { Settings } from './settings';

/** Chord progression in Hz (a slow, open, slightly eerie loop). */
export const PROGRESSION: readonly (readonly number[])[] = [
  [110.0, 164.81, 220.0, 329.63], // A2 E3 A3 E4
  [87.31, 130.81, 174.61, 261.63], // F2 C3 F3 C4
  [98.0, 146.83, 196.0, 293.66], // G2 D3 G3 D4
  [82.41, 123.47, 164.81, 246.94], // E2 B2 E3 B3
];

/** Seconds per chord. */
export const CHORD_SECONDS = 8;

/** Master gain (0..1) of the music for a settings volume; kept very quiet. */
export function musicGain(s: Pick<Settings, 'music' | 'volume'>): number {
  return s.music ? (s.volume / 100) * 0.09 : 0;
}

/** The chord to play at a given step (the progression loops). */
export function chordAt(step: number): readonly number[] {
  return PROGRESSION[((step % PROGRESSION.length) + PROGRESSION.length) % PROGRESSION.length] ?? [];
}

export class Music {
  private ctx: AudioContext | undefined;
  private master: GainNode | undefined;
  private timer: ReturnType<typeof setInterval> | undefined;
  private step = 0;

  constructor(private settings: Settings) {}

  /** Applies new settings: starts, stops or re-levels the music. Call from a user gesture to start. */
  update(settings: Settings): void {
    this.settings = settings;
    const gain = musicGain(settings);
    if (gain === 0) {
      this.stop();
      return;
    }
    if (this.master) this.master.gain.value = gain;
    if (!this.timer) this.start();
  }

  private start(): void {
    if (typeof AudioContext === 'undefined') return;
    try {
      this.ctx ??= new AudioContext();
      const ctx = this.ctx;
      if (ctx.state === 'suspended') void ctx.resume();
      if (!this.master) {
        const filter = ctx.createBiquadFilter();
        filter.type = 'lowpass';
        filter.frequency.value = 900;
        this.master = ctx.createGain();
        this.master.gain.value = musicGain(this.settings);
        this.master.connect(filter).connect(ctx.destination);
      }
      this.playChord();
      this.timer = setInterval(() => this.playChord(), CHORD_SECONDS * 1000);
    } catch {
      // Music is optional: a browser without Web Audio simply stays silent.
    }
  }

  private playChord(): void {
    const ctx = this.ctx;
    const master = this.master;
    if (!ctx || !master) return;
    const t0 = ctx.currentTime;
    for (const [i, freq] of chordAt(this.step++).entries()) {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = i % 2 === 0 ? 'sine' : 'triangle';
      osc.frequency.value = freq;
      osc.detune.value = (i - 1.5) * 4;
      gain.gain.setValueAtTime(0.0001, t0);
      gain.gain.linearRampToValueAtTime(0.25, t0 + CHORD_SECONDS * 0.4);
      gain.gain.linearRampToValueAtTime(0.0001, t0 + CHORD_SECONDS * 1.1);
      osc.connect(gain).connect(master);
      osc.start(t0);
      osc.stop(t0 + CHORD_SECONDS * 1.15);
    }
  }

  stop(): void {
    clearInterval(this.timer);
    this.timer = undefined;
    if (this.master) this.master.gain.value = 0;
  }
}
