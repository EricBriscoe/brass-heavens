/**
 * sim/bot.ts with exact milestone times: a verbatim copy (imports re-pointed) that also prints each
 * milestone's bot time in seconds, so the Rust bot (crates/engine/src/bin/bot.rs) can be compared
 * to better than the minute the original prints. Run: npx vite-node scripts/fixtures/bot-times.ts
 */
/**
 * Balance bot: plays the real engine with a greedy buyer, the Harmonist, and simple prestige rules,
 * then prints when each pacing milestone of spec 6.1 happened. Run: npm run bot [-- hours]
 */
import Decimal from 'break_infinity.js';
import { newGame, type GameState } from '../../src/engine/state';
import { serialize, deserialize } from '../../src/engine/save';
import { advanceTime } from '../../src/engine/advance';
import { buy, engage } from '../../src/engine/actions';
import { type BuyItem, blocker, costOf, tempo, limit, primesUnlocked, depthCap, has, period } from '../../src/engine/derived';
import { live } from '../../src/engine/live';
import { avgPerBeat } from '../../src/engine/tuning';
import { invalidate } from '../../src/engine/cache';
import { harmonize, applyPeriods } from '../../src/engine/harmonist';
import { dawn, dawnGain, canDawn, buyNode, nodeBlocker, nodeCost, startVigil, canPrecess, polestarGain, precess, buyHall, buyAxiom } from '../../src/engine/prestige';
import { VIGILS } from '../../src/engine/content/vigils';
import { AXIOMS } from '../../src/engine/content/axioms';
import { HALLS } from '../../src/engine/content/halls';
import { logAdd } from '../../src/engine/math';

import { ECON } from '../../src/engine/content/economy';
const OV = JSON.parse(process.env.ECON ?? '{}');
for (const [k, v] of Object.entries(OV)) (ECON as any)[k] = typeof v === 'object' && !Array.isArray(v) ? { ...(ECON as any)[k], ...v } : v;
const HOURS = Number(process.argv[2] ?? 30);
const VERBOSE = process.argv.includes('-v');
const s: GameState = newGame(12345);
let T = 0;
const ms: [string, number][] = [];
const mark = (name: string) => { if (!ms.some((m) => m[0] === name)) ms.push([name, T]); };
const fmtT = (t: number) => `${Math.floor(t / 3600)}h${String(Math.floor((t % 3600) / 60)).padStart(2, '0')}m`;

function rateLog(st: GameState = s): number {
  let r = -Infinity;
  for (const h of live(st).halls) r = logAdd(r, avgPerBeat(h.c));
  return r + Math.log10(Math.max(tempo(st), 1e-9));
}

function retune(): void {
  s.halls.forEach((h, i) => { if (h.owned && h.spheres.some((x) => x.owned)) harmonize(s, i, 2500, 'income', 300); });
  engage(s);
}

function enablers(): BuyItem[] {
  const out: BuyItem[] = [{ kind: 'mainspring' }, { kind: 'prime3' }];
  s.halls.forEach((h, hi) => {
    if (!h.owned) return;
    const next = h.spheres.findIndex((x) => !x.owned);
    if (next >= 0) out.push({ kind: 'sphere', hall: hi, sphere: next });
  });
  out.push({ kind: 'depth' });
  return out.filter((it) => !blocker(s, it));
}

const enCache = new Map<string, { at: number; gain: number }>();
function enablerGain(it: BuyItem): number {
  const key = JSON.stringify(it) + s.night;
  const hit = enCache.get(key);
  if (hit && T - hit.at < 120) return hit.gain;
  const c = deserialize(serialize(s));
  c.lumen = costOf(c, it).add(1);
  const base = 10 ** rateLog(c);
  buy(c, it);
  if (it.kind !== 'mainspring') {
    c.halls.forEach((h, i) => { if (h.owned && h.spheres.some((x) => x.owned)) harmonize(c, i, 800, 'income', 300); });
    engage(c);
  }
  // Depth and wheels pay off later, through spheres they unlock.
  const gain = Math.max(10 ** rateLog(c) - base, it.kind === 'depth' || it.kind === 'prime3' ? base * 0.3 : 0);
  enCache.set(key, { at: T, gain });
  return gain;
}

/** Once the last Axioms are in reach, build the other Halls toward the Great Chord. */
function buildForEnding(): void {
  if (limit(s) < 12 || !s.halls[1].owned) return;
  const want = [10, 8, 1, 1];
  for (let k = 0; k < 40; k++) {
    let bought = false;
    s.halls.forEach((h, hi) => {
      if (!h.owned || hi === 0) return;
      const n = h.spheres.filter((x) => x.owned).length;
      if (n >= want[hi]) return;
      const it: BuyItem = { kind: 'sphere', hall: hi, sphere: n };
      if (!blocker(s, it) && buy(s, it)) bought = true;
    });
    if (!bought) break;
    retune();
  }
}

