import { describe, it, expect } from 'vitest';
import { newGame } from '../src/engine/state';
import { crank } from '../src/engine/advance';
import { applyCommand, parseCommand } from '../src/engine/commands';
import { serialize } from '../src/engine/save';
import { tuned } from './helpers';
import { createCrankGovernor } from '../src/app/crankGovernor';

const strip = (str: string) => { const o = JSON.parse(str); delete o.events; return o; };

describe('batched crank', () => {
  it('n turns in one command equal n single turns before the Mainspring', () => {
    const a = newGame(3), b = newGame(3);
    expect(applyCommand(a, { c: 'crank', n: 25 })).toBe(true);
    for (let i = 0; i < 25; i++) crank(b);
    expect(strip(serialize(a))).toEqual(strip(serialize(b)));
    expect(a.beat).toBe(25);
    expect(a.stats.crankClicks).toBe(25);
  });
  it('after the Mainspring a batch still only runs 2 seconds ahead, and every turn is counted', () => {
    const s = tuned([1]);
    expect(crank(s, 50)).toBe(2);
    expect(s.beat).toBe(2);
    expect(s.stats.crankClicks).toBe(50);
    expect(applyCommand(s, { c: 'crank', n: 5 })).toBe(false); // already 2 s ahead
  });
  it('parses batch sizes from logs and rejects bad ones', () => {
    expect(parseCommand({ c: 'crank' })).toEqual({ c: 'crank' });
    expect(parseCommand({ c: 'crank', n: 12 })).toEqual({ c: 'crank', n: 12 });
    for (const n of [0, -1, 1.5, 1e6, '3']) expect(parseCommand({ c: 'crank', n })).toBeNull();
  });
});

/** Seeded jitter so the human-like tests are repeatable. */
function rng(seed: number) {
  return () => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) / 2 ** 31);
}

describe('crank governor', () => {
  it('counts a fast human burst in full and hands it over once', () => {
    const g = createCrankGovernor();
    const r = rng(1);
    let t = 1000;
    for (let i = 0; i < 25; i++) expect(g.press((t += 50 + r() * 60), true)).toBe('ok');
    expect(g.take()).toBe(25);
    expect(g.take()).toBe(0);
  });
  it('caps a flood of presses at about 20 a second after a burst of 30', () => {
    const g = createCrankGovernor();
    const r = rng(2);
    let t = 0;
    for (let i = 0; i < 2000; i++) g.press((t += 1 + r() * 4), true); // ~400 presses a second for ~5 s
    const n = g.take();
    expect(n).toBeGreaterThanOrEqual(30);
    expect(n).toBeLessThanOrEqual(30 + Math.ceil((t / 1000) * 20) + 1);
    expect(g.stats().dropped).toBe(2000 - n);
  });
  it('ignores clicks made by scripts', () => {
    const g = createCrankGovernor();
    for (let i = 0; i < 10; i++) expect(g.press(100 * i, false)).toBe('ignored');
    expect(g.take()).toBe(0);
    expect(g.stats().ignored).toBe(10);
  });
  it('slips for a few seconds when presses come at machine-regular intervals, then catches again', () => {
    const slips: { cv: number; meanMs: number }[] = [];
    const g = createCrankGovernor({ onSlip: (x) => slips.push(x) });
    let t = 0;
    const results = [];
    for (let i = 0; i < 40; i++) results.push(g.press((t += 50), true));
    expect(results).toContain('slipping');
    expect(slips).toHaveLength(1);
    expect(slips[0].meanMs).toBeCloseTo(50, 5);
    const before = g.take();
    expect(before).toBeLessThanOrEqual(31);
    expect(g.press((t += 50), true)).toBe('slipping');
    expect(g.take()).toBe(0);
    expect(g.press((t += 4000), true)).toBe('ok');
    expect(g.take()).toBe(1);
  });
  it('does not slip for human jitter or for slow steady clicking', () => {
    const g = createCrankGovernor();
    const r = rng(3);
    let t = 0;
    for (let i = 0; i < 200; i++) expect(g.press((t += 70 + r() * 40), true)).toBe('ok'); // 70–110 ms apart
    for (let i = 0; i < 60; i++) expect(g.press((t += 400), true)).toBe('ok'); // perfectly steady, but slow
    expect(g.stats().slips).toBe(0);
  });
});
