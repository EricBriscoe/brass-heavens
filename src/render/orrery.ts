import type { GameState } from '../engine/state';
import { live } from '../engine/live';
import { tempo, cometsOn, cometWindowSec } from '../engine/derived';
import { SPHERES } from '../engine/content/spheres';
import { HALLS } from '../engine/content/halls';
import { C, FONT_GLYPH, fitCanvas } from './theme';
import { drawRosette, type RosetteSpec } from './rosette';

export interface Layout { cx: number; cy: number; R: number; radii: number[]; order: number[] }

export class OrreryRenderer {
  private ctx: CanvasRenderingContext2D;
  private rosette: HTMLCanvasElement = document.createElement('canvas');
  private rosetteKey = '';
  private syzygyAt = -1;
  layout: Layout | null = null;

  constructor(private canvas: HTMLCanvasElement) {
    this.ctx = canvas.getContext('2d')!;
  }

  syzygy(now: number): void {
    this.syzygyAt = now;
  }

  draw(s: GameState, hall: number, now: number, reduced: boolean): void {
    const { w, h, dpr } = fitCanvas(this.canvas);
    const ctx = this.ctx;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.46;

    // Sky.
    const g = ctx.createRadialGradient(cx, cy, R * 0.1, cx, cy, Math.max(w, h) * 0.75);
    g.addColorStop(0, '#16223c');
    g.addColorStop(1, C.night);
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);
    for (let k = 0; k < s.stars.length; k++) {
      const st = s.stars[k];
      const tw = reduced ? 0.8 : 0.55 + 0.45 * Math.sin(now / 900 + k * 1.7);
      ctx.globalAlpha = Math.min(1, st.mag) * tw;
      ctx.fillStyle = C.light;
      const r = (0.6 + st.mag * 0.9) * dpr;
      ctx.beginPath();
      ctx.arc(st.x * w, st.y * h, r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.globalAlpha = 1;

    // Limb with engraved ticks.
    ctx.strokeStyle = C.brassDim;
    ctx.lineWidth = dpr;
    ctx.beginPath();
    ctx.arc(cx, cy, R * 1.02, 0, Math.PI * 2);
    ctx.stroke();
    for (let k = 0; k < 72; k++) {
      const a = (k / 72) * Math.PI * 2;
      const len = k % 6 === 0 ? 10 : 4;
      ctx.beginPath();
      ctx.moveTo(cx + Math.cos(a) * R * 1.02, cy + Math.sin(a) * R * 1.02);
      ctx.lineTo(cx + Math.cos(a) * (R * 1.02 + len * dpr), cy + Math.sin(a) * (R * 1.02 + len * dpr));
      ctx.stroke();
    }

    const hl = live(s).halls.find((x) => x.hall === hall);
    const t = tempo(s);
    const tint = HALLS[hall].tint;

    if (!hl) {
      this.layout = null;
      this.drawSun(cx, cy, R, dpr, tint);
      return;
    }
    const c = hl.c;
    const order = c.periods.map((p, i) => [p, i] as const).sort((a, b) => a[0] - b[0]).map((x) => x[1]);
    const radii: number[] = Array(c.n).fill(0);
    order.forEach((i, k) => (radii[i] = R * (0.26 + (0.72 * (k + 0.5)) / c.n)));
    this.layout = { cx, cy, R, radii, order };

    // Rosette (cached per tuning and size).
    const key = `${hall}|${c.periods.join(',')}|${c.pairs.map((p) => p.i + '-' + p.j).join(',')}|${w}x${h}`;
    if (key !== this.rosetteKey) {
      this.rosetteKey = key;
      this.rosette.width = w;
      this.rosette.height = h;
      const rc = this.rosette.getContext('2d')!;
      rc.clearRect(0, 0, w, h);
      const spec: RosetteSpec = { periods: c.periods, radii, pairs: c.pairs.map((p) => [p.i, p.j]) };
      drawRosette(rc, cx, cy, spec, tint, 0.09, dpr * 0.8);
    }
    ctx.drawImage(this.rosette, 0, 0);

    // Orbits and Index.
    ctx.strokeStyle = C.brassDim;
    ctx.lineWidth = dpr;
    for (const r of radii) {
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.strokeStyle = C.brass;
    ctx.lineWidth = 1.5 * dpr;
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.lineTo(cx, cy - R * 1.06);
    ctx.stroke();

    // Grand Conjunction glow (stateless: time since the last one), at most ~3 per second.
    const L = c.fullL;
    const frac = s.beatFrac;
    if (!reduced && t > 0 && L !== Infinity && L / t >= 0.34 && s.beat > 0) {
      const since = ((s.beat % L) + frac) / t;
      if (since < 0.7) {
        const a = 1 - since / 0.7;
        const gg = ctx.createRadialGradient(cx, cy - R * 0.5, 0, cx, cy - R * 0.5, R * 1.1);
        gg.addColorStop(0, `rgba(255,241,194,${0.35 * a})`);
        gg.addColorStop(1, 'rgba(255,241,194,0)');
        ctx.fillStyle = gg;
        ctx.fillRect(0, 0, w, h);
      }
    }
    if (!reduced && now - this.syzygyAt < 1200) {
      const a = 1 - (now - this.syzygyAt) / 1200;
      ctx.strokeStyle = `rgba(255,241,194,${0.6 * a})`;
      ctx.lineWidth = 3 * dpr;
      ctx.beginPath();
      ctx.arc(cx, cy, R * (1.02 + 0.08 * (1 - a)), 0, Math.PI * 2);
      ctx.stroke();
    }

    this.drawSun(cx, cy, R, dpr, tint);

    // Spheres.
    for (let i = 0; i < c.n; i++) {
      const p = c.periods[i];
      const sphere = SPHERES[hl.idx[i]];
      const r = radii[i];
      const rate = t / p;
      const size = (3.4 + hl.idx[i] * 0.55) * dpr;
      if (rate > 8) {
        ctx.strokeStyle = sphere.color;
        ctx.globalAlpha = 0.5;
        ctx.lineWidth = size * 0.9;
        ctx.beginPath();
        ctx.arc(cx, cy, r, 0, Math.PI * 2);
        ctx.stroke();
        ctx.globalAlpha = 1;
        continue;
      }
      const phase = ((s.beat % p) + frac) / p;
      const a = -Math.PI / 2 + phase * Math.PI * 2;
      const x = cx + r * Math.cos(a), y = cy + r * Math.sin(a);
      if (t > 0 && rate <= 3 && !reduced) { // never more than 3 flashes a second per sphere
        const since = ((s.beat % p) + frac) / t;
        if (since < 0.3 && s.beat >= p) {
          ctx.fillStyle = `rgba(255,241,194,${0.5 * (1 - since / 0.3)})`;
          ctx.beginPath();
          ctx.arc(x, y, size * 2.6, 0, Math.PI * 2);
          ctx.fill();
        }
      }
      ctx.fillStyle = sphere.color;
      ctx.strokeStyle = C.brassHi;
      ctx.lineWidth = dpr;
      ctx.beginPath();
      ctx.arc(x, y, size, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = C.text;
      ctx.font = `${11 * dpr}px ${FONT_GLYPH}`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(sphere.glyph, x + size * 2.1 * Math.cos(a + 0.6), y + size * 2.1 * Math.sin(a + 0.6));
    }

    // Comet.
    if (cometsOn(s) && s.cometAt >= 0) {
      const wsec = cometWindowSec(s);
      const lead = 4;
      const into = s.clock - (s.cometAt - lead);
      const span = wsec + lead * 2;
      if (into > 0 && into < span) {
        const u = into / span;
        const hx = cx + R * (1.25 - 2.5 * u);
        const hy = cy - R * (1.05 + 0.25 * Math.sin(u * Math.PI));
        const tail = ctx.createLinearGradient(hx, hy, hx + R * 0.35, hy - R * 0.06);
        tail.addColorStop(0, 'rgba(255,241,194,0.9)');
        tail.addColorStop(1, 'rgba(255,241,194,0)');
        ctx.strokeStyle = tail;
        ctx.lineWidth = 2.5 * dpr;
        ctx.beginPath();
        ctx.moveTo(hx, hy);
        ctx.lineTo(hx + R * 0.35, hy - R * 0.06);
        ctx.stroke();
        ctx.fillStyle = C.light;
        ctx.beginPath();
        ctx.arc(hx, hy, 3 * dpr, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  private drawSun(cx: number, cy: number, R: number, dpr: number, tint: string): void {
    const ctx = this.ctx;
    ctx.fillStyle = tint;
    ctx.beginPath();
    ctx.arc(cx, cy, R * 0.06, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = tint;
    ctx.lineWidth = dpr;
    for (let k = 0; k < 16; k++) {
      const a = (k / 16) * Math.PI * 2;
      const r0 = R * 0.08, r1 = R * (k % 2 ? 0.11 : 0.14);
      ctx.beginPath();
      ctx.moveTo(cx + Math.cos(a) * r0, cy + Math.sin(a) * r0);
      ctx.lineTo(cx + Math.cos(a) * r1, cy + Math.sin(a) * r1);
      ctx.stroke();
    }
  }

  /** Nearest star to a canvas point (CSS px), for tooltips. */
  starAt(s: GameState, x: number, y: number): number {
    const r = this.canvas.getBoundingClientRect();
    let best = -1, bd = 64;
    s.stars.forEach((st, k) => {
      const d = (st.x * r.width - x) ** 2 + (st.y * r.height - y) ** 2;
      if (d < bd) { bd = d; best = k; }
    });
    return best;
  }
}
