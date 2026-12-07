import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { newGame, type GameState } from '../src/engine/state';
import { startVigil } from '../src/engine/prestige';
import { vigilBroken } from '../src/engine/actions';
import { advanceTime, catchUp } from '../src/engine/advance';
import { afterSegment } from '../src/engine/milestones';
import { cometCatch, autoDawnAllowed, autoHarmonistAllowed, autoEngageAllowed } from '../src/engine/automation';
import { setDraftPeriod, engage } from '../src/engine/actions';
import { tuned } from './helpers';

function readyForVigil(): GameState {
  const s = newGame(11);
  s.dawns = 3;
  s.flags.dawnOpen = true;
  for (const n of ['g.third', 'g.fifth', 'f.head1', 'f.head2', 'a.vigil']) s.nodes[n] = true;
  return s;
}

describe('review #2: Vigils begin on a tuning that keeps their rule', () => {
  for (const id of ['silence', 'three', 'long', 'strangers']) {
    it(`${id}, with Head Start II`, () => {
      const s = readyForVigil();
      expect(startVigil(s, id)).toBe(true);
      expect(s.vigil).toBe(id);
      expect(vigilBroken(s)).toBe(false);
      expect(s.halls[0].spheres.some((x) => x.mounted)).toBe(true);
    });
  }
  it('a chord sounded while the running tuning breaks the rule does not keep the Vigil', () => {
    const s = tuned([1, 2, 3, 4, 6]);
    s.vigil = 'three'; // five spheres mounted: breaks Three
    s.halls[0].spheres.forEach((x) => (x.massLevel = 400));
    for (let k = 0; k < 50; k++) { advanceTime(s, 60); afterSegment(s); }
    expect(s.brightest).toBeGreaterThan(8);
    expect(s.vigilsDone.three).toBeUndefined();
  });
});

describe('review #3: automation keeps Vigil rules', () => {
  it('the Comet-catcher never spends The Still Hand’s Engages', () => {
    const s = tuned([8, 9]);
    s.nodes['e.comet'] = s.nodes['a.comet'] = true;
    s.vigil = 'still';
    s.cometAt = 100;
    for (let i = 0; i < 1100; i++) { cometCatch(s); advanceTime(s, 0.1); }
    expect(s.engagesThisNight).toBe(0);
  });
  it('Auto-Dawn waits while a Vigil is unkept', () => {
    const s = newGame(1);
    s.nodes['a.dawn'] = true;
    s.auto.dawn = true;
    expect(autoDawnAllowed(s)).toBe(true);
    s.vigil = 'long';
    expect(autoDawnAllowed(s)).toBe(false);
    s.vigilsDone.long = true;
    expect(autoDawnAllowed(s)).toBe(true);
  });
  it('the Harmonist stays out of Fog and does not engage during The Still Hand', () => {
    const s = newGame(1);
    expect(autoHarmonistAllowed(s)).toBe(true);
    expect(autoEngageAllowed(s)).toBe(true);
    s.vigil = 'fog';
    expect(autoHarmonistAllowed(s)).toBe(false);
    s.vigil = 'still';
    expect(autoEngageAllowed(s)).toBe(false);
  });
});

describe('review #6: catch-up does not run automation thousands of times', () => {
  it('a seven-day catch-up calls the automation hook at most 200 times and finishes', () => {
    const s = tuned([2, 3, 4, 6, 12]);
    s.nodes['e.comet'] = true;
    s.axioms.perpetual = true;
    let calls = 0;
    const t0 = performance.now();
    const rep = catchUp(s, 7 * 86400, () => { calls++; });
    const ms = performance.now() - t0;
    expect(rep.seconds).toBeGreaterThan(0);
    expect(calls).toBeLessThanOrEqual(200);
    expect(calls).toBeGreaterThan(10);
    console.log(`7-day catch-up: ${rep.segments} segments, ${calls} automation calls, ${ms.toFixed(0)} ms`);
  });
});

describe('review #4: a tuning can be restarted to time a comet', () => {
  it('engage works with an unchanged draft and restarts the cycle', () => {
    const s = tuned([8, 9]);
    advanceTime(s, 30);
    expect(s.beat).toBeGreaterThan(0);
    expect(engage(s)).toBe(true);
    expect(s.beat).toBe(0);
    void setDraftPeriod; void Decimal;
  });
});
