import type { GameState } from './state';
import { ratioKey, RES_BY_KEY } from './resonance';
import { gcd, lcmSafe, mulberry32 } from './math';
import { HALLS } from './content/halls';
import { has, limit, logG, logMass, mountsAllowed, period, periodsList, primesFor, primesUnlocked, strength, tempo } from './derived';
import { engage, setDraftPeriod } from './actions';
import { setNightTuner } from './prestige';

export type Goal = 'income' | 'bright' | { insight: string };

/** Everything the search needs; plain data so it can cross to a Web Worker. */
export interface SearchInput {
  candidates: number[];
  logMasses: number[];
  strengths: Record<string, number>;
  limit: number;
  logG: number;
  jetOnly?: boolean;
  overtones?: boolean;
  goal: Goal;
  /** Largest allowed Grand Conjunction interval, in beats. */
  maxCycle: number;
  coprime?: boolean;
  /** Real sphere index for each entry of logMasses. */
  sphereIdx?: number[];
}

export interface EvalResult { avg: number; full: number; fullL: number }

const MAXN = 10;
const SIZE = 1 << MAXN;
const fB = new Float64Array(SIZE);
const LB = new Float64Array(SIZE);
const sumB = new Float64Array(SIZE);
const lmB = new Float64Array(SIZE);
const bitsB = new Uint32Array(SIZE * 3);
const cntB = new Uint8Array(SIZE * 80);
const pairB = new Int32Array(MAXN * MAXN);
const sB = new Float64Array(80);
const logResB = new Float64Array(80);

const resLog = (st: number, c: number, ot: boolean) => Math.log10(1 + st * (ot ? 1 + 0.1 * Math.min(10, c - 1) : 1));

/** Fast allocation-free evaluation of a tuning (average income and Grand Conjunction, log10). */
export function evalTuning(inp: SearchInput, ps: number[], masses: number[] = inp.logMasses): EvalResult {
  const n = ps.length;
  if (!n) return { avg: -Infinity, full: -Infinity, fullL: Infinity };
  const size = 1 << n;
  let ref = -Infinity;
  const rel: number[] = [];
  for (let i = 0; i < n; i++) ref = Math.max(ref, masses[i] + Math.log10(ps[i]));
  for (let i = 0; i < n; i++) rel.push(10 ** (masses[i] + Math.log10(ps[i]) - ref));
  const ot = !!inp.overtones;
  for (let i = 0; i < n; i++)
    for (let j = 0; j < i; j++) {
      const r = ratioKey(ps[i], ps[j]);
      let idx = -1;
      if (r && r.a <= inp.limit) {
        idx = RES_BY_KEY.get(r.key)!.index;
        sB[idx] = inp.strengths[r.key] ?? 0;
        logResB[idx] = Math.log10(1 + sB[idx]);
      }
      pairB[i * n + j] = pairB[j * n + i] = idx;
    }
  LB[0] = 1;
  sumB[0] = 0;
  lmB[0] = 0;
  bitsB[0] = bitsB[1] = bitsB[2] = 0;
  if (ot) cntB.fill(0, 0, 80);
  for (let S = 1; S < size; S++) {
    const h = 31 - Math.clz32(S);
    const P = S ^ (1 << h);
    LB[S] = lcmSafe(LB[P], ps[h]);
    sumB[S] = sumB[P] + rel[h];
    bitsB[S * 3] = bitsB[P * 3];
    bitsB[S * 3 + 1] = bitsB[P * 3 + 1];
    bitsB[S * 3 + 2] = bitsB[P * 3 + 2];
    if (ot) cntB.copyWithin(S * 80, P * 80, P * 80 + 80);
    let lm = lmB[P];
    for (let j = 0; j < h; j++) {
      if (!(P & (1 << j))) continue;
      const idx = pairB[h * n + j];
      if (idx < 0) continue;
      const w = S * 3 + (idx >>> 5), b = 1 << (idx & 31);
      if (!(bitsB[w] & b)) {
        bitsB[w] |= b;
        lm += logResB[idx];
      } else if (ot) {
        const c = cntB[S * 80 + idx];
        lm += resLog(sB[idx], c + 1, true) - resLog(sB[idx], c, true);
      }
      if (ot) cntB[S * 80 + idx]++;
    }
    lmB[S] = lm;
    fB[S] = inp.jetOnly && S !== size - 1 ? 0 : sumB[S] * 10 ** lm;
  }
  const fFull = fB[size - 1];
  const fullL = LB[size - 1];
  fB[0] = 0;
  for (let i = 0; i < n; i++) {
    const bit = 1 << i;
    for (let S = 0; S < size; S++) if (S & bit) fB[S] -= fB[S ^ bit];
  }
  let avg = 0;
  for (let T = 1; T < size; T++) if (LB[T] !== Infinity) avg += fB[T] / LB[T];
  const base = inp.logG + ref;
  return { avg: avg > 0 ? base + Math.log10(avg) : -Infinity, full: base + Math.log10(fFull), fullL };
}

