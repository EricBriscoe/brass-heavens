import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { newGame } from '../src/engine/state';
import { tempo, costOf, massOf, limit, primesFor, periodsAvailable } from '../src/engine/derived';
import { buy, setGear, toggleMount, validateDraft, engage, setDraftPeriod, buyMax } from '../src/engine/actions';

const rich = (s: ReturnType<typeof newGame>) => { s.lumen = new Decimal('1e30'); return s; };

describe('new game', () => {
  it('starts with Copper mounted at period 1 and nothing else', () => {
    const s = newGame(1);
    expect(s.lumen.eq(0)).toBe(true);
    expect(s.halls[0].spheres[0]).toMatchObject({ owned: true, mounted: true, gears: [1] });
    expect(s.halls[0].spheres[1].owned).toBe(false);
    expect(s.works).toMatchObject({ mainspring: false, escapement: 0, depth: 1, prime3: false });
    expect(tempo(s)).toBe(0);
    expect(limit(s)).toBe(4);
    expect(primesFor(s, 0)).toEqual([2]);
  });
});

describe('economy matches spec section 7', () => {
  it('costs', () => {
    const s = newGame(1);
    expect(costOf(s, { kind: 'mainspring' }).toNumber()).toBe(15);
    expect(costOf(s, { kind: 'escapement' }).toNumber()).toBe(100);
    s.works.escapement = 1;
    expect(costOf(s, { kind: 'escapement' }).toNumber()).toBe(400);
    expect(costOf(s, { kind: 'sphere', hall: 0, sphere: 1 }).toNumber()).toBe(100);
    expect(costOf(s, { kind: 'sphere', hall: 0, sphere: 2 }).toNumber()).toBe(8000);
    expect(costOf(s, { kind: 'sphere', hall: 0, sphere: 5 }).toNumber()).toBe(2e10);
    expect(costOf(s, { kind: 'mass', hall: 0, sphere: 0 }).toNumber()).toBe(10);
    expect(costOf(s, { kind: 'mass', hall: 0, sphere: 1 }).toNumber()).toBe(20);
    s.halls[0].spheres[0].massLevel = 1;
    expect(costOf(s, { kind: 'mass', hall: 0, sphere: 0 }).toNumber()).toBeCloseTo(12, 9);
    expect(costOf(s, { kind: 'depth' }).toNumber()).toBe(4000);
    expect(costOf(s, { kind: 'prime3' }).toNumber()).toBe(15000);
  });
  it('mass doubles every 25 levels', () => {
    const s = newGame(1);
    const tin = s.halls[0].spheres[1];
    expect(massOf(s, 0, 1)).toBeCloseTo(3, 9);
    tin.massLevel = 24;
    expect(massOf(s, 0, 1)).toBeCloseTo(75, 9);
    tin.massLevel = 25;
    expect(massOf(s, 0, 1)).toBeCloseTo(156, 9);
  });
  it('tempo is 1.2x per escapement level and caps at 24 levels', () => {
    const s = rich(newGame(1));
    expect(buy(s, { kind: 'mainspring' })).toBe(true);
    expect(tempo(s)).toBe(1);
    buy(s, { kind: 'escapement' });
    buy(s, { kind: 'escapement' });
    expect(tempo(s)).toBeCloseTo(1.44, 9);
    s.works.escapement = 24;
    expect(buy(s, { kind: 'escapement' })).toBe(false);
  });
});

