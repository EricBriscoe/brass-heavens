import { lcmSafe, popcount, multiplesIn } from './math';
import { ratioKey, RES_BY_KEY } from './resonance';

export interface OrreryInput {
  periods: number[];
  /** log10 of each sphere's mass (all multipliers except G). */
  logMasses: number[];
  /** Strength of a resonance by key. */
  strength: (key: string) => number;
  limit: number;
  /** log10 of the global multiplier G. */
  logG: number;
  /** Only the grand conjunction pays (Hall of Jet). */
  jetOnly?: boolean;
  /** Multiplier on conjunctions inside a comet window. */
  cometMult?: number;
  /** Overtones: each repeat of a resonance in one chord adds 10% of its strength, up to +100%. */
  overtones?: boolean;
}

/** log10 of a resonance's factor when c pairs in the chord hold it. */
function resLog(st: number, c: number, overtones: boolean): number {
  return Math.log10(1 + st * (overtones ? 1 + 0.1 * Math.min(10, c - 1) : 1));
}

export interface ResonantPair { i: number; j: number; key: string; lcm: number }

export interface Compiled {
  n: number;
  periods: number[];
  /** log10 scale: f(S) = fRel(S) * 10^K. */
  K: number;
  logF: Float64Array;
  fRel: Float64Array;
  gRel: Float64Array;
  gRelComet: Float64Array;
  logCometMult: number;
  L: Float64Array;
  fullL: number;
  fullResCount: number;
  fullResKeys: string[];
  pairs: ResonantPair[];
  /** log10 of payout on a grand conjunction. */
  logFull: number;
}

const WORDS = 3; // 79 resonance bits

function mobius(f: Float64Array, n: number): Float64Array {
  const g = Float64Array.from(f);
  for (let i = 0; i < n; i++) {
    const bit = 1 << i;
    for (let S = 0; S < g.length; S++) if (S & bit) g[S] -= g[S ^ bit];
  }
  return g;
}

export function compileOrrery(inp: OrreryInput): Compiled {
  const n = inp.periods.length;
  const size = 1 << n;
  const ps = inp.periods;
  const lmp = ps.map((p, i) => inp.logMasses[i] + Math.log10(p));
  const ref = n ? Math.max(...lmp) : 0;
  const rel = lmp.map((x) => 10 ** (x - ref));

  // Resonance bit per pair.
  const pairIdx: Int32Array = new Int32Array(n * n).fill(-1);
  const pairs: ResonantPair[] = [];
  const resStrength = new Float64Array(80);
  const logRes = new Float64Array(80);
  const ot = !!inp.overtones;
  for (let i = 0; i < n; i++)
    for (let j = 0; j < i; j++) {
      const r = ratioKey(ps[i], ps[j]);
      if (!r || r.a > inp.limit) continue;
      const def = RES_BY_KEY.get(r.key)!;
      pairIdx[i * n + j] = pairIdx[j * n + i] = def.index;
      resStrength[def.index] = inp.strength(r.key);
      logRes[def.index] = Math.log10(1 + resStrength[def.index]);
      pairs.push({ i: j, j: i, key: r.key, lcm: lcmSafe(ps[i], ps[j]) });
    }

  const L = new Float64Array(size);
  const sumRel = new Float64Array(size);
  const logMult = new Float64Array(size);
  const bits = new Uint32Array(size * WORDS);
  const logF = new Float64Array(size).fill(-Infinity);
  const counts = ot ? new Uint8Array(size * 80) : null;
  L[0] = 1;
  for (let S = 1; S < size; S++) {
    const h = 31 - Math.clz32(S);
    const P = S ^ (1 << h);
    L[S] = lcmSafe(L[P], ps[h]);
    sumRel[S] = sumRel[P] + rel[h];
    for (let w = 0; w < WORDS; w++) bits[S * WORDS + w] = bits[P * WORDS + w];
    let lm = logMult[P];
    if (counts) counts.copyWithin(S * 80, P * 80, P * 80 + 80);
    for (let j = 0; j < h; j++) {
      if (!(P & (1 << j))) continue;
      const idx = pairIdx[h * n + j];
      if (idx < 0) continue;
      const w = idx >>> 5, b = 1 << (idx & 31);
      if (!(bits[S * WORDS + w] & b)) {
        bits[S * WORDS + w] |= b;
        lm += logRes[idx];
      } else if (counts) {
        const c = counts[S * 80 + idx];
        lm += resLog(resStrength[idx], c + 1, true) - resLog(resStrength[idx], c, true);
      }
      if (counts) counts[S * 80 + idx]++;
    }
    logMult[S] = lm;
    if (!inp.jetOnly || S === size - 1) logF[S] = inp.logG + ref + Math.log10(sumRel[S]) + lm;
  }

  let K = -Infinity;
  for (let S = 1; S < size; S++) if (logF[S] > K) K = logF[S];
  if (K === -Infinity) K = 0;
  const fRel = new Float64Array(size);
  for (let S = 1; S < size; S++) fRel[S] = logF[S] === -Infinity ? 0 : 10 ** (logF[S] - K);
  const cm = inp.cometMult ?? 1;
  const fRelC = new Float64Array(size);
  for (let S = 1; S < size; S++) fRelC[S] = popcount(S) >= 2 ? fRel[S] * cm : fRel[S];

  const full = size - 1;
  const fullResKeys: string[] = [];
  if (n) {
    const keys = new Set(pairs.map((p) => p.key));
    fullResKeys.push(...keys);
  }
  return {
    n,
    periods: ps.slice(),
    K,
    logF,
    fRel,
    gRel: mobius(fRel, n),
    gRelComet: mobius(fRelC, n),
    logCometMult: Math.log10(cm),
    L,
    fullL: n ? L[full] : Infinity,
    fullResCount: fullResKeys.length,
    fullResKeys,
    pairs,
    logFull: n ? logF[full] : -Infinity,
  };
}

