/**
 * Save fixtures for the Rust engine port: saves made by the TypeScript engine (fresh, mid-game,
 * late-game, odd but loadable ones) with what the TypeScript loader makes of them, and broken
 * saves with the errors it throws. crates/engine/tests/save_fixtures.rs checks the Rust loader
 * against them.
 *
 * Run: npx vite-node scripts/fixtures/saves.ts
 */
import { writeFileSync } from 'node:fs';
import Decimal from 'break_infinity.js';
import { newGame, type GameState } from '../../src/engine/state';
import { serialize, deserialize, exportString, importString } from '../../src/engine/save';
import { advanceTime } from '../../src/engine/advance';
import { applyCommand } from '../../src/engine/commands';
import { autoBuy } from '../../src/engine/automation';
import { harmonize } from '../../src/engine/harmonist';
import '../../src/engine/journalHooks';
import { engage } from '../../src/engine/actions';
import { dawn } from '../../src/engine/prestige';
import { NODES } from '../../src/engine/content/firmament';

const OUT = 'crates/engine/tests/fixtures/saves.json';

function buyAll(s: GameState): void {
  for (let k = 0; k < 40; k++) {
    let any = false;
    for (const item of [{ kind: 'mainspring' }, { kind: 'prime3' }, { kind: 'depth' }, { kind: 'escapement' }] as const)
      if (applyCommand(s, { c: 'buy', item })) any = true;
    s.halls.forEach((h, hall) => {
      const sphere = h.spheres.findIndex((x) => !x.owned);
      if (h.owned && sphere >= 0 && applyCommand(s, { c: 'buy', item: { kind: 'sphere', hall, sphere } })) any = true;
    });
    if (!any) break;
  }
  applyCommand(s, { c: 'buyAllMass' });
}

function retune(s: GameState): void {
  s.halls.forEach((h, i) => { if (h.owned && h.spheres.some((x) => x.owned)) harmonize(s, i, 600, 'income', 300); });
  engage(s);
}

function mid(): GameState {
  const s = newGame(2024);
  for (const id of ['g.third', 'e.spring1', 'l.senarius', 'g.fifth', 'f.heavy1', 'a.apprentice', 'f.head1', 'e.comet', 'a.vigil']) s.nodes[id] = true;
  s.lumen = new Decimal(1e7);
  buyAll(s);
  retune(s);
  advanceTime(s, 1800, { onSegment: autoBuy });
  s.flags.dawnOpen = true;
  dawn(s, 'three');
  s.lumen = new Decimal(5e6);
  buyAll(s);
  retune(s);
  advanceTime(s, 900, { onSegment: autoBuy });
  s.savedAt = 1765000000000;
  s.settings.notation = 'engineering';
  s.journalSeen = 3;
  return s;
}

function late(): GameState {
  const s = newGame(99);
  for (const n of NODES) s.nodes[n.id] = true;
  for (const h of s.halls) h.owned = true;
  for (const a of ['p11', 'p13', 'lim12', 'lim16', 'memory', 'sympathy', 'perpetual', 'cartography']) s.axioms[a] = true;
  s.precessions = 4; s.age = 5; s.polestars = 12; s.polestarsTotal = 220; s.dawns = 40; s.night = 41;
  s.vigilsDone = { three: true, silence: true, long: true, fog: true };
  s.lumen = new Decimal('1.5e420');
  buyAll(s);
  retune(s);
  advanceTime(s, 3600, { onSegment: autoBuy });
  s.flags.dawnOpen = true;
  s.brightest = 61.25; // a big Dawn: the sky fills to its 1500 stars
  dawn(s, 'fog');
  s.lumen = new Decimal('2.5e300');
  buyAll(s);
  retune(s);
  advanceTime(s, 1200, { onSegment: autoBuy });
  s.auto = { ...s.auto, harmonist: true, harmonistGoal: 'bright', dawn: true, dawnMinStarlight: 250 };
  s.settings = { ...s.settings, reducedMotion: 'on', textScale: 1.25, muted: false, volume: 0.35 };
  return s;
}

const states: [string, GameState][] = [['fresh', newGame(42)], ['mid', mid()], ['late', late()]];