function pairsHolding(ps: number[], key: string): number {
  let c = 0;
  for (let i = 0; i < ps.length; i++) for (let j = 0; j < i; j++) if (ratioKey(ps[i], ps[j])?.key === key) c++;
  return c;
}

function score(inp: SearchInput, ps: number[], masses: number[]): number {
  if (inp.coprime) for (let i = 0; i < ps.length; i++) for (let j = 0; j < i; j++) if (gcd(ps[i], ps[j]) > 1) return -Infinity;
  const e = evalTuning(inp, ps, masses);
  if (!(e.fullL <= inp.maxCycle)) return -Infinity;
  if (inp.goal === 'income') return e.avg - 1e-7 * Math.log10(e.fullL);
  if (inp.goal === 'bright') return e.full;
  return pairsHolding(ps, inp.goal.insight) * 1e4 + e.avg;
}

export interface SearchResult { periods: number[]; score: number; evals: number }

/**
 * Iterated local search over period sets. Periods are assigned ascending to spheres in ascending mass
 * (heavy spheres on long periods, the pattern the design sims found), then a final pass tries swaps.
 * Deterministic for a given rng.
 */
export function searchTuning(inp: SearchInput, budget: number, rng: () => number): SearchResult {
  const n = inp.logMasses.length;
  const C = inp.candidates.filter((p) => p <= inp.maxCycle);
  if (C.length < n || n === 0) return { periods: C.slice(0, n), score: -Infinity, evals: 0 };
  const order = inp.logMasses.map((m, i) => [m, i] as const).sort((a, b) => a[0] - b[0]).map((x) => x[1]);
  const ms = order.map((i) => inp.logMasses[i]);
  let evals = 0;
  const val = (set: number[]) => {
    evals++;
    return score(inp, set, ms);
  };
  const sorted = (a: number[]) => a.slice().sort((x, y) => x - y);

  // Greedy start: grow the set one period at a time using the lightest spheres' masses.
  let cur: number[] = [];
  const perStep = Math.max(8, Math.floor((budget * 0.3) / n));
  for (let k = 0; k < n; k++) {
    let best = -Infinity;
    let bestSet: number[] | null = null;
    const pool = C.length <= perStep ? C : [...new Set([...C.slice(0, perStep >> 1), ...Array.from({ length: perStep >> 1 }, () => C[Math.floor(rng() * C.length)])])];
    for (const p of pool) {
      if (cur.includes(p)) continue;
      const set = sorted(cur.concat(p));
      evals++;
      const v = score({ ...inp, maxCycle: Infinity }, set, ms.slice(n - set.length));
      if (v > best) { best = v; bestSet = set; }
    }
    cur = bestSet ?? sorted(cur.concat(C.find((p) => !cur.includes(p))!));
  }
  let curV = val(cur);
  if (curV === -Infinity) {
    cur = C.slice(0, n);
    curV = val(cur);
  }
  let best = cur, bestV = curV;
  const primes = [2, 3, 5, 7, 11, 13].filter((q) => C.some((p) => p % q === 0));

  const climb = () => {
    let improved = true;
    while (improved && evals < budget) {
      improved = false;
      const moves: [number, number][] = [];
      for (let i = 0; i < n; i++) for (const p of C) if (!cur.includes(p)) moves.push([i, p]);
      for (let k = moves.length - 1; k > 0; k--) {
        const j = Math.floor(rng() * (k + 1));
        [moves[k], moves[j]] = [moves[j], moves[k]];
      }
      for (const [i, p] of moves) {
        if (evals >= budget) break;
        const next = cur.slice();
        next[i] = p;
        const set = sorted(next);
        const v = val(set);
        if (v > curV) { cur = set; curV = v; improved = true; break; }
      }
      if (!improved && inp.goal === 'bright' && evals < budget) {
        for (const q of primes) {
          const set = cur.map((p) => p * q);
          if (set.some((p) => !C.includes(p))) continue;
          const v = val(set);
          if (v > curV) { cur = set; curV = v; improved = true; break; }
        }
      }
    }
    if (curV > bestV) { best = cur; bestV = curV; }
  };

  climb();
  while (evals < budget) {
    cur = best.slice();
    const kicks = 1 + Math.floor(rng() * Math.min(3, n));
    for (let k = 0; k < kicks; k++) {
      const p = C[Math.floor(rng() * C.length)];
      if (!cur.includes(p)) cur[Math.floor(rng() * n)] = p;
    }
    cur = sorted(cur);
    if (new Set(cur).size !== n) continue;
    curV = val(cur);
    climb();
  }

  // Map back to sphere order, then polish with swaps.
  const periods = Array(n).fill(0);
  order.forEach((sphere, k) => (periods[sphere] = best[k]));
  let pv = score(inp, periods, inp.logMasses);
  for (let i = 0; i < n; i++)
    for (let j = 0; j < i; j++) {
      const next = periods.slice();
      [next[i], next[j]] = [next[j], next[i]];
      const v = score(inp, next, inp.logMasses);
      evals++;
      if (v > pv) { pv = v; periods[i] = next[i]; periods[j] = next[j]; }
    }
  return { periods, score: pv, evals };
}

