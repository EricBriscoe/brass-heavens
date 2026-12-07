import { describe, it, expect } from 'vitest';
import { gcd, lcmSafe } from '../src/engine/math';
import { resonancesAtLimit, ratioKey } from '../src/engine/resonance';
import { compileOrrery, payoutOver, brightestIn, avgPerBeat } from '../src/engine/tuning';

function rng(seed: number) {
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 2 ** 32;
  };
}

// Reference: rule 5.3 evaluated beat by beat.
function brute(periods: number[], masses: number[], limit: number, strength: (k: string) => number, b0: number, b1: number) {
  let total = 0;
  for (let b = b0 + 1; b <= b1; b++) {
    const S = periods.map((p, i) => (b % p === 0 ? i : -1)).filter((i) => i >= 0);
    if (!S.length) continue;
    let sum = 0;
    for (const i of S) sum += masses[i] * periods[i];
    const res = new Set<string>();
    for (const i of S) for (const j of S) if (i < j) {
      const r = ratioKey(periods[i], periods[j]);
      if (r && r.a <= limit) res.add(r.key);
    }
    let m = 1;
    for (const k of res) m *= 1 + strength(k);
    total += sum * m;
  }
  return total;
}

describe('math', () => {
  it('gcd and lcm', () => {
    expect(gcd(12, 18)).toBe(6);
    expect(lcmSafe(4, 6)).toBe(12);
  });
  it('lcm above 2^53 is Infinity', () => {
    expect(lcmSafe(2 ** 40 + 1, 2 ** 40 - 1)).toBe(Infinity);
  });
});

describe('resonances', () => {
  it('counts per limit match the spec', () => {
    expect([4, 6, 8, 10, 12, 16].map((n) => resonancesAtLimit(n).length)).toEqual([5, 11, 21, 31, 45, 79]);
  });
  it('ratioKey reduces and orders', () => {
    expect(ratioKey(6, 4)).toMatchObject({ a: 3, b: 2, key: '3:2' });
    expect(ratioKey(5, 5)).toBeNull();
  });
  it('tiers follow the largest prime', () => {
    const t = Object.fromEntries(resonancesAtLimit(16).map((r) => [r.key, r.tier]));
    expect(t['2:1']).toBe(0.5);
    expect(t['3:2']).toBe(0.5);
    expect(t['5:4']).toBe(0.75);
    expect(t['7:4']).toBe(1);
    expect(t['11:8']).toBe(1.25);
    expect(t['13:12']).toBe(1.5);
  });
});

describe('closed form', () => {
  it('matches brute force over random tunings', () => {
    const r = rng(7);
    const pool = [1, 2, 3, 4, 5, 6, 8, 9, 10, 12, 15, 16, 18, 20, 24, 7, 14, 21];
    let worst = 0;
    for (let k = 0; k < 300; k++) {
      const n = 2 + Math.floor(r() * 6);
      const ps = [...pool].sort(() => r() - 0.5).slice(0, n);
      const ms = ps.map(() => 1 + Math.floor(r() * 50));
      const limit = [4, 6, 8, 16][Math.floor(r() * 4)];
      const strength = (key: string) => 0.5 + (key.length % 3) * 0.25;
      const c = compileOrrery({ periods: ps, logMasses: ms.map(Math.log10), strength, limit, logG: 0 });
      const b0 = Math.floor(r() * 500);
      const b1 = b0 + Math.floor(r() * 3000);
      const got = 10 ** payoutOver(c, b0, b1, false);
      const want = brute(ps, ms, limit, strength, b0, b1);
      if (want > 0) worst = Math.max(worst, Math.abs(got - want) / want);
    }
    expect(worst).toBeLessThan(1e-9);
  });

  it('spec 5.7 worked example: grand conjunction at beat 12 pays 555 x 1.5^5', () => {
    const c = compileOrrery({ periods: [3, 4, 6, 12], logMasses: [1, 3, 10, 40].map(Math.log10), strength: () => 0.5, limit: 4, logG: 0 });
    expect(c.fullL).toBe(12);
    expect(c.fullResCount).toBe(5);
    expect(10 ** payoutOver(c, 11, 12, false)).toBeCloseTo(555 * 1.5 ** 5, 6);
    expect(10 ** brightestIn(c, 0, 12, false)).toBeCloseTo(555 * 1.5 ** 5, 6);
  });

  it('comet multiplies only conjunctions', () => {
    const c = compileOrrery({ periods: [2, 3], logMasses: [0, 0], strength: () => 0.5, limit: 4, logG: 0, cometMult: 5 });
    // beats 1..6: 2 chimes on 2,4 (2 each), 3 on 3 (3), 6 is a conjunction (2+3)*1.5
    expect(10 ** payoutOver(c, 0, 6, false)).toBeCloseTo(2 + 3 + 2 + 7.5, 9);
    expect(10 ** payoutOver(c, 0, 6, true)).toBeCloseTo(2 + 3 + 2 + 37.5, 9);
  });

  it('average per beat equals payout over one full cycle / L', () => {
    const c = compileOrrery({ periods: [2, 3, 6], logMasses: [0, 0.5, 1], strength: () => 0.5, limit: 4, logG: 0 });
    expect(10 ** avgPerBeat(c)).toBeCloseTo(10 ** payoutOver(c, 0, 6, false) / 6, 9);
  });

  it('a lone sphere earns its mass per beat on average, whatever its period', () => {
    for (const p of [1, 7, 60]) {
      const c = compileOrrery({ periods: [p], logMasses: [Math.log10(5)], strength: () => 0.5, limit: 4, logG: 0 });
      expect(10 ** avgPerBeat(c)).toBeCloseTo(5, 9);
    }
  });

  it('jetOnly pays only the grand conjunction', () => {
    const c = compileOrrery({ periods: [2, 3], logMasses: [0, 0], strength: () => 0.5, limit: 4, logG: 0, jetOnly: true });
    expect(10 ** payoutOver(c, 0, 6, false)).toBeCloseTo(7.5, 9);
    expect(payoutOver(c, 0, 5, false)).toBe(-Infinity);
  });

  it('huge lcm subsets contribute nothing and report Infinity', () => {
    const p1 = 13 ** 7, p2 = 11 ** 7, p3 = 7 ** 7;
    const c = compileOrrery({ periods: [p1, p2, p3], logMasses: [0, 0, 0], strength: () => 0.5, limit: 16, logG: 0 });
    expect(c.fullL).toBe(Infinity);
    const v = payoutOver(c, 0, p1, false);
    expect(Number.isFinite(v)).toBe(true);
    // lone chimes only: 1 of p1, 3 of p2, 76 of p3
    expect(10 ** v / (p1 + 3 * p2 + 76 * p3)).toBeCloseTo(1, 9);
  });
});