describe('buying', () => {
  it('fails without Lumen and deducts on success', () => {
    const s = newGame(1);
    expect(buy(s, { kind: 'mainspring' })).toBe(false);
    s.lumen = new Decimal(20);
    expect(buy(s, { kind: 'mainspring' })).toBe(true);
    expect(s.lumen.toNumber()).toBe(5);
  });
  it('a sphere needs a free period: Iron is blocked at depth 1 until depth 2', () => {
    const s = rich(newGame(1));
    expect(buy(s, { kind: 'sphere', hall: 0, sphere: 1 })).toBe(true);
    expect(periodsAvailable(s, 0)).toBe(2);
    expect(buy(s, { kind: 'sphere', hall: 0, sphere: 2 })).toBe(false);
    buy(s, { kind: 'depth' });
    expect(buy(s, { kind: 'sphere', hall: 0, sphere: 2 })).toBe(true);
  });
  it('a bought sphere joins the draft on a free period, not the live tuning', () => {
    const s = rich(newGame(1));
    buy(s, { kind: 'sphere', hall: 0, sphere: 1 });
    const tin = s.halls[0].spheres[1];
    expect(tin.mounted).toBe(false);
    expect(tin.draftMounted).toBe(true);
    expect(tin.draftGears).toEqual([2]);
  });
  it('buyMax buys as many mass levels as affordable', () => {
    const s = newGame(1);
    s.lumen = new Decimal(10 + 12 + 14.4 + 1);
    expect(buyMax(s, { kind: 'mass', hall: 0, sphere: 0 })).toBe(3);
    expect(s.halls[0].spheres[0].massLevel).toBe(3);
    expect(s.lumen.toNumber()).toBeCloseTo(1, 6);
  });
});

describe('draft and engage', () => {
  it('validateDraft reports a shared period', () => {
    const s = rich(newGame(1));
    buy(s, { kind: 'sphere', hall: 0, sphere: 1 });
    setGear(s, 0, 1, 0, 1);
    expect(validateDraft(s).join(' ')).toMatch(/share period 1/);
  });
  it('validateDraft reports a locked prime', () => {
    const s = rich(newGame(1));
    buy(s, { kind: 'sphere', hall: 0, sphere: 1 });
    setGear(s, 0, 1, 0, 3);
    expect(validateDraft(s).join(' ')).toMatch(/3-gear/);
  });
  it('validateDraft reports a Vigil rule break (Silence forbids 2-gears)', () => {
    const s = rich(newGame(1));
    s.vigil = 'silence';
    s.works.prime3 = true;
    buy(s, { kind: 'sphere', hall: 0, sphere: 1 });
    expect(validateDraft(s).join(' ')).toMatch(/Silence/);
    setGear(s, 0, 1, 0, 3);
    expect(validateDraft(s)).toEqual([]);
  });
  it('engage applies the draft and resets the beat', () => {
    const s = rich(newGame(1));
    buy(s, { kind: 'sphere', hall: 0, sphere: 1 });
    s.beat = 17;
    expect(engage(s)).toBe(true);
    expect(s.beat).toBe(0);
    expect(s.halls[0].spheres[1]).toMatchObject({ mounted: true, gears: [2] });
    expect(s.engagesThisNight).toBe(1);
  });
  it('engage refuses an invalid draft and leaves state alone', () => {
    const s = rich(newGame(1));
    buy(s, { kind: 'sphere', hall: 0, sphere: 1 });
    setGear(s, 0, 1, 0, 1);
    s.beat = 17;
    expect(engage(s)).toBe(false);
    expect(s.beat).toBe(17);
  });
  it('setDraftPeriod factors the period into gears', () => {
    const s = rich(newGame(1));
    s.works.depth = 3;
    s.works.prime3 = true;
    for (const sp of s.halls[0].spheres) { sp.gears = [1, 1, 1]; sp.draftGears = [1, 1, 1]; }
    expect(setDraftPeriod(s, 0, 0, 12)).toBe(true);
    expect(s.halls[0].spheres[0].draftGears).toEqual([2, 2, 3]);
    expect(setDraftPeriod(s, 0, 0, 16)).toBe(false);
  });
  it('unmounting in the draft is allowed and frees the period', () => {
    const s = rich(newGame(1));
    buy(s, { kind: 'sphere', hall: 0, sphere: 1 });
    toggleMount(s, 0, 0);
    expect(s.halls[0].spheres[0].draftMounted).toBe(false);
    expect(validateDraft(s)).toEqual([]);
  });
});