/** log10 of total payout over beats (b0, b1]; -Infinity when nothing pays. */
export function payoutOver(c: Compiled, b0: number, b1: number, comet: boolean): number {
  if (b1 <= b0 || c.n === 0) return -Infinity;
  const g = comet ? c.gRelComet : c.gRel;
  let sum = 0;
  for (let T = 1; T < g.length; T++) {
    const k = multiplesIn(c.L[T], b0, b1);
    if (k) sum += g[T] * k;
  }
  return sum > 0 ? c.K + Math.log10(sum) : -Infinity;
}

/** log10 of the largest single-beat payout in (b0, b1]. */
export function brightestIn(c: Compiled, b0: number, b1: number, comet: boolean): number {
  let best = -Infinity;
  for (let T = 1; T < c.logF.length; T++) {
    if (c.logF[T] === -Infinity || !multiplesIn(c.L[T], b0, b1)) continue;
    const v = c.logF[T] + (comet && popcount(T) >= 2 ? c.logCometMult : 0);
    if (v > best) best = v;
  }
  return best;
}

/** log10 of average payout per beat over a long run (no comets). */
export function avgPerBeat(c: Compiled): number {
  let sum = 0;
  for (let T = 1; T < c.gRel.length; T++) if (c.L[T] !== Infinity) sum += c.gRel[T] / c.L[T];
  return sum > 0 ? c.K + Math.log10(sum) : -Infinity;
}

/** The single chord of every sphere sounding together (used for Syzygies). */
export function chordValue(inp: Omit<OrreryInput, 'jetOnly' | 'cometMult'>): { log: number; keys: string[] } {
  const ps = inp.periods;
  if (!ps.length) return { log: -Infinity, keys: [] };
  const lmp = ps.map((p, i) => inp.logMasses[i] + Math.log10(p));
  const ref = Math.max(...lmp);
  let sum = 0;
  for (const x of lmp) sum += 10 ** (x - ref);
  const count = new Map<string, number>();
  for (let i = 0; i < ps.length; i++)
    for (let j = 0; j < i; j++) {
      const r = ratioKey(ps[i], ps[j]);
      if (r && r.a <= inp.limit) count.set(r.key, (count.get(r.key) ?? 0) + 1);
    }
  let lm = 0;
  for (const [k, c] of count) lm += resLog(inp.strength(k), c, !!inp.overtones);
  return { log: inp.logG + ref + Math.log10(sum) + lm, keys: [...count.keys()] };
}
