import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { newGame } from '../src/engine/state';
import { advanceTime, advanceBeats, crank, catchUp } from '../src/engine/advance';
import { setDraftPeriod, queueEngage } from '../src/engine/actions';
import { compileOrrery, chordValue } from '../src/engine/tuning';
import { logMass, strength, limit, logG, logGlobal } from '../src/engine/derived';
import { HALLS } from '../src/engine/content/halls';
import { tuned } from './helpers';

const rel = (a: Decimal, b: Decimal) => a.sub(b).abs().div(b.max(1e-300)).toNumber();

describe('advance', () => {
  it('one span equals many small spans', () => {
    const a = tuned([2, 3, 6, 4]);
    const b = tuned([2, 3, 6, 4]);
    a.nodes['e.spring1'] = b.nodes['e.spring1'] = true; // tempo 2
    advanceTime(a, 60);
    for (let i = 0; i < 240; i++) advanceTime(b, 0.25);
    expect(a.beat).toBe(b.beat);
    expect(a.lumen.gt(0)).toBe(true);
    expect(rel(a.lumen, b.lumen)).toBeLessThan(1e-9);
    expect(a.codex).toEqual(b.codex);
  });

  it('pays the closed-form amount and counts grand conjunctions', () => {
    const s = tuned([2, 3]);
    advanceTime(s, 6); // tempo 1, beats 1..6
    // Copper m=1 on 2, Tin m=3 on 3: 2 + 9 + 2 + (2+9)*1.5
    expect(s.lumen.toNumber()).toBeCloseTo(29.5, 9);
    expect(s.stats.gcs).toBe(1);
    expect(s.codex['3:2']).toEqual({ insight: 6, discovered: true });
    expect(s.events.some((e) => e.t === 'discover' && e.key === '3:2')).toBe(true);
  });

  it('queued engage fires exactly on the grand conjunction beat', () => {
    const s = tuned([2, 3]);
    advanceBeats(s, 1);
    setDraftPeriod(s, 0, 1, 4); // draft [2,4], L = 4
    queueEngage(s, true);
    expect(s.queuedEngage).toBe(true);
    const before = s.lumen;
    advanceTime(s, 10); // GC at beat 6 (5 s), then 5 s of the new tuning
    expect(s.halls[0].spheres[1].gears.reduce((a, b) => a * b, 1)).toBe(4);
    expect(s.beat).toBe(5);
    // old: beats 2..6 → 2 + 9 + 2 + 16.5 = 29.5 ; new [2,4]: beats 1..5 → 2 + (2+12)*1.5 = 23
    expect(s.lumen.sub(before).toNumber()).toBeCloseTo(29.5 + 23, 9);
  });

  it('comet window pays x5 only on conjunctions', () => {
    const on = tuned([2, 3]);
    const off = tuned([2, 3]);
    on.nodes['e.comet'] = true;
    on.cometAt = 3.5; // window [3.5, 6.5) holds beats 4, 5, 6
    advanceTime(on, 10);
    advanceTime(off, 10);
    expect(on.lumen.sub(off.lumen).toNumber()).toBeCloseTo(4 * 16.5, 9);
    expect(on.stats.comets).toBe(1);
  });

  it('Syzygy correction matches brute force over three Halls', () => {
    const s = newGame(3);
    tuned([2, 3], { s, hall: 0 });
    tuned([3, 9], { s, hall: 1 });
    tuned([2, 4], { s, hall: 2 });
    s.lumen = new Decimal(0);
    s.beat = 0;
    const N = 72;
    // brute
    const comp = [0, 1, 2].map((h) => {
      const idx = s.halls[h].spheres.map((x, i) => (x.mounted ? i : -1)).filter((i) => i >= 0);
      return {
        idx,
        c: compileOrrery({
          periods: idx.map((i) => s.halls[h].spheres[i].gears.reduce((a, b) => a * b, 1)),
          logMasses: idx.map((i) => logMass(s, h, i)),
          strength: (k) => strength(s, k, h),
          limit: limit(s),
          logG: logG(s, h),
          jetOnly: HALLS[h].jetOnly,
        }),
      };
    });
    let want = 0;
    for (let b = 1; b <= N; b++) {
      const atGC: number[] = [];
      for (let h = 0; h < 3; h++) {
        const { c } = comp[h];
        let S = 0;
        c.periods.forEach((p, i) => { if (b % p === 0) S |= 1 << i; });
        if (S) want += 10 ** c.logF[S] * (c.logF[S] === -Infinity ? 0 : 1);
        if (S === (1 << c.n) - 1) atGC.push(h);
      }
      if (atGC.length >= 2) {
        const ps: number[] = [], lm: number[] = [];
        let sumGC = 0;
        for (const h of atGC) {
          sumGC += 10 ** comp[h].c.logFull;
          comp[h].idx.forEach((i, k) => { ps.push(comp[h].c.periods[k]); lm.push(logMass(s, h, i) + (HALLS[h].gcMult ? Math.log10(HALLS[h].gcMult!) : 0)); });
        }
        const u = chordValue({ periods: ps, logMasses: lm, strength: (k) => strength(s, k, -1), limit: limit(s), logG: logGlobal(s) });
        want += Math.max(0, 10 ** u.log - sumGC);
      }
    }
    advanceBeats(s, N);
    expect(s.lumen.toNumber() / want).toBeCloseTo(1, 9);
    expect(s.stats.syzygies).toBeGreaterThan(0);
  });

  it('crank adds one beat before the mainspring', () => {
    const s = newGame(1);
    crank(s);
    crank(s);
    expect(s.beat).toBe(2);
    expect(s.lumen.toNumber()).toBe(2);
    expect(s.stats.crankClicks).toBe(2);
  });

  it('after the mainspring the crank only runs ahead, and the spring waits', () => {
    const s = tuned([1]);
    for (let i = 0; i < 50; i++) crank(s);
    expect(s.beat).toBe(2); // lead capped at 2 s of beats at tempo 1
    advanceTime(s, 2);
    expect(s.beat).toBe(2); // spring repaid the lead
    advanceTime(s, 1);
    expect(s.beat).toBe(3);
  });

  it('long hidden gap is capped by the mainspring and segmented', () => {
    const s = tuned([2, 3, 6]);
    s.nodes['e.comet'] = true;
    const t0 = performance.now();
    const rep = catchUp(s, 30 * 86400);
    expect(performance.now() - t0).toBeLessThan(2000);
    expect(s.nightTime).toBeCloseTo(8 * 3600, 3);
    expect(rep.seconds).toBeCloseTo(8 * 3600, 3);
    expect(rep.segments).toBeLessThanOrEqual(2200);
  });

  it('offline disabled in settings grants nothing', () => {
    const s = tuned([2, 3]);
    s.settings.offline = false;
    catchUp(s, 3600);
    expect(s.lumen.toNumber()).toBe(0);
  });
});
