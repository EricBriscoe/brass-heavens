import type { GameState } from '../engine/state';
import { live } from '../engine/live';

const MAX_VOICES = 12;
const DRONE_RATE = 8;

/** Pitch for a period: the slowest sphere is A2; ratios of periods are just intervals. Above 3 kHz fold down. */
export function pitchFor(p: number, slowest: number): number {
  let f = 110 * (slowest / p);
  while (f > 3000) f /= 2;
  return f;
}

class Music {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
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
      const comp = this.ctx.createDynamicsCompressor();
      comp.threshold.value = -18;
      comp.ratio.value = 8;
      this.master = this.ctx.createGain();
      this.master.connect(comp).connect(this.ctx.destination);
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
    const g = ctx.createGain();
    g.gain.setValueAtTime(0, when);
    g.gain.linearRampToValueAtTime(gain, when + 0.005);
    g.gain.exponentialRampToValueAtTime(0.0001, when + decay);
    g.connect(this.master!);
    const partials: [number, number][] = [[1, 1], [2.76, 0.28], [5.4, 0.1]];
    let ended = false;
    for (const [m, a] of partials) {
      const o = ctx.createOscillator();
      const pg = ctx.createGain();
      pg.gain.value = a;
      o.frequency.value = f * m;
      o.connect(pg).connect(g);
      o.start(when);
      o.stop(when + decay + 0.05);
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
        osc.connect(gain).connect(this.master!);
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
      let n = 0;
      for (const x of all) {
        if (want.has(x.key) || b % x.p !== 0) continue;
        n++;
        this.bell(pitchFor(x.p, slowest), when, 0.16, 1.2);
      }
      for (const h of lv.halls) if (h.c.fullL !== Infinity && b % h.c.fullL === 0 && h.c.n > 1 && n > 1) this.bell(pitchFor(slowest, slowest) / 2, when, 0.22, 2.4);
    }
  }
}

export const music = new Music();
