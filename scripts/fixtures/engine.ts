/**
 * Differential fixtures for the Rust engine port: seeded scenarios played on the TypeScript engine.
 * Each scenario records its starting save, then per tick the operations applied (commands, time,
 * catch-up, Harmonist runs, automation), what each returned, a digest of the state, and now and
 * then the whole state plus a probe of derived values. crates/engine/tests/scenarios.rs replays
 * the operations on the Rust engine and compares.
 *
 * Run: npx vite-node scripts/fixtures/engine.ts
 */
import { writeFileSync } from 'node:fs';
import { newGame, type GameState, type GameEvent } from '../../src/engine/state';
import { serialize, deserialize } from '../../src/engine/save';
import { advanceTime, catchUp, type AdvanceReport } from '../../src/engine/advance';
import { applyCommand, type Command } from '../../src/engine/commands';
import { autoBuy, cometCatch, autoDawnAllowed, autoEngageAllowed, autoHarmonistAllowed } from '../../src/engine/automation';
import { harmonize, suggestOneChange, tuningSignature, type Goal } from '../../src/engine/harmonist';
import '../../src/engine/journalHooks';
import {
  type BuyItem, blocker, costOf, tempo, limit, primesUnlocked, depthCap, has, period, periodsList, offlineCapSec,
  insightMult, cometMult, cometsOn, cometWindowSec, logGlobal, logG, mountsAllowed, periodsAvailable, strength, primesFor,
} from '../../src/engine/derived';
import { live } from '../../src/engine/live';
import { avgPerBeat } from '../../src/engine/tuning';
import { upcomingComets } from '../../src/engine/comets';
import { validateDraft, draftChanged, vigilBroken } from '../../src/engine/actions';
import {
  dawnGain, canDawn, polestarGain, canPrecess, nodeCost, nodeBlocker, greatChordCoverage,
} from '../../src/engine/prestige';
import { NODES } from '../../src/engine/content/firmament';
import { VIGILS } from '../../src/engine/content/vigils';
import { ALL_RES } from '../../src/engine/resonance';
import { mulberry32 } from '../../src/engine/math';

type Op = unknown[];
type Rng = () => number;

const OUT = 'crates/engine/tests/fixtures/scenarios.json';
const DIGESTS = 60; // digests per scenario (spread over its hours)
const FULLS = 4; // full snapshots per scenario, plus the last tick

const EVENT_TAGS = ['discover', 'level', 'gc', 'syzygy', 'comet', 'journal', 'vigil', 'dawnOpen', 'ended'];

function repSummary(r: AdvanceReport): unknown[] {
  return [r.seconds, r.beats, r.lumenLog, r.gcs, r.syzygies, r.comets, r.cometsCaught, r.discoveries.join(','), r.levels, r.segments];
}

/** Time steps report only their beats and Lumen (the rest shows in the state). */
function shortSummary(r: AdvanceReport): unknown[] {
  return [r.beats, r.lumenLog];
}

/** Run one operation and return what it gave back. Mirrored by `exec` in tests/scenarios.rs. */
function exec(s: GameState, op: Op): unknown {
  switch (op[0]) {
    case 'c': return applyCommand(s, op[1] as Command);
    case 'a': return shortSummary(advanceTime(s, op[1] as number, { onSegment: op[2] ? autoBuy : undefined, segmentSec: (op[3] as number | undefined) ?? undefined }));
    case 'u': return repSummary(catchUp(s, op[1] as number, op[2] ? autoBuy : undefined));
    case 'h': {
      const goal = op[3] === 'income' || op[3] === 'bright' ? op[3] : { insight: op[3] as string };
      const r = harmonize(s, op[1] as number, op[2] as number, goal as Goal, op[4] as number, mulberry32(op[5] as number));
      return [r.periods, r.score, r.evals];
    }
    case 'k': return cometCatch(s);
    case 'b': autoBuy(s); return null;
    case 's': { const r = suggestOneChange(s, op[1] as number); return r && [r.sphere, r.period, r.gain]; }
  }
  throw new Error(`unknown op ${String(op[0])}`);
}

