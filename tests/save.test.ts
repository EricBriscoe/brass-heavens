import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { newGame } from '../src/engine/state';
import { serialize, deserialize, exportString, importString } from '../src/engine/save';

describe('saves', () => {
  it('round-trips', () => {
    const s = newGame(42);
    s.lumen = new Decimal('1.5e420');
    s.codex['3:2'] = { insight: 1234, discovered: true };
    s.brightest = -Infinity;
    const back = deserialize(serialize(s));
    expect(back.lumen.eq(s.lumen)).toBe(true);
    expect(back.codex['3:2']).toEqual({ insight: 1234, discovered: true });
    expect(back.brightest).toBe(-Infinity);
    expect(serialize(back)).toBe(serialize(s));
  });
  it('export/import round-trips through a compressed string', () => {
    const s = newGame(7);
    s.stats.crankClicks = 99;
    const str = exportString(s);
    expect(str).not.toContain('{');
    expect(importString(str).stats.crankClicks).toBe(99);
  });
  it('garbage import throws', () => {
    expect(() => importString('not a save')).toThrow();
    expect(() => importString('')).toThrow();
  });
  it('a structurally invalid save throws', () => {
    expect(() => deserialize('{"version":1}')).toThrow();
    expect(() => deserialize('[]')).toThrow();
  });
  it('a save from a newer version is refused', () => {
    const raw = JSON.parse(serialize(newGame(1)));
    raw.version = 999;
    expect(() => deserialize(JSON.stringify(raw))).toThrow(/newer/);
  });
});

describe('damaged or crafted saves (security review)', () => {
  const withDepth = (depth: unknown) => {
    const raw = JSON.parse(serialize(newGame(1)));
    raw.works.depth = depth;
    return JSON.stringify(raw).replace('"depth":"INF"', '"depth":{"$n":"Infinity"}');
  };
  it('rejects a gear-train depth outside the game', () => {
    expect(() => deserialize(withDepth(50))).toThrow('Save is damaged');
    expect(() => deserialize(withDepth('INF'))).toThrow('Save is damaged');
    expect(() => deserialize(withDepth(2.5))).toThrow('Save is damaged');
  });
});
