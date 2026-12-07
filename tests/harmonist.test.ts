import { describe, it, expect } from 'vitest';
import { searchTuning, evalTuning, suggestOneChange, buildSearchInput, type SearchInput } from '../src/engine/harmonist';
import { compileOrrery, avgPerBeat } from '../src/engine/tuning';
import { periodsFrom } from '../src/engine/derived';
import { RES_BY_KEY } from '../src/engine/resonance';
import { mulberry32 } from '../src/engine/math';
import { tuned } from './helpers';

const strengths = Object.fromEntries([...RES_BY_KEY.values()].map((r) => [r.key, r.tier]));

function* combos<T>(a: T[], k: number, start = 0, cur: T[] = []): Generator<T[]> {
  if (cur.length === k) { yield cur.slice(); return; }
  for (let i = start; i <= a.length - (k - cur.length); i++) { cur.push(a[i]); yield* combos(a, k, i + 1, cur); cur.pop(); }
}

function exhaustive(inp: SearchInput) {
  let best = { periods: [] as number[], v: -Infinity };
  for (const c of combos(inp.candidates, inp.logMasses.length)) {
    // try every assignment of the periods to spheres? spheres sorted by mass ascending get periods ascending
    const comp = compileOrrery({ periods: c, logMasses: inp.logMasses, strength: (k) => inp.strengths[k], limit: inp.limit, logG: 0 });
    const v = avgPerBeat(comp);
    if (v > best.v) best = { periods: c, v };
  }
  return best;
}

describe('Harmonist', () => {
  it('finds the exhaustive best for 3 spheres with primes 2 and 3 at depth 2', () => {
    const inp: SearchInput = { candidates: periodsFrom([2, 3], 2), logMasses: [1, 3, 10].map(Math.log10), strengths, limit: 4, logG: 0, goal: 'income', maxCycle: 1e9 };
    const ex = exhaustive(inp);
    const r = searchTuning(inp, 5000, mulberry32(1));
    expect([...r.periods].sort((a, b) => a - b)).toEqual(ex.periods);
    expect(ex.periods).toEqual([2, 3, 6]);
  });

  it('level-II budget reaches 95% of the exhaustive best on the Limit-6 case', () => {
    const inp: SearchInput = {
      candidates: periodsFrom([2, 3, 5], 4).filter((p) => p <= 60),
      logMasses: [1, 3, 10, 40, 200, 1200].map(Math.log10),
      strengths,
      limit: 6,
      logG: 0,
      goal: 'income',
      maxCycle: 1e9,
    };
    const ex = exhaustive(inp);
    const r = searchTuning(inp, 5000, mulberry32(2));
    expect(10 ** (evalTuning(inp, r.periods).avg - ex.v)).toBeGreaterThan(0.95);
  });

  it('respects the cycle cap and the coprime constraint', () => {
    const inp: SearchInput = { candidates: periodsFrom([2, 3, 5, 7], 3), logMasses: [0, 0.5, 1, 1.6], strengths, limit: 8, logG: 0, goal: 'income', maxCycle: 50, coprime: true };
    const r = searchTuning(inp, 3000, mulberry32(3));
    const ps = r.periods;
    for (let i = 0; i < ps.length; i++) for (let j = 0; j < i; j++) {
      let a = ps[i], b = ps[j];
      while (b) [a, b] = [b, a % b];
      expect(a).toBe(1);
    }
    expect(evalTuning(inp, ps).fullL).toBeLessThanOrEqual(50);
  });

  it('bright goal prefers the larger chord within the cap', () => {
    const base: SearchInput = { candidates: periodsFrom([2, 3], 4), logMasses: [0, 0.5, 1], strengths, limit: 4, logG: 0, goal: 'income', maxCycle: 1000 };
    const inc = searchTuning(base, 3000, mulberry32(4));
    const br = searchTuning({ ...base, goal: 'bright' }, 3000, mulberry32(4));
    expect(evalTuning(base, br.periods).full).toBeGreaterThan(evalTuning(base, inc.periods).full);
  });

  it('suggestOneChange proposes an improving single change, or null at a local best', () => {
    const s = tuned([1, 2, 4], { depth: 2 });
    const sug = suggestOneChange(s, 0);
    expect(sug).not.toBeNull();
    expect(sug!.gain).toBeGreaterThan(1);
  });

  it('buildSearchInput honours Vigil rules', () => {
    const s = tuned([3, 9], { depth: 3 });
    s.vigil = 'long';
    const inp = buildSearchInput(s, 0, 'income', 600);
    expect(inp.candidates.every((p) => p >= 30)).toBe(true);
    s.vigil = 'silence';
    expect(buildSearchInput(s, 0, 'income', 600).candidates.every((p) => p % 2 === 1)).toBe(true);
  });
});
