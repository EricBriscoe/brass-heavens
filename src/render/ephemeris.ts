import type { GameState } from '../engine/state';
import { live } from '../engine/live';
import { tempo, cometsOn } from '../engine/derived';
import { upcomingComets } from '../engine/comets';
import { SPHERES } from '../engine/content/spheres';
import { C, FONT_UI, FONT_GLYPH, fitCanvas } from './theme';
import { fmtTime } from '../app/format';

/** A music-box strip of upcoming chimes: one row per sphere, near-linear close to now, compressed further out. */
export class EphemerisRenderer {
  private ctx: CanvasRenderingContext2D;
  constructor(private canvas: HTMLCanvasElement) {
    this.ctx = canvas.getContext('2d')!;
  }

  draw(s: GameState, hall: number, draftL: number | null, ghostLabel = 'draft, if engaged now'): { horizon: number } {
    const { w, h, dpr } = fitCanvas(this.canvas);
    const ctx = this.ctx;
    ctx.clearRect(0, 0, w, h);
    const hl = live(s).halls.find((x) => x.hall === hall);
    const left = 34 * dpr, right = w - 8 * dpr, top = 16 * dpr, bottom = h - 6 * dpr;
    ctx.font = `${11 * dpr}px ${FONT_UI}`;
    ctx.fillStyle = C.dim;
    ctx.textBaseline = 'top';
    if (!hl) {
      ctx.fillText('Mount a sphere to see its chimes.', left, top);
      return { horizon: 0 };
    }
    const c = hl.c;
    const order = c.periods.map((p, i) => [p, i] as const).sort((a, b) => a[0] - b[0]).map((x) => x[1]);
    const beat = s.beat;
    const L = c.fullL;
    const toGC = L === Infinity ? Infinity : L - (beat % L);
    const maxP = Math.max(...c.periods);
    let B2 = Math.max(48, maxP * 6, Number.isFinite(toGC) ? toGC * 1.15 : 0, draftL ? draftL * 1.15 : 0);
    B2 = Math.min(B2, 1e9);
    const k = Math.max(4, B2 / 50);
    const x = (d: number) => left + ((right - left) * Math.log1p(Math.max(0, d) / k)) / Math.log1p(B2 / k);
    const rowH = Math.min(14 * dpr, (bottom - top) / Math.max(1, c.n));

    // Comet windows.
    const t = tempo(s);
    if (cometsOn(s) && t > 0) {
      for (const cw of upcomingComets(s, 2)) {
        const d0 = (cw.start - s.clock) * t, d1 = (cw.end - s.clock) * t;
        if (d1 < 0) continue;
        if (d0 > B2) {
          ctx.fillStyle = C.light;
          ctx.textAlign = 'right';
          ctx.fillText(`☄ in ${fmtTime(cw.start - s.clock)} →`, right, 2 * dpr);
          ctx.textAlign = 'left';
          break;
        }
        const xa = x(Math.max(0, d0)), xb = Math.max(xa + 2 * dpr, x(Math.min(B2, d1)));
        ctx.fillStyle = 'rgba(255,241,194,0.10)';
        ctx.fillRect(xa, top, xb - xa, bottom - top);
        ctx.fillStyle = C.light;
        ctx.fillText('☄ comet', xa + 2 * dpr, 2 * dpr);
      }
    }

    // Conjunctions: beats where two or more spheres chime together.
    const marks = new Map<number, number>();
    for (const p of c.pairs) {
      if (p.lcm === Infinity) continue;
      let d = p.lcm - (beat % p.lcm);
      for (let m = 0; m < 200 && d <= B2; m++, d += p.lcm) marks.set(d, 0);
    }
    for (const d of marks.keys()) {
      let n = 0;
      for (const per of c.periods) if ((beat + d) % per === 0) n++;
      marks.set(d, n);
    }
    const shown = [...marks].sort((a, b) => b[1] - a[1]).slice(0, 160);
    for (const [d, n] of shown) {
      const xx = x(d);
      const gc = n === c.n && c.n > 1;
      ctx.strokeStyle = gc ? C.brassHi : `rgba(227,194,126,${0.15 + 0.5 * (n / c.n)})`;
      ctx.lineWidth = (gc ? 2 : 1) * dpr;
      ctx.beginPath();
      ctx.moveTo(xx, top);
      ctx.lineTo(xx, top + rowH * c.n);
      ctx.stroke();
    }

    // Rows of chimes.
    order.forEach((i, row) => {
      const p = c.periods[i];
      const y = top + row * rowH + rowH / 2;
      ctx.fillStyle = SPHERES[hl.idx[i]].color;
      ctx.font = `${10 * dpr}px ${FONT_GLYPH}`;
      ctx.textBaseline = 'middle';
      ctx.fillText(SPHERES[hl.idx[i]].glyph, 4 * dpr, y);
      ctx.fillStyle = C.dim;
      ctx.font = `${9 * dpr}px ${FONT_UI}`;
      ctx.fillText(String(p), 14 * dpr, y);
      let d = p - (beat % p);
      let lastX = -1;
      ctx.fillStyle = SPHERES[hl.idx[i]].color;
      for (let m = 0; m < 400 && d <= B2; m++, d += p) {
        const xx = x(d);
        if (xx - lastX < 1.5 * dpr) {
          ctx.fillRect(lastX, y - 1 * dpr, Math.max(1, x(B2) - lastX), 2 * dpr);
          break;
        }
        lastX = xx;
        ctx.beginPath();
        ctx.arc(xx, y, 2.2 * dpr, 0, Math.PI * 2);
        ctx.fill();
      }
    });

    // Labels: next Grand Conjunction and the draft's ghost.
    ctx.textBaseline = 'top';
    ctx.font = `${11 * dpr}px ${FONT_UI}`;
    if (c.n > 1 && Number.isFinite(toGC) && toGC <= B2) {
      ctx.fillStyle = C.brassHi;
      const xx = x(toGC);
      ctx.fillText('Grand Conjunction', Math.min(xx + 3 * dpr, right - 100 * dpr), 2 * dpr);
    }
    if (draftL && draftL <= B2) {
      const xx = x(draftL);
      ctx.setLineDash([3 * dpr, 3 * dpr]);
      ctx.strokeStyle = C.verdigris;
      ctx.lineWidth = dpr;
      ctx.beginPath();
      ctx.moveTo(xx, top);
      ctx.lineTo(xx, bottom);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = C.verdigris;
      ctx.textBaseline = 'bottom';
      ctx.fillText(ghostLabel, Math.min(xx + 3 * dpr, right - 110 * dpr), bottom);
    }
    ctx.strokeStyle = C.brass;
    ctx.lineWidth = dpr;
    ctx.beginPath();
    ctx.moveTo(left, top - 2 * dpr);
    ctx.lineTo(left, bottom);
    ctx.stroke();
    return { horizon: B2 };
  }
}