function digest(s: GameState): unknown[] {
  let ins = 0, disc = 0;
  for (const r of Object.values(s.codex)) { ins += r.insight; if (r.discovered) disc++; }
  const tuning = s.halls.map((h) => h.spheres.map((x) => (x.mounted ? period(x.gears) : 0)).join('.')).join('|');
  return [
    s.lumen.toString(), s.beat, s.clock, s.nightTime, s.crankLead, s.beatFrac, s.brightest, s.vigilBest, s.brightestAge,
    s.brightestEver, s.starlight, s.polestars, s.night, s.dawns, s.precessions, s.engagesThisNight, ins, disc, s.cometIndex,
    s.cometAt, s.stats.gcs, s.stats.syzygies, s.stats.comets, s.stats.beats, s.ended, s.stars.length, tuning,
  ];
}

function eventJson(e: GameEvent): unknown {
  return e;
}

/** The save as an object, with the stars cut to their count and the last three. */
function full(s: GameState): unknown {
  const o = JSON.parse(serialize(s));
  o.stars = { n: s.stars.length, tail: o.stars.slice(-3) };
  return o;
}

function probeItems(s: GameState): BuyItem[] {
  const out: BuyItem[] = [{ kind: 'mainspring' }, { kind: 'escapement' }, { kind: 'depth' }, { kind: 'prime3' }];
  s.halls.forEach((h, hall) => {
    const next = h.spheres.findIndex((x) => !x.owned);
    if (next >= 0) out.push({ kind: 'sphere', hall, sphere: next });
    h.spheres.forEach((x, sphere) => { if (x.owned) out.push({ kind: 'mass', hall, sphere }); });
  });
  return out;
}

/** Derived values. Mirrored by `probe` in tests/scenarios.rs. */
function probe(s: GameState): unknown {
  const L = live(s);
  const items = probeItems(s);
  let st = 0;
  for (const r of ALL_RES) st += strength(s, r.key, 0) + strength(s, r.key, -1);
  return {
    dawnGain: dawnGain(s), canDawn: canDawn(s), polestarGain: polestarGain(s), canPrecess: canPrecess(s),
    tempo: tempo(s), limit: limit(s), primes: primesUnlocked(s), depthCap: depthCap(s), offlineCap: offlineCapSec(s),
    insightMult: insightMult(s), cometMult: cometMult(s), cometsOn: cometsOn(s), cometWindow: cometWindowSec(s),
    logGlobal: logGlobal(s), logG: [0, 1, 2, 3].map((h) => logG(s, h)), mounts: [0, 1, 2, 3].map((h) => mountsAllowed(s, h)),
    periodsAvail: [0, 1, 2, 3].map((h) => periodsAvailable(s, h)), primesFor: [0, 1, 2, 3].map((h) => primesFor(s, h)),
    periods0: periodsList(s, 0).length, strengthSum: st,
    items: items.map((it) => [JSON.stringify(it), costOf(s, it).toString(), blocker(s, it)]),
    nodes: NODES.map((n) => [nodeCost(s, n.id), nodeBlocker(s, n.id)]),
    coverage: greatChordCoverage(s, true).covered.size, sig: tuningSignature(s),
    comets: upcomingComets(s, 3).map((c) => [c.start, c.end, c.index]),
    draft: validateDraft(s), changed: draftChanged(s), broken: vigilBroken(s, false),
    live: L.halls.map((h) => [h.hall, h.c.fullL, h.c.logFull, h.c.fullResCount, avgPerBeat(h.c)]), engageL: L.engageL, allL: L.allL,
    suggest: (() => { const r = suggestOneChange(s, 0); return r && [r.sphere, r.period, r.gain]; })(),
    gates: [autoEngageAllowed(s), autoHarmonistAllowed(s), autoDawnAllowed(s)],
  };
}

// ---------------------------------------------------------------- scenario setups

const NODE_ORDER = ['g.third', 'e.spring1', 'l.senarius', 'g.fifth', 'f.heavy1', 'a.apprentice', 'f.s7', 'l.attune1', 'e.long1', 'f.head1', 'e.comet', 'a.harm1', 'a.journeyman', 'g.deep1', 'a.vigil', 'g.seventh', 'l.octonary', 'f.s8', 'e.spring2', 'f.heavy2', 'l.attune2', 'e.tails', 'e.long2', 'f.head2', 'l.overtones', 'a.harm2', 'l.decad', 'g.deep2', 'f.s9', 'e.bright', 'f.assay', 'e.long3', 'e.spring3', 'l.attune3', 'a.comet', 'f.heavy3', 'a.harm3', 'a.dawn', 'g.deep3', 'f.s10', 'a.pole'];
const PS_ORDER: (string | number)[] = [1, 'p11', 'memory', 'lim12', 'sympathy', 'perpetual', 'p13', 2, 'cartography', 'lim16', 3];

