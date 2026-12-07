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
