import { describe, it, expect } from 'vitest';
import { newGame } from '../src/engine/state';
import { crank, advanceTime } from '../src/engine/advance';
import { checkJournal } from '../src/engine/journalHooks';
import { JOURNAL } from '../src/engine/content/journal';

describe('journal', () => {
  it('has about thirty pages with unique ids', () => {
    expect(JOURNAL.length).toBeGreaterThanOrEqual(28);
    expect(new Set(JOURNAL.map((p) => p.id)).size).toBe(JOURNAL.length);
  });
  it('the first crank opens page I once, and nothing else', () => {
    const s = newGame(1);
    crank(s);
    advanceTime(s, 0.01);
    expect(s.journal.crank).toBe(1);
    expect(Object.keys(s.journal)).toEqual(['crank']);
    const n = s.events.filter((e) => e.t === 'journal').length;
    checkJournal(s);
    expect(s.events.filter((e) => e.t === 'journal').length).toBe(n);
  });
  it('every trigger runs on a fresh game without throwing', () => {
    const s = newGame(2);
    for (const p of JOURNAL) expect(() => p.when(s)).not.toThrow();
  });
});
