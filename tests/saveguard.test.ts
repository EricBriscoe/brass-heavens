import { describe, it, expect } from 'vitest';
import { createSaveGuard } from '../src/app/saveguard';
import { safeLoop } from '../src/app/safeloop';

function memStorage() {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k) };
}

describe('review #1: a stale tab never overwrites a newer save', () => {
  it('a tab that wakes after another tab saved may not write', () => {
    const store = memStorage();
    const a = createSaveGuard(store, 'w', 'tab-a');
    a.claim(); // A loads
    expect(a.canWrite()).toBe(true);
    a.wrote();
    // A freezes. B opens, loads what A saved, and plays.
    const b = createSaveGuard(store, 'w', 'tab-b');
    b.claim();
    expect(b.canWrite()).toBe(true);
    b.wrote();
    b.wrote();
    // A wakes and tries to save.
    expect(a.canWrite()).toBe(false);
    expect(b.canWrite()).toBe(true);
  });
  it('taking over re-claims the latest save', () => {
    const store = memStorage();
    const a = createSaveGuard(store, 'w', 'tab-a');
    const b = createSaveGuard(store, 'w', 'tab-b');
    a.claim(); a.wrote();
    b.claim(); b.wrote();
    expect(a.canWrite()).toBe(false);
    a.claim(); // A reloads the save from storage
    expect(a.canWrite()).toBe(true);
    a.wrote();
    expect(b.canWrite()).toBe(false);
  });
});

describe('review #8: one exception does not stop the game loop', () => {
  it('keeps scheduling frames after a throw, and reports it', () => {
    const queue: ((t: number) => void)[] = [];
    const errors: unknown[] = [];
    let n = 0;
    safeLoop((t) => { n++; if (t === 2) throw new Error('boom'); }, (cb) => void queue.push(cb), (e) => errors.push(e));
    for (let t = 1; t <= 5; t++) queue.shift()!(t);
    expect(n).toBe(5);
    expect(errors).toHaveLength(1);
  });
});