function shop(): void {
  buildForEnding();
  let rate = 10 ** rateLog();
  const massGain = new Map<string, number>();
  const mg = (it: BuyItem & { kind: 'mass' }) => {
    const key = `${it.hall}:${it.sphere}`;
    if (!massGain.has(key)) {
      const sp = s.halls[it.hall].spheres[it.sphere];
      const base = rateLog();
      sp.massLevel++;
      invalidate(s);
      massGain.set(key, sp.mounted ? 10 ** rateLog() - 10 ** base : 0);
      sp.massLevel--;
      invalidate(s);
    }
    return massGain.get(key)!;
  };
  for (let k = 0; k < 80; k++) {
    const items: BuyItem[] = [...enablers(), { kind: 'escapement' }];
    s.halls.forEach((h, hi) => h.spheres.forEach((x, i) => { if (h.owned && x.owned && x.mounted) items.push({ kind: 'mass', hall: hi, sphere: i }); }));
    let best: BuyItem | null = null;
    let bestScore = Infinity;
    for (const it of items) {
      if (blocker(s, it)) continue;
      const cost = costOf(s, it);
      const gain = it.kind === 'mass' ? mg(it) : it.kind === 'escapement' ? rate * 0.2 : it.kind === 'mainspring' ? 1e9 : enablerGain(it);
      if (!(gain > 0)) continue;
      const wait = Math.max(0, cost.sub(s.lumen).toNumber()) / Math.max(rate, 1e-9);
      const sc = wait + cost.toNumber() / gain;
      if (sc < bestScore) { bestScore = sc; best = it; }
    }
    if (!best || !buy(s, best)) break;
    if (best.kind === 'mass') massGain.delete(`${best.hall}:${best.sphere}`);
    if (best.kind !== 'mass' && best.kind !== 'escapement' && best.kind !== 'mainspring') { retune(); enCache.clear(); massGain.clear(); }
    rate = 10 ** rateLog();
  }
}

const NODE_ORDER = ['g.third', 'e.spring1', 'l.senarius', 'g.fifth', 'f.heavy1', 'a.apprentice', 'f.s7', 'l.attune1', 'e.long1', 'f.head1', 'e.comet', 'a.harm1', 'a.journeyman', 'g.deep1', 'a.vigil', 'g.seventh', 'l.octonary', 'f.s8', 'e.spring2', 'f.heavy2', 'l.attune2', 'e.tails', 'e.long2', 'f.head2', 'l.overtones', 'a.harm2', 'l.decad', 'g.deep2', 'f.s9', 'e.bright', 'f.assay', 'e.long3', 'e.spring3', 'l.attune3', 'a.comet', 'f.heavy3', 'a.harm3', 'a.dawn', 'g.deep3', 'f.s10', 'a.pole'];
function spendStarlight(): void {
  let again = true;
  while (again) {
    again = false;
    for (const id of NODE_ORDER) {
      if (!s.nodes[id] && !nodeBlocker(s, id) && s.starlight >= nodeCost(s, id)) {
        buyNode(s, id);
        again = true;
        break;
      }
    }
  }
}
const PS_ORDER: (string | number)[] = [1, 'p11', 'memory', 'lim12', 'sympathy', 'perpetual', 'p13', 2, 'cartography', 'lim16', 3];
function spendPolestars(): void {
  for (const x of PS_ORDER) {
    if (typeof x === 'number') { if (!s.halls[x].owned) { if (!buyHall(s, x)) return; } }
    else if (!s.axioms[x]) { if (!buyAxiom(s, x)) return; }
  }
}

function milestones(): void {
  if (Object.values(s.codex).some((r) => r.discovered)) mark('first resonance');
  if (primesUnlocked(s).includes(3)) mark('prime 3');
  const hb = live(s).halls.find((h) => h.hall === 0);
  if (hb && hb.c.fullResCount >= 5) mark('all five Limit-4 resonances in one chord');
  if (s.halls[0].spheres.filter((x) => x.mounted).length >= 6) mark('six spheres');
  if (s.flags.dawnOpen) mark('Dawn opens');
  if (primesUnlocked(s).includes(5) && limit(s) >= 6) mark('prime 5 + Limit 6');
  if (has(s, 'a.vigil')) mark('Vigils open');
  if (primesUnlocked(s).includes(7) && limit(s) >= 8) mark('prime 7 + Limit 8');
  if (s.precessions >= 1) mark('first Precession');
  if (s.halls.filter((h) => h.owned).length >= 3) mark('third Hall');
  if (limit(s) === 16 && primesUnlocked(s).includes(13)) mark('Limit 16 + primes 11, 13');
  if (s.ended) mark('THE GREAT CHORD');
}

let nightBest = 0, ageStart = 0, ageBest = 0, lastStatus = 0;
let vigilIdx = 0;
let endgameSet = false;