interface Params {
  name: string;
  seed: number;
  hours: number;
  setup: 'fresh' | 'starlit' | 'automaton' | 'age2' | 'endgame';
  /** Lit stars for starlit setups (a prefix of NODE_ORDER). */
  lit?: number;
  maxDt: number;
  budget: number;
  queue: boolean; // engage by queueEngage instead of engage
  massCmd: 'buy' | 'buyMax' | 'buyAllMass';
  crankProb: number;
  tinker: number; // probability per tick of a hand edit to the draft
  catchUp: number; // probability per tick of an offline gap
  vigils: boolean;
  goals: boolean; // vary the Harmonist goal
}

function setupState(p: Params): GameState {
  const s = newGame(p.seed);
  const light = (n: number) => { for (const id of NODE_ORDER.slice(0, n)) s.nodes[id] = true; };
  switch (p.setup) {
    case 'fresh': break;
    case 'starlit':
      light(p.lit ?? 12);
      s.dawns = 2; s.night = 3; s.starlight = 40; s.starlightTotal = 200; s.starlightAge = 200;
      s.works.mainspring = true;
      s.flags.dawnOpen = true;
      break;
    case 'automaton':
      light(p.lit ?? 38);
      s.dawns = 9; s.night = 10; s.starlight = 500; s.starlightTotal = 4000; s.starlightAge = 4000;
      s.works.mainspring = true;
      s.auto.dawn = true; s.auto.dawnMinStarlight = 20;
      s.flags.dawnOpen = true;
      break;
    case 'age2':
      light(41);
      s.dawns = 20; s.night = 21; s.precessions = 1; s.age = 2; s.polestars = 6; s.polestarsTotal = 8;
      s.starlight = 2000; s.starlightTotal = 30000; s.bestAgeStarlight = 20000;
      s.brightestEver = 45;
      s.halls[1].owned = true; s.axioms.p11 = true;
      s.works.mainspring = true;
      break;
    case 'endgame':
      light(41);
      s.dawns = 30; s.night = 31; s.precessions = 4; s.age = 5; s.polestars = 40; s.polestarsTotal = 200;
      s.starlight = 50000; s.starlightTotal = 500000;
      s.brightestEver = 80;
      for (const h of s.halls) h.owned = true;
      for (const a of ['p11', 'memory', 'lim12', 'sympathy', 'perpetual', 'p13', 'cartography']) s.axioms[a] = true;
      s.works.mainspring = true;
      break;
  }
  if (p.setup !== 'fresh') {
    // Begin the Night as a Dawn would (Head Start, Harmonist night tuner).
    s.flags.dawnOpen = true;
    s.brightest = -Infinity;
  }
  return s;
}

// ---------------------------------------------------------------- the player

