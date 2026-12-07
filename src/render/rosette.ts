import { lcmSafe } from '../engine/math';

export interface RosetteSpec { periods: number[]; radii: number[]; pairs: [number, number][] }

/**
 * The "planetary dance": for each resonant pair, lines drawn between the two spheres at evenly spaced
 * moments over one shared cycle. Each tuning draws its own figure.
 */
export function drawRosette(ctx: CanvasRenderingContext2D, cx: number, cy: number, spec: RosetteSpec, color: string, alpha: number, lineWidth: number): void {
  ctx.save();
  ctx.strokeStyle = color;
  ctx.lineWidth = lineWidth;
  ctx.globalAlpha = alpha;
  for (const [i, j] of spec.pairs) {
    const pi = spec.periods[i], pj = spec.periods[j];
    const L = lcmSafe(pi, pj);
    if (L === Infinity || L > 1e6) continue;
    const K = Math.min(L, 720);
    const ri = spec.radii[i], rj = spec.radii[j];
    ctx.beginPath();
    for (let k = 0; k < K; k++) {
      const t = (k * L) / K;
      const ai = -Math.PI / 2 + (2 * Math.PI * t) / pi;
      const aj = -Math.PI / 2 + (2 * Math.PI * t) / pj;
      ctx.moveTo(cx + ri * Math.cos(ai), cy + ri * Math.sin(ai));
      ctx.lineTo(cx + rj * Math.cos(aj), cy + rj * Math.sin(aj));
    }
    ctx.stroke();
  }
  ctx.restore();
}

/** A small SVG path of the figure a single ratio a:b makes, for the Codex. */
export function ratioPath(a: number, b: number, size: number): string {
  const r1 = size * 0.46, r2 = size * 0.24, c = size / 2;
  const L = a * b;
  const K = Math.min(L * 6, 96);
  let d = '';
  for (let k = 0; k < K; k++) {
    const t = (k * L) / K;
    const a1 = -Math.PI / 2 + (2 * Math.PI * t) / b;
    const a2 = -Math.PI / 2 + (2 * Math.PI * t) / a;
    d += `M${(c + r1 * Math.cos(a1)).toFixed(1)} ${(c + r1 * Math.sin(a1)).toFixed(1)}L${(c + r2 * Math.cos(a2)).toFixed(1)} ${(c + r2 * Math.sin(a2)).toFixed(1)}`;
  }
  return d;
}