/** Loadable saves that are not exactly what serialize writes. */
function odd(): [string, string][] {
  const base = JSON.parse(serialize(newGame(5)));
  const out: [string, string][] = [];
  const edit = (name: string, f: (o: any) => void) => { const o = structuredClone(base); f(o); out.push([name, JSON.stringify(o)]); };
  edit('old save missing keys', (o) => { delete o.lumenNight; delete o.night; delete o.stats.lumenTotal; delete o.settings; o.works = { depth: 3 }; });
  edit('numbers as numbers', (o) => { o.lumen = 12345.5; o.lumenNight = 77; o.seed = 4294967295; });
  edit('infinite and NaN numbers', (o) => { o.lumen = 'Infinity'; o.savedAt = { $n: 'NaN' }; o.cometAt = { $n: '-Infinity' }; });
  edit('short gears padded', (o) => { o.works.depth = 4; o.halls[0].spheres[0].gears = [2]; o.halls[2].spheres[9].draftGears = []; });
  edit('null lumenNight', (o) => { o.lumenNight = null; o.stats.lumenTotal = null; });
  edit('vigil and records', (o) => { o.vigil = 'long'; o.nodes = { 'g.third': true, 'e.comet': true }; o.journal = { crank: 1, first: 2 }; o.codex = { '3:2': { insight: 1e30, discovered: true } }; });
  return out;
}

/** Broken saves and what the TypeScript loader throws for each. */
function broken(): [string, string][] {
  const base = JSON.parse(serialize(newGame(6)));
  const out: [string, string][] = [['not json', '{"version":1,'], ['array', '[]'], ['string version', '{"version":"1"}'], ['bare version', '{"version":1}']];
  const edit = (name: string, f: (o: any) => void) => { const o = structuredClone(base); f(o); out.push([name, JSON.stringify(o)]); };
  edit('newer', (o) => { o.version = 2; });
  edit('older', (o) => { o.version = 0; });
  for (const k of ['lumen', 'halls', 'works', 'codex', 'stats', 'seed']) edit(`missing ${k}`, (o) => { delete o[k]; });
  edit('three halls', (o) => { o.halls.pop(); });
  edit('nine spheres', (o) => { o.halls[3].spheres.pop(); });
  edit('hall null', (o) => { o.halls[1] = null; });
  edit('lumen bool', (o) => { o.lumen = true; });
  edit('lumen text', (o) => { o.lumen = 'lots'; });
  edit('lumen NaN', (o) => { o.lumen = 'NaN'; });
  edit('lumen bad exponent', (o) => { o.lumen = '1.5ex'; });
  edit('lumenNight object', (o) => { o.lumenNight = {}; });
  edit('lumenTotal NaN number', (o) => { o.stats.lumenTotal = { $n: 'NaN' }; });
  edit('gears missing', (o) => { delete o.halls[0].spheres[4].gears; });
  edit('massLevel text', (o) => { o.halls[2].spheres[1].massLevel = '3'; });
  for (const d of [50, 8, 0, -1, 2.5, '3', null, 1e300]) edit(`depth ${JSON.stringify(d)}`, (o) => { o.works.depth = d; });
  edit('depth Infinity', (o) => { o.works.depth = { $n: 'Infinity' }; });
  edit('depth 50 and lumen text', (o) => { o.works.depth = 50; o.lumen = 'lots'; });
  return out;
}

function load(str: string): { canonical?: string; error?: string } {
  try { return { canonical: serialize(deserialize(str)) }; } catch (e) { return { error: (e as Error).message }; }
}

const saves = states.map(([name, s]) => {
  const save = serialize(s);
  const back = deserialize(save);
  if (serialize(back) !== save) throw new Error(`${name} does not round-trip`);
  const exp = exportString(back);
  if (serialize(importString(exp)) !== save) throw new Error(`${name} export does not round-trip`);
  return { name, save, canonical: save, export: exp };
});
for (const [name, save] of odd()) {
  const r = load(save);
  if (r.error) throw new Error(`${name}: ${r.error}`);
  saves.push({ name, save, canonical: r.canonical!, export: exportString(deserialize(save)) });
}
const errors = broken().map(([name, input]) => ({ name, input, error: load(input).error ?? null }));
const imports = [
  { name: 'garbage', input: 'not a save', error: '' },
  { name: 'empty', input: '', error: '' },
  { name: 'bad body', input: 'BH1:!!!!', error: '' },
  { name: 'padded', input: `  \n${saves[0].export}\t `, error: '' },
].map((x) => { try { importString(x.input); return { ...x, error: null }; } catch (e) { return { ...x, error: (e as Error).message }; } });

writeFileSync(OUT, JSON.stringify({ saves, errors, imports }, null, 1));
for (const s of saves) console.log(`${s.name.padEnd(26)} ${String(s.save.length).padStart(7)} chars`);
for (const e of [...errors, ...imports]) console.log(`${e.name.padEnd(26)} ${e.error}`);