function play(p: Params) {
  const rng: Rng = mulberry32(p.seed * 7919 + 17);
  const seedOf = () => Math.floor(rng() * 2 ** 32);
  const pre = setupState(p);
  const init = serialize(pre);
  const s = deserialize(init);
  const steps: Record<string, unknown>[] = [];
  let T = 0;
  let nightBest = 0, ageStart = 0, ageBest = 0, vigilIdx = 0, endgameSet = false;
  const end = p.hours * 3600;
  let nextDigest = 0, nextFull = 0;
  let ops: Op[] = [], res: unknown[] = [];
  let evCount = EVENT_TAGS.map(() => 0);
  const run = (op: Op) => { ops.push(op); res.push(exec(s, op)); return res[res.length - 1]; };
  const cmd = (c: Command) => run(['c', c]) as boolean;
  const goal = (): string => {
    if (!p.goals) return 'income';
    const x = rng();
    if (x < 0.6) return 'income';
    if (x < 0.85) return 'bright';
    const keys = ALL_RES.filter((r) => r.a <= limit(s)).map((r) => r.key);
    return keys[Math.floor(rng() * keys.length)];
  };
  const retune = () => {
    s.halls.forEach((h, i) => {
      if (h.owned && h.spheres.some((x) => x.owned)) run(['h', i, p.budget, goal(), rng() < 0.7 ? 300 : 900, seedOf()]);
    });
    if (p.queue && rng() < 0.6) cmd({ c: 'queueEngage', on: true });
    else cmd({ c: 'engage' });
  };
  const tinker = () => {
    const owned: [number, number][] = [];
    s.halls.forEach((h, hi) => h.owned && h.spheres.forEach((x, i) => x.owned && owned.push([hi, i])));
    if (!owned.length) return;
    const [h, i] = owned[Math.floor(rng() * owned.length)];
    const x = rng();
    if (x < 0.4) {
      const ps = periodsList(s, h);
      cmd({ c: 'setDraftPeriod', h, i, p: ps[Math.floor(rng() * Math.min(ps.length, 60))] ?? 1 });
    } else if (x < 0.6) {
      const pr = [1, ...primesFor(s, h)];
      cmd({ c: 'setGear', h, i, slot: Math.floor(rng() * s.works.depth), p: pr[Math.floor(rng() * pr.length)] });
    } else if (x < 0.75) cmd({ c: 'toggleMount', h, i });
    else if (x < 0.85) cmd({ c: 'resetDraft' });
    else run(['s', h]);
    if (rng() < 0.7) cmd({ c: 'engage' });
  };
  const enablers = (): BuyItem[] => {
    const out: BuyItem[] = [{ kind: 'mainspring' }, { kind: 'prime3' }];
    s.halls.forEach((h, hall) => {
      if (!h.owned) return;
      const next = h.spheres.findIndex((x) => !x.owned);
      if (next >= 0) out.push({ kind: 'sphere', hall, sphere: next });
    });
    out.push({ kind: 'depth' });
    return out.filter((it) => !blocker(s, it) && costOf(s, it).lte(s.lumen));
  };
  const shop = () => {
    let structural = false;
    for (let k = 0; k < 30; k++) {
      const en = enablers();
      if (en.length) { if (cmd({ c: 'buy', item: en[0] })) structural = true; continue; }
      break;
    }
    if (p.massCmd === 'buyAllMass') { if (s.lumen.gt(0)) cmd({ c: 'buyAllMass' }); }
    else {
      for (let k = 0; k < 6; k++) {
        const items: BuyItem[] = [{ kind: 'escapement' }];
        s.halls.forEach((h, hall) => h.owned && h.spheres.forEach((x, sphere) => x.owned && x.mounted && items.push({ kind: 'mass', hall, sphere })));
        let best: BuyItem | null = null, bc = null as ReturnType<typeof costOf> | null;
        for (const it of items) {
          if (blocker(s, it)) continue;
          const c = costOf(s, it);
          if (!bc || c.lt(bc)) { best = it; bc = c; }
        }
        if (!best || !bc || bc.gt(s.lumen)) break;
        if (!cmd({ c: p.massCmd, item: best })) break;
      }
    }
    if (structural) retune();
  };
  const spendStarlight = () => {
    for (let again = true; again;) {
      again = false;
      for (const id of NODE_ORDER) {
        if (!s.nodes[id] && !nodeBlocker(s, id) && s.starlight >= nodeCost(s, id)) { cmd({ c: 'buyNode', id }); again = true; break; }
      }
    }
  };
  const spendPolestars = () => {
    for (const x of PS_ORDER) {
      if (typeof x === 'number') { if (!s.halls[x].owned && !cmd({ c: 'buyHall', h: x })) return; }
      else if (!s.axioms[x] && !cmd({ c: 'buyAxiom', id: x })) return;
    }
  };
  const tryEndgame = () => {
    if (endgameSet || !s.halls.every((h) => h.owned) || limit(s) !== 16 || !primesUnlocked(s).includes(13) || s.works.depth < 4) return;
    const owned = (h: number) => s.halls[h].spheres.map((x, i) => (x.owned ? i : -1)).filter((i) => i >= 0);
    const b = owned(0), g = owned(1), j = owned(2), go = owned(3);
    if (b.length < 8 || g.length < 8 || !j.length || !go.length) {
      // Build toward it.
      const want = [10, 8, 1, 1];
      s.halls.forEach((h, hi) => {
        const n = h.spheres.filter((x) => x.owned).length;
        const it: BuyItem = { kind: 'sphere', hall: hi, sphere: n };
        if (n < want[hi] && !blocker(s, it) && costOf(s, it).lte(s.lumen)) cmd({ c: 'buy', item: it });
      });
      return;
    }
    cmd({ c: 'applyPeriods', h: 0, idx: b.slice(-8), periods: [2, 4, 6, 8, 10, 12, 14, 16] });
    cmd({ c: 'applyPeriods', h: 1, idx: g.slice(-8), periods: [1, 3, 5, 7, 9, 11, 13, 15] });
    cmd({ c: 'applyPeriods', h: 2, idx: j.slice(-1), periods: [1] });
    cmd({ c: 'applyPeriods', h: 3, idx: go.slice(-1), periods: [1] });
    if (cmd({ c: 'engage' })) endgameSet = true;
  };

  if (p.setup !== 'fresh') { spendStarlight(); spendPolestars(); retune(); }
  for (let tick = 0; T < end && !s.ended; tick++) {
    if (!s.works.mainspring) {
      cmd({ c: 'crank', n: 10 + Math.floor(rng() * 40) });
      run(['a', 1, 0]);
      T += 1;
      if (!blocker(s, { kind: 'mainspring' }) && costOf(s, { kind: 'mainspring' }).lte(s.lumen)) cmd({ c: 'buy', item: { kind: 'mainspring' } });
    } else {
      const dt = Math.min(p.maxDt, Math.max(5, s.nightTime * 0.02));
      const auto = has(s, 'a.apprentice') || has(s, 'a.journeyman');
      run(['a', dt, auto ? 1 : 0, rng() < 0.2 ? 0.5 + rng() * 5 : undefined]);
      T += dt;
      if (rng() < p.crankProb) cmd({ c: 'crank', n: 1 + Math.floor(rng() * 20) });
      if (has(s, 'a.comet') && s.auto.cometCatch) run(['k']);
      if (rng() < p.catchUp) {
        const gap = 600 + rng() * 6 * 3600;
        run(['u', gap, auto ? 1 : 0]);
        T += Math.min(gap, offlineCapSec(s));
      }
      if (!endgameSet) shop();
      if (rng() < p.tinker) tinker();
      if (rng() < 0.02) cmd({ c: 'auto', key: 'mass', value: rng() < 0.8 });
      if (rng() < 0.01) cmd({ c: 'auto', key: 'harmonistGoal', value: rng() < 0.5 ? 'income' : 'bright' });
      if (p.setup === 'endgame' || limit(s) === 16) tryEndgame();
      if (!endgameSet && canDawn(s)) {
        const g = dawnGain(s);
        const r = g / Math.max(1, s.nightTime);
        nightBest = Math.max(nightBest, r);
        const autoDawn = autoDawnAllowed(s) && g >= Math.max(1, s.auto.dawnMinStarlight);
        if (autoDawn || (g >= 1 && r < 0.85 * nightBest && s.nightTime > 900) || s.nightTime > 3 * 3600) {
          const vigil = p.vigils && has(s, 'a.vigil') ? VIGILS.slice(vigilIdx).find((v) => !s.vigilsDone[v.id] && v.goal <= s.brightest - 1) : undefined;
          if (vigil) { cmd({ c: 'startVigil', id: vigil.id }); vigilIdx = VIGILS.indexOf(vigil) + 1; }
          else cmd({ c: 'dawn' });
          nightBest = 0;
          spendStarlight();
          if (s.halls[0].spheres.filter((x) => x.owned).length > 1) retune();
        }
      }
      if (!endgameSet && canPrecess(s)) {
        const g = polestarGain(s);
        const r = g / Math.max(1, T - ageStart);
        ageBest = Math.max(ageBest, r);
        if (r < 0.85 * ageBest && T - ageStart > 1800) {
          cmd({ c: 'precess' });
          ageStart = T; ageBest = 0; vigilIdx = 0;
          spendPolestars(); spendStarlight(); retune();
        }
      }
    }
    const step: Record<string, unknown> = { o: ops, r: res };
    EVENT_TAGS.forEach((t, k) => { evCount[k] += s.events.filter((e) => e.t === t).length; });
    const last = T >= end || s.ended;
    if (T >= nextDigest || last) {
      step.d = digest(s);
      step.e = evCount;
      evCount = EVENT_TAGS.map(() => 0);
      while (nextDigest <= T) nextDigest += end / DIGESTS;
    }
    if (T >= nextFull || last) {
      step.f = full(s);
      step.p = probe(s);
      step.ev = s.events.slice(0, 40).map(eventJson);
      while (nextFull <= T) nextFull += end / FULLS;
    }
    s.events = [];
    steps.push(step);
    ops = []; res = [];
  }
  return { name: p.name, init, steps, endT: T, ended: s.ended };
}

