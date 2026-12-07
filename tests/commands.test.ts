import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { newGame } from '../src/engine/state';
import { applyCommand, parseCommand, type Command } from '../src/engine/commands';
import { serialize } from '../src/engine/save';
import { advanceTime, crank } from '../src/engine/advance';
import { buy, setDraftPeriod, engage } from '../src/engine/actions';

const strip = (str: string) => { const o = JSON.parse(str); delete o.events; return o; };

describe('commands', () => {
  it('a recorded command list replays to the same state as calling the engine directly', () => {
    const a = newGame(7);
    const b = newGame(7);
    const log: Command[] = [];
    const run = (cmd: Command) => { log.push(cmd); expect(applyCommand(a, cmd)).toBe(true); };
    for (let i = 0; i < 20; i++) run({ c: 'crank' });
    run({ c: 'buy', item: { kind: 'mainspring' } });
    // The same, by hand, on b.
    for (let i = 0; i < 20; i++) crank(b);
    buy(b, { kind: 'mainspring' });
    advanceTime(a, 120); advanceTime(b, 120);
    run({ c: 'buy', item: { kind: 'sphere', hall: 0, sphere: 1 } });
    buy(b, { kind: 'sphere', hall: 0, sphere: 1 });
    run({ c: 'setDraftPeriod', h: 0, i: 1, p: 2 });
    setDraftPeriod(b, 0, 1, 2);
    run({ c: 'engage' });
    engage(b);
    advanceTime(a, 60); advanceTime(b, 60);
    expect(strip(serialize(a))).toEqual(strip(serialize(b)));
    // And a fresh game fed the JSON log gives the same result.
    const c = newGame(7);
    const wire = JSON.parse(JSON.stringify(log)) as unknown[];
    let k = 0;
    for (const raw of wire) {
      const cmd = parseCommand(raw)!;
      expect(cmd).not.toBeNull();
      applyCommand(c, cmd);
      k++;
      if (k === 21) advanceTime(c, 120);
      if (k === 24) advanceTime(c, 60);
    }
    expect(strip(serialize(c))).toEqual(strip(serialize(a)));
  });

  it('rejects malformed commands and changes nothing', () => {
    const s = newGame(3);
    s.lumen = new Decimal(1e6);
    const before = serialize(s);
    for (const raw of [
      null, 42, 'engage', {}, { c: 'nope' },
      { c: 'buy' }, { c: 'buy', item: { kind: 'sphere', hall: 9, sphere: 1 } }, { c: 'buy', item: { kind: 'mass', hall: 0, sphere: -1 } },
      { c: 'setGear', h: 0, i: 0, slot: 0, p: 4 }, { c: 'setGear', h: 0, i: 99, slot: 0, p: 2 }, { c: 'setGear', h: 0, i: 0, slot: 0.5, p: 2 },
      { c: 'setDraftPeriod', h: 0, i: 0, p: 'x' }, { c: 'toggleMount', h: 4, i: 0 },
      { c: 'applyPeriods', h: 0, idx: [0], periods: [] }, { c: 'applyPeriods', h: 0, idx: [12], periods: [1] },
      { c: 'auto', key: 'mass', value: 'yes' }, { c: 'auto', key: '__proto__', value: true },
      { c: 'buyNode', id: 7 }, { c: 'startVigil', id: {} },
    ]) {
      const cmd = parseCommand(raw);
      if (cmd) expect(applyCommand(s, cmd)).toBe(false);
    }
    expect(serialize(s)).toBe(before);
  });

  it('buyAllMass spends evenly, cheapest level first', () => {
    const s = newGame(1);
    s.works.mainspring = true;
    s.halls[0].spheres[1].owned = true;
    s.halls[0].spheres[1].draftMounted = true;
    s.lumen = new Decimal(5000);
    expect(applyCommand(s, { c: 'buyAllMass' })).toBe(true);
    const [a, b] = [s.halls[0].spheres[0].massLevel, s.halls[0].spheres[1].massLevel];
    expect(a).toBeGreaterThan(0);
    expect(b).toBeGreaterThan(0);
    expect(s.lumen.lt(5000)).toBe(true);
  });
});
