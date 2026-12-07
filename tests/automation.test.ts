import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { newGame } from '../src/engine/state';
import { autoBuy } from '../src/engine/automation';
import { catchUp } from '../src/engine/advance';
import { tuned } from './helpers';

describe('automation', () => {
  it('does nothing without the Automaton stars', () => {
    const s = newGame(1);
    s.works.mainspring = true;
    s.lumen = new Decimal(1e6);
    autoBuy(s);
    expect(s.lumen.toNumber()).toBe(1e6);
  });
  it('Apprentice buys mass only while a level costs at most a quarter of the Lumen', () => {
    const s = newGame(1);
    s.nodes['a.apprentice'] = true;
    s.lumen = new Decimal(100);
    autoBuy(s);
    const lv = s.halls[0].spheres[0].massLevel;
    expect(lv).toBeGreaterThan(0);
    // the next level must cost more than 25% of what is left
    expect(10 * 1.2 ** lv).toBeGreaterThan(0.25 * s.lumen.toNumber());
  });
  it('Journeyman buys the mainspring, spheres and depth before mass', () => {
    const s = newGame(1);
    s.nodes['a.apprentice'] = s.nodes['a.journeyman'] = true;
    s.lumen = new Decimal(150);
    autoBuy(s);
    expect(s.works.mainspring).toBe(true);
    expect(s.halls[0].spheres[1].owned).toBe(true);
  });
  it('auto-buyers run during offline catch-up', () => {
    const s = tuned([1]);
    s.nodes['a.apprentice'] = true;
    catchUp(s, 3600, autoBuy);
    expect(s.halls[0].spheres[0].massLevel).toBeGreaterThan(5);
  });
});

import { cometCatch } from '../src/engine/automation';
import { advanceTime } from '../src/engine/advance';

describe('Comet-catcher', () => {
  it('re-engages so a Grand Conjunction lands inside the comet window', () => {
    const s = tuned([8, 9]); // L = 72 beats at tempo 1: natural GCs at 72, 144...
    s.nodes['e.comet'] = s.nodes['a.comet'] = true;
    s.cometAt = 100; // window [100, 103): no natural GC there
    let caught = false;
    for (let i = 0; i < 1100; i++) {
      cometCatch(s);
      advanceTime(s, 0.1);
      if (s.events.some((e) => e.t === 'comet' && e.caught)) caught = true;
    }
    expect(caught).toBe(true);
  });
  it('leaves an edited draft alone', () => {
    const s = tuned([8, 9]);
    s.nodes['e.comet'] = s.nodes['a.comet'] = true;
    s.cometAt = 100;
    s.halls[0].spheres[1].draftGears = [3, 3, 3, 1, 1, 1];
    for (let i = 0; i < 1100; i++) { cometCatch(s); advanceTime(s, 0.1); }
    expect(s.engagesThisNight).toBe(0);
  });
});