// ---------------------------------------------------------------- the scenarios

function scenarios(): Params[] {
  const out: Params[] = [];
  const base = { maxDt: 60, budget: 600, queue: false, massCmd: 'buy' as const, crankProb: 0.1, tinker: 0.05, catchUp: 0, vigils: true, goals: false };
  for (let i = 0; i < 10; i++) {
    out.push({
      ...base, name: `fresh-${i}`, seed: 1000 + i * 37, setup: 'fresh', hours: 1 + (i % 3),
      queue: i % 2 === 1, massCmd: (['buy', 'buyMax', 'buyAllMass'] as const)[i % 3], crankProb: 0.05 + 0.05 * (i % 4),
      tinker: i % 4 === 0 ? 0.15 : 0.03, catchUp: i % 5 === 4 ? 0.02 : 0, goals: i % 3 === 2,
    });
  }
  for (let i = 0; i < 10; i++) {
    out.push({
      ...base, name: `starlit-${i}`, seed: 2000 + i * 53, setup: 'starlit', lit: 10 + i * 2, hours: 2 + (i % 4),
      maxDt: 90, queue: i % 3 === 0, massCmd: (['buyMax', 'buy', 'buyAllMass'] as const)[i % 3],
      tinker: i % 2 ? 0.08 : 0.02, catchUp: i % 4 === 1 ? 0.03 : 0, goals: i % 2 === 0,
    });
  }
  for (let i = 0; i < 8; i++) {
    out.push({
      ...base, name: `automaton-${i}`, seed: 3000 + i * 71, setup: 'automaton', lit: 34 + (i % 6), hours: 3 + (i % 5),
      maxDt: 120, budget: 400, queue: i % 2 === 0, massCmd: i % 2 ? 'buyAllMass' : 'buy', catchUp: 0.02 + 0.01 * (i % 3),
      tinker: 0.03, goals: i % 3 === 1,
    });
  }
  for (let i = 0; i < 6; i++) {
    out.push({
      ...base, name: `age2-${i}`, seed: 4000 + i * 89, setup: 'age2', hours: 4 + 2 * i, maxDt: 150, budget: 400,
      queue: i % 2 === 1, massCmd: i % 3 === 0 ? 'buyAllMass' : 'buy', catchUp: 0.01, tinker: 0.02, goals: i % 2 === 0,
    });
  }
  for (let i = 0; i < 4; i++) {
    out.push({
      ...base, name: `endgame-${i}`, seed: 5000 + i * 97, setup: 'endgame', hours: 6 + 6 * i, maxDt: 200, budget: 300,
      queue: false, massCmd: 'buyAllMass', catchUp: 0.01, tinker: 0.01, goals: false,
    });
  }
  out.push({ ...base, name: 'fresh-long', seed: 12345, setup: 'fresh', hours: 30, maxDt: 300, budget: 500, catchUp: 0.005, tinker: 0.01 });
  out.push({ ...base, name: 'starlit-long', seed: 777, setup: 'starlit', lit: 20, hours: 12, maxDt: 240, budget: 500, catchUp: 0.01, goals: true });
  return out;
}

const t0 = Date.now();
const results = [];
for (const p of scenarios()) {
  const t = Date.now();
  const r = play(p);
  results.push(r);
  console.log(`${p.name.padEnd(14)} ${String(r.steps.length).padStart(5)} ticks  ${(r.endT / 3600).toFixed(1)} h${r.ended ? '  ENDED' : ''}  ${((Date.now() - t) / 1000).toFixed(1)} s`);
}
const json = JSON.stringify({ scenarios: results }, (_k, v) => (typeof v === 'number' && !Number.isFinite(v) ? { $n: String(v) } : v));
writeFileSync(OUT, json);
console.log(`${results.length} scenarios, ${(json.length / 1e6).toFixed(2)} MB → ${OUT} in ${((Date.now() - t0) / 1000).toFixed(0)} s`);
