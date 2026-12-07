import type { GameState } from '../engine/state';
import { live } from '../engine/live';
import { HALLS } from '../engine/content/halls';
import { RES_BY_KEY } from '../engine/resonance';
import { C, FONT_DISPLAY } from './theme';
import { drawRosette } from './rosette';

/** Engrave the current tuning of a Hall as a printable plate (PNG). */
export function engravePlate(s: GameState, hall: number): Promise<Blob | null> {
  const size = 1600;
  const cv = document.createElement('canvas');
  cv.width = size;
  cv.height = size;
  const ctx = cv.getContext('2d')!;
  ctx.fillStyle = C.paper;
  ctx.fillRect(0, 0, size, size);
  ctx.strokeStyle = C.ink;
  ctx.lineWidth = 3;
  ctx.strokeRect(40, 40, size - 80, size - 80);
  ctx.lineWidth = 1;
  ctx.strokeRect(52, 52, size - 104, size - 104);
  const hl = live(s).halls.find((x) => x.hall === hall);
  const cx = size / 2, cy = size / 2 - 30, R = size * 0.36;
  if (hl) {
    const c = hl.c;
    const order = c.periods.map((p, i) => [p, i] as const).sort((a, b) => a[0] - b[0]).map((x) => x[1]);
    const radii: number[] = Array(c.n).fill(0);
    order.forEach((i, k) => (radii[i] = R * (0.26 + (0.72 * (k + 0.5)) / c.n)));
    drawRosette(ctx, cx, cy, { periods: c.periods, radii, pairs: c.pairs.map((p) => [p.i, p.j]) }, C.ink, 0.18, 1.1);
    ctx.globalAlpha = 0.7;
    for (const r of radii) {
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.fillStyle = C.ink;
    ctx.textAlign = 'center';
    ctx.font = `64px ${FONT_DISPLAY}`;
    ctx.fillText(`Night ${s.night}, ${HALLS[hall].name}`, size / 2, size - 210);
    ctx.font = `38px ${FONT_DISPLAY}`;
    const sorted = order.map((i) => c.periods[i]);
    ctx.fillText(`Periods ${sorted.join(', ')}`, size / 2, size - 150);
    const names = c.fullResKeys.map((k) => RES_BY_KEY.get(k)?.name ?? k);
    ctx.font = `italic 30px ${FONT_DISPLAY}`;
    ctx.fillText(names.slice(0, 8).join(', ') + (names.length > 8 ? `, and ${names.length - 8} more` : ''), size / 2, size - 100);
  }
  return new Promise((res) => cv.toBlob(res, 'image/png'));
}