function tryEndgame(): void {
  if (endgameSet || !s.halls.every((h) => h.owned) || limit(s) !== 16 || !primesUnlocked(s).includes(13) || s.works.depth < 4) return;
  const owned = (h: number) => s.halls[h].spheres.map((x, i) => (x.owned ? i : -1)).filter((i) => i >= 0);
  const b = owned(0), g = owned(1), j = owned(2), go = owned(3);
  if (b.length < 8 || g.length < 8 || !j.length || !go.length) return;
  applyPeriods(s, 0, b.slice(-8), [2, 4, 6, 8, 10, 12, 14, 16]);
  applyPeriods(s, 1, g.slice(-8), [1, 3, 5, 7, 9, 11, 13, 15]);
  applyPeriods(s, 2, j.slice(-1), [1]);
  applyPeriods(s, 3, go.slice(-1), [1]);
  if (engage(s)) { endgameSet = true; console.log(`${fmtT(T)} endgame tuning engaged, tempo ${tempo(s).toFixed(0)}`); }
}

while (T < HOURS * 3600 && !s.ended) {
  const dt = Math.min(30, Math.max(1, s.nightTime * 0.005));
  if (!s.works.mainspring) { s.lumen = s.lumen.add(2 * dt); T += dt; } // crank twice a second
  else { advanceTime(s, dt); T += dt; }
  if (!endgameSet) shop();
  milestones();
  tryEndgame();
  if (endgameSet) continue;
  // Dawn when Starlight per hour of Night has peaked.
  if (canDawn(s)) {
    const g = dawnGain(s);
    const r = g / Math.max(1, s.nightTime);
    nightBest = Math.max(nightBest, r);
    if ((g >= 1 && r < 0.85 * nightBest && s.nightTime > 900) || s.nightTime > 6 * 3600) {
      const vigil = has(s, 'a.vigil') ? VIGILS.slice(vigilIdx).find((v) => !s.vigilsDone[v.id] && v.goal <= s.brightest - 1) : undefined;
      if (VERBOSE) console.log(`${fmtT(T)} Dawn #${s.dawns + 1} night ${fmtT(s.nightTime)} BC 1e${s.brightest.toFixed(1)} +${g} Starlight${vigil ? ' → Vigil ' + vigil.name : ''}`);
      if (vigil) { startVigil(s, vigil.id); vigilIdx = VIGILS.indexOf(vigil) + 1; }
      else dawn(s);
      nightBest = 0;
      spendStarlight();
      if (s.halls[0].spheres.filter((x) => x.owned).length > 1) retune();
    }
  }
  if (canPrecess(s)) {
    const g = polestarGain(s);
    const r = g / Math.max(1, T - ageStart);
    ageBest = Math.max(ageBest, r);
    if (r < 0.85 * ageBest && T - ageStart > 3600) {
      if (VERBOSE) console.log(`${fmtT(T)} PRECESSION #${s.precessions + 1} +${g} Polestars (age ${fmtT(T - ageStart)}, BC 1e${s.brightestAge.toFixed(1)})`);
      precess(s);
      ageStart = T;
      ageBest = 0;
      vigilIdx = 0;
      spendPolestars();
      spendStarlight();
      retune();
    }
  }
  if (T - lastStatus > 3600) {
    lastStatus = T;
    console.log(`${fmtT(T)} night ${s.night} (${fmtT(s.nightTime)}) lumen ${s.lumen.toExponential(2)} rate 1e${rateLog().toFixed(1)}/s tempo ${tempo(s).toFixed(1)} BC 1e${s.brightest.toFixed(1)} ★${s.starlight}/${s.starlightTotal} ✦${s.polestars}/${s.polestarsTotal} depth ${s.works.depth}/${depthCap(s)} lim ${limit(s)} primes ${primesUnlocked(s).join('')} halls ${s.halls.filter((h) => h.owned).length} spheres ${s.halls.map((h) => h.spheres.filter((x) => x.mounted).length).join('/')} nodes ${Object.keys(s.nodes).length} vigils ${Object.keys(s.vigilsDone).length}`);
  }
}
console.log('\n--- milestones (bot time; a person is ~2x slower)');
for (const [n, t] of ms) console.log(`${fmtT(t).padStart(7)}  ${n}`);
console.log(`ended: ${s.ended}  dawns ${s.dawns}  precessions ${s.precessions}  total ${fmtT(T)}`);
console.log('\n--- milestone seconds');
for (const [n, t] of ms) console.log(`${String(t).padStart(12)}  ${n}`);
console.log(`${String(T).padStart(12)}  total`);
if (process.env.SNAPSHOT) {
  const { writeFileSync } = await import('node:fs');
  const { exportString } = await import('../../src/engine/save');
  s.savedAt = 0;
  writeFileSync(process.env.SNAPSHOT, exportString(s));
  console.log(`snapshot written to ${process.env.SNAPSHOT}`);
}
