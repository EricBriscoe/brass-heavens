// Generates crates/admin/tests/fixtures/describe.json: the dashboard's log lines the Rust describe() must match.
// Run: npx vite-node scripts/fixtures/describe.ts
import { writeFileSync, mkdirSync } from 'node:fs';
import { describe } from '../../src/admin/describe';

const J = JSON.stringify;
const raw: [string, string | null][] = [
  // Not JSON objects: shown as they came.
  ['act', null], ['act', ''], ['act', 'null'], ['ev', '7'], ['ui', '"text"'], ['act', '[1,2]'], ['err', '{not json'], ['act', 'true'],
  // Numbers JSON wrote with a fraction that JS drops.
  ['act', '{"c":"auto","key":"engage","value":1.0}'], ['ui', '{"what":"setting","key":"volume","value":0.50}'],
  ['act', '{"c":"mystery","x":1.0,"y":[1,2.5,"a"],"z":{"q":null}}'],
];
const acts: Record<string, unknown>[] = [
  { c: 'crank' }, { c: 'crank', n: 7 }, { c: 'crank', n: 3, moved: 2, ms: 1234 }, { c: 'crank', n: 1, moved: 0, ms: 0 }, { c: 'crank', ms: '2500' }, { c: 'crank', moved: null },
  { c: 'buy', item: { kind: 'sphere', hall: 0, sphere: 2 } }, { c: 'buy', item: { kind: 'mass', hall: 1, sphere: 9 }, src: 'auto' },
  { c: 'buy', item: { kind: 'gear', id: 'g.third' } }, { c: 'buy', item: { kind: 'works' } }, { c: 'buy' }, { c: 'buy', item: 'odd' }, { c: 'buy', item: { kind: 'sphere', hall: 9, sphere: -1 } },
  { c: 'buyMax', item: { kind: 'sphere', hall: 3, sphere: 0 } }, { c: 'buyMax', item: { kind: 'sphere', hall: '2', sphere: 1.5 }, src: 'auto' },
  { c: 'buyAllMass' }, { c: 'buyAllMass', src: 'auto' }, { c: 'buyAllMass', src: 'player' },
  { c: 'setGear', h: 0, i: 4, slot: 0, p: 3 }, { c: 'setGear', h: 2, i: 1, slot: 'x', p: 5 }, { c: 'setGear' },
  { c: 'setDraftPeriod', h: 1, i: 0, p: 12 }, { c: 'toggleMount', h: 0, i: 5 },
  { c: 'applyPeriods', h: 0, periods: [1, 2, 3, 4.5] }, { c: 'applyPeriods', h: 7, periods: 5 }, { c: 'applyPeriods', h: 1, periods: [], src: 'auto' },
  { c: 'engage' }, { c: 'engage', src: 'auto' }, { c: 'queueEngage', on: true }, { c: 'queueEngage', on: 0, src: 'auto' },
  { c: 'resetDraft' }, { c: 'dawn' }, { c: 'dawn', src: 'auto' }, { c: 'startVigil', id: 'v.silence' }, { c: 'buyNode', id: 'g.fifth' }, { c: 'precess' },
  { c: 'buyHall', h: 2 }, { c: 'buyHall', h: 'z' }, { c: 'buyAxiom', id: 'lim16' },
  { c: 'auto', key: 'buyMass', value: true }, { c: 'auto', key: 'dawnAt', value: { mult: 2.5, on: false } }, { c: 'auto', key: 'x' }, { c: 'auto', key: 's', value: 'a"b\u0001\n' },
  { c: 'weird', n: 1e21, m: 1e-7, s: 'é😀' }, { c: 'weird', long: 'x'.repeat(300) },
];
for (const a of acts) raw.push(['act', J(a)]);
const others: [string, Record<string, unknown>][] = [
  ['milestone', { id: 'res1', play: 125 }], ['milestone', { id: 'ended', play: 9e4, late: true }], ['milestone', { id: 'unknown' }], ['milestone', { id: 'six', late: 0 }],
  ['ev', { t: 'comet' }], ['ev', { t: 'comet', id: 'c1', caught: true }], ['ev', { t: 'comet', caught: false }], ['ev', { t: 'level', key: 'res.3:2', level: 4 }], ['ev', { t: 'x', level: 0, caught: null }],
  ['ui', { what: 'tab', tab: 'Works' }], ['ui', { what: 'setting', key: 'notation', value: 'named' }], ['ui', { what: 'return', away: 3725 }], ['ui', { what: 'return', away: '90' }], ['ui', {}],
  ['flag', { what: 'crank-rhythm', meanMs: 50, cv: 0.0123 }], ['flag', { what: 'crank-untrusted' }], ['flag', { what: 'x', meanMs: 33, cv: 'bad' }],
  ['err', { where: 'frame', msg: 'boom <b>x</b>' }], ['err', {}],
  ['session', { build: 'abc123' }], ['session', {}], ['snap', { reason: 'periodic' }],
  ['metric', { play: 1, lumen: 2.5 }], ['other', { a: 1 }], ['dropped', { n: 3, bytes: 20000 }],
];
for (const [k, d] of others) raw.push([k, J(d)]);

const cases = raw.map(([k, data]) => ({ k, data, s: describe(k, data) }));
mkdirSync('crates/admin/tests/fixtures', { recursive: true });
writeFileSync('crates/admin/tests/fixtures/describe.json', J(cases, null, 0).replace(/},{/g, '},\n{') + '\n');
console.log(`${cases.length} describe cases`);