/** Build the search input for a Hall from the game state. */
export function buildSearchInput(s: GameState, hall: number, goal: Goal, maxCycleSec: number): SearchInput {
  const sp = s.halls[hall].spheres;
  let idx = sp.map((x, i) => (x.owned ? i : -1)).filter((i) => i >= 0);
  let cap = mountsAllowed(s, hall);
  if (s.vigil === 'strangers') cap = Math.min(cap, primesFor(s, hall).length + 1);
  if (idx.length > cap) idx = idx.sort((a, b) => logMass(s, hall, b) - logMass(s, hall, a)).slice(0, cap).sort((a, b) => a - b);
  let cands = periodsList(s, hall);
  if (s.vigil === 'long') cands = cands.filter((p) => p >= 30);
  if (s.vigil === 'silence') cands = cands.filter((p) => p % 2 === 1);
  const t = tempo(s);
  const strengths: Record<string, number> = {};
  for (const k of RES_BY_KEY.keys()) strengths[k] = strength(s, k, hall);
  return {
    candidates: cands,
    logMasses: idx.map((i) => logMass(s, hall, i)),
    strengths,
    limit: limit(s),
    logG: logG(s, hall),
    jetOnly: HALLS[hall].jetOnly,
    overtones: has(s, 'l.overtones'),
    goal,
    maxCycle: t > 0 ? Math.max(12, t * maxCycleSec) : 1e4,
    coprime: s.vigil === 'strangers',
    sphereIdx: idx,
  };
}

/** Write a search result into the Hall's draft. */
export function applyPeriods(s: GameState, hall: number, sphereIdx: number[], periods: number[]): void {
  const sp = s.halls[hall].spheres;
  sp.forEach((x, i) => { if (x.owned) x.draftMounted = sphereIdx.includes(i); });
  sphereIdx.forEach((i, k) => setDraftPeriod(s, hall, i, periods[k]));
}

export function harmonize(s: GameState, hall: number, budget: number, goal: Goal = 'income', maxCycleSec = 600, rng = mulberry32(s.seed ^ s.night)): SearchResult {
  const inp = buildSearchInput(s, hall, goal, maxCycleSec);
  const r = searchTuning(inp, budget, rng);
  if (r.periods.length === inp.logMasses.length && r.score > -Infinity) applyPeriods(s, hall, inp.sphereIdx!, r.periods);
  return r;
}

/** One change to the current draft that most improves income, or null. */
export function suggestOneChange(s: GameState, hall: number): { sphere: number; period: number; gain: number } | null {
  const sp = s.halls[hall].spheres;
  const idx = sp.map((x, i) => (x.owned && x.draftMounted ? i : -1)).filter((i) => i >= 0);
  if (!idx.length) return null;
  const inp = buildSearchInput(s, hall, 'income', 3600);
  const ms = idx.map((i) => logMass(s, hall, i));
  const ps = idx.map((i) => period(sp[i].draftGears));
  const base = score(inp, ps, ms);
  const C = inp.candidates.filter((p) => p <= inp.maxCycle).slice(0, 200);
  let best: { sphere: number; period: number; gain: number } | null = null;
  let bestV = base;
  for (let k = 0; k < idx.length; k++)
    for (const p of C) {
      if (ps.includes(p)) continue;
      const next = ps.slice();
      next[k] = p;
      const v = score(inp, next, ms);
      if (v > bestV + 1e-6) {
        bestV = v;
        best = { sphere: idx[k], period: p, gain: 10 ** (v - base) };
      }
    }
  return best;
}

/** Changes whenever the Harmonist's answer could change (spheres, depth, gears, limit, rules). */
export function tuningSignature(s: GameState): string {
  return JSON.stringify([s.halls.map((h) => (h.owned ? h.spheres.filter((x) => x.owned).length : -1)), s.works.depth, primesUnlocked(s), limit(s), s.vigil]);
}

// Head Start Nights begin with a sensible tuning.
setNightTuner((s, hall) => {
  harmonize(s, hall, 400, 'income', 600, mulberry32(s.seed ^ (s.night * 7919)));
  engage(s);
});
