import type { GameState } from '../engine/state';
import { live } from '../engine/live';

const MAX_VOICES = 12;
const DRONE_RATE = 8;

const BASE_HZ = 220; // A3: low enough to be warm, high enough for laptop and phone speakers
const TOP_HZ = BASE_HZ * 8;

/** Pitch for a period: the slowest sphere is A3; ratios of periods are just intervals, folded into three octaves. */
export function pitchFor(p: number, slowest: number): number {
  let f = BASE_HZ * (slowest / p);
  while (f >= TOP_HZ) f /= 2;
  return f;
}

/** The Grand Conjunction rings an octave below the slowest sphere. */
export function gcPitch(slowest: number): number {
  return pitchFor(slowest, slowest) / 2;
}

/**
 * Overtones of a chime as [multiple of the note, loudness, decay as a share of the note's].
 * Whole-number multiples (a plucked, music-box-like brass tone) so the overtones of a chord of just
 * intervals coincide rather than beat; the upper ones fade first, leaving a pure tone.
 */
export const BELL_PARTIALS: readonly [number, number, number][] = [
  [1, 1, 1],
  [2, 0.32, 0.55],
  [3, 0.12, 0.32],
  [4, 0.05, 0.2],
];

/** A short, dark room for the bells to ring in (generated, so nothing is downloaded). */
function roomImpulse(ctx: BaseAudioContext, seconds = 2.2, decay = 0.55): AudioBuffer {
  const n = Math.floor(ctx.sampleRate * seconds);
  const buf = ctx.createBuffer(2, n, ctx.sampleRate);
  let seed = 1;
  for (let ch = 0; ch < 2; ch++) {
    const d = buf.getChannelData(ch);
    let lp = 0;
    for (let i = 0; i < n; i++) {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      const noise = seed / 2 ** 31 - 1;
      const t = i / ctx.sampleRate;
      const k = 0.35 + 0.5 * Math.min(1, t / seconds); // darker as it fades
      lp += (1 - k) * (noise - lp);
      d[i] = lp * Math.exp(-t / decay);
    }
  }
  return buf;
}

class Music {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  /** Every voice connects here: tone filter, dry + room, gentle compressor, volume. */
  private bus: GainNode | null = null;
  private voices = 0;
  private drones = new Map<string, { osc: OscillatorNode; gain: GainNode }>();
  private volume = 0.6;
  private muted = true;

  get ready(): boolean {
    return !!this.ctx;
  }

  /** Must be called from a user gesture. */
  enable(): void {
    if (!this.ctx) {
      const AC = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      if (!AC) return;
      this.ctx = new AC();
      const ctx = this.ctx;
      const comp = ctx.createDynamicsCompressor();
      comp.threshold.value = -14;
      comp.knee.value = 10;
      comp.ratio.value = 3;
      comp.attack.value = 0.005;
      comp.release.value = 0.25;
      const tone = ctx.createBiquadFilter();
      tone.type = 'lowpass';
      tone.frequency.value = 5200;
      tone.Q.value = 0.5;
      const room = ctx.createConvolver();
      room.buffer = roomImpulse(ctx);
      const wet = ctx.createGain();
      wet.gain.value = 0.3;
      this.bus = ctx.createGain();
      this.master = ctx.createGain();
      this.bus.connect(tone);
      tone.connect(comp);
      tone.connect(room).connect(wet).connect(comp);
      comp.connect(this.master).connect(ctx.destination);
    }
    void this.ctx.resume();
    this.apply();
  }

  set(volume: number, muted: boolean): void {
    this.volume = volume;
    this.muted = muted;
    this.apply();
  }

  private apply(): void {
    if (this.master && this.ctx) this.master.gain.setTargetAtTime(this.muted ? 0 : this.volume * 0.5, this.ctx.currentTime, 0.05);
  }

  private bell(f: number, when: number, gain: number, decay: number): void {
    const ctx = this.ctx!;
    if (this.voices >= MAX_VOICES) return;
    this.voices++;
    let ended = false;
    for (const [m, a, share] of BELL_PARTIALS) {
      if (f * m > 9000) break;
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      const d = decay * share;
      o.frequency.value = f * m;
      // A soft strike (8 ms) instead of a click, then each overtone fades on its own clock.
      g.gain.setValueAtTime(0, when);
      g.gain.linearRampToValueAtTime(gain * a, when + 0.008);
      g.gain.exponentialRampToValueAtTime(0.0001, when + d);
      o.connect(g).connect(this.bus!);
      o.start(when);
      o.stop(when + d + 0.05);
      if (m === 1)
        o.onended = () => {
          if (!ended) {
            ended = true;
            this.voices--;
          }
        };
    }
  }

  /** Called every frame with the beats that just passed. */
  frame(s: GameState, b0: number, b1: number, dt: number, tempo: number): void {
    if (!this.ctx || this.muted || this.ctx.state !== 'running') return;
    const lv = live(s);
    const all = lv.halls.flatMap((h) => h.c.periods.map((p, i) => ({ key: `${h.hall}:${h.idx[i]}`, p })));
    if (!all.length) return;
    const slowest = Math.max(...all.map((x) => x.p));
    const now = this.ctx.currentTime;
    const want = new Set<string>();
    for (const x of all) if (tempo / x.p > DRONE_RATE) want.add(x.key);
    // Drones for fast spheres.
    for (const x of all) {
      if (!want.has(x.key)) continue;
      let d = this.drones.get(x.key);
      if (!d) {
        const osc = this.ctx.createOscillator();
        const gain = this.ctx.createGain();
        osc.type = 'sine';
        gain.gain.value = 0;
        osc.connect(gain).connect(this.bus!);
        osc.start();
        d = { osc, gain };
        this.drones.set(x.key, d);
      }
      d.osc.frequency.setTargetAtTime(pitchFor(x.p, slowest), now, 0.1);
      d.gain.gain.setTargetAtTime(0.05 / Math.sqrt(want.size), now, 0.4);
    }
    for (const [k, d] of this.drones) {
      if (want.has(k)) continue;
      d.gain.gain.setTargetAtTime(0, now, 0.3);
      d.osc.stop(now + 1.5);
      this.drones.delete(k);
    }
    // Bells for slow spheres.
    const beats = b1 - b0;
    if (beats <= 0 || beats > 48) return;
    for (let b = b0 + 1; b <= b1; b++) {
      const when = now + 0.04 + ((b - b0 - 1) / beats) * Math.min(dt, 0.1);
      const ring = all.filter((x) => !want.has(x.key) && b % x.p === 0);
      // Chimes that sound together share the loudness of one, so a full chord is a chord, not a crash.
      const each = 0.2 / Math.sqrt(Math.max(1, ring.length));
      for (const x of ring) this.bell(pitchFor(x.p, slowest), when, each, 1.6);
      for (const h of lv.halls) if (h.c.fullL !== Infinity && b % h.c.fullL === 0 && h.c.n > 1 && ring.length > 1) this.bell(gcPitch(slowest), when, 0.2, 3);
    }
  }
}

export const music = new Music();
