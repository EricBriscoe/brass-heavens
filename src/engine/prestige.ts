import Decimal from 'break_infinity.js';
import type { GameState } from './state';
import { emptySphere } from './state';
import { invalidate } from './cache';
import { ECON } from './content/economy';
import { NODE_BY_ID, NODES, POLE_MIN_NODES } from './content/firmament';
import { HALLS } from './content/halls';
import { AXIOMS } from './content/axioms';
import { VIGIL_BY_ID } from './content/vigils';
import { ALL_RES, ratioKey } from './resonance';
import { gcd, mulberry32 } from './math';
import { has, hasAxiom, period, periodsList } from './derived';
import { gearsFor } from './actions';
import { primesFor, mountsAllowed } from './derived';

const MAX_STARS = 1500;

/** Hook for choosing a starting tuning (set by the Harmonist module). */
let tuneHook: ((s: GameState, hall: number) => void) | null = null;
export function setNightTuner(f: (s: GameState, hall: number) => void): void {
  tuneHook = f;
}

export function dawnGain(s: GameState): number {
  if (s.brightest === -Infinity) return 0;
  const S = ECON.starlight;
  const l = s.brightest + (s.vigilsDone.long ? 1 : 0) - S.offset;
  return l >= 0 ? Math.floor(S.mult * 10 ** (S.k * l)) : 0;
}

export function canDawn(s: GameState): boolean {
  return !!s.flags.dawnOpen;
}

function mountSmallest(s: GameState, hall: number, count: number): void {
  // Under a Vigil, start from periods that keep its rule where any exist.
  let ps = periodsList(s, hall);
  const keep = ps.filter((p) => (s.vigil === 'silence' ? p % 2 === 1 : s.vigil === 'long' ? p >= 30 : true));
  if (keep.length) ps = keep;
  if (s.vigil === 'strangers') {
    const pick: number[] = [];
    for (const p of ps) if (pick.every((q) => gcd(p, q) === 1)) pick.push(p);
    ps = pick;
  }
  const sp = s.halls[hall].spheres;
  for (let i = 0; i < count && i < ps.length; i++) {
    sp[i].owned = sp[i].mounted = sp[i].draftMounted = true;
    sp[i].gears = gearsFor(ps[i], s.works.depth, primesFor(s, hall))!;
    sp[i].draftGears = sp[i].gears.slice();
  }
}

/** Reset everything bought with Lumen and start a new Night. */
export function resetNight(s: GameState): void {
  s.lumen = new Decimal(0);
  s.lumenNight = new Decimal(0);
  s.beat = 0;
  s.beatFrac = 0;
  s.crankLead = 0;
  s.nightTime = 0;
  s.queuedEngage = false;
  s.engagesThisNight = 0;
  s.brightest = -Infinity;
  s.vigilBest = -Infinity;
  const head = has(s, 'f.head2') ? 2 : has(s, 'f.head1') ? 1 : 0;
  const depth = head === 2 ? 3 : head === 1 ? 2 : 1;
  s.works = { mainspring: s.dawns > 0 || s.precessions > 0, escapement: 0, depth, prime3: head > 0 };
  for (const h of s.halls) h.spheres = h.spheres.map(() => emptySphere(depth));
  const count = Math.min(head === 2 ? 5 : head === 1 ? 3 : 1, mountsAllowed(s, 0));
  mountSmallest(s, 0, count);
  if (count > 1 && tuneHook) tuneHook(s, 0);
  s.engagesThisNight = 0;
  invalidate(s);
}

function addStars(s: GameState, gain: number): void {
  const live = s.halls[0].spheres.filter((x) => x.mounted).map((x) => period(x.gears));
  const n = Math.min(gain, Math.max(1, MAX_STARS - s.stars.length));
  for (let k = 0; k < n; k++) {
    const r = mulberry32((s.seed ^ Math.imul(s.stars.length + 1, 0x85ebca6b)) >>> 0);
    s.stars.push({
      night: s.night,
      logBright: s.brightest,
      periods: live,
      x: r(),
      y: r() ** 1.3,
      mag: 0.4 + 0.6 * r() + (n < gain ? 1 : 0),
    });
  }
}

export function dawn(s: GameState, nextVigil: string | null = null): boolean {
  if (!canDawn(s)) return false;
  const gain = dawnGain(s);
  s.starlight += gain;
  s.starlightAge += gain;
  s.starlightTotal += gain;
  s.dawns++;
  if (gain > 0) addStars(s, gain);
  s.night++;
  s.vigil = nextVigil;
  s.cometAt = -1;
  resetNight(s);
  return true;
}

export function nodeCost(s: GameState, id: string): number {
  const n = NODE_BY_ID.get(id);
  if (!n) return Infinity;
  return hasAxiom(s, 'cartography') ? Math.ceil(n.cost * 0.75) : n.cost;
}

export function nodeBlocker(s: GameState, id: string): string | null {
  const n = NODE_BY_ID.get(id);
  if (!n) return 'Unknown';
  if (s.nodes[id]) return 'Lit';
  if (n.requires && !s.nodes[n.requires]) return `Needs ${NODE_BY_ID.get(n.requires)!.name}`;
  if (id === 'a.pole' && Object.keys(s.nodes).length < POLE_MIN_NODES) return `Needs ${POLE_MIN_NODES} other stars lit`;
  return null;
}

export function buyNode(s: GameState, id: string): boolean {
  if (nodeBlocker(s, id)) return false;
  const c = nodeCost(s, id);
  if (s.starlight < c) return false;
  s.starlight -= c;
  s.nodes[id] = true;
  if (id === 'e.comet') s.cometAt = -1;
  invalidate(s);
  return true;
}

export function startVigil(s: GameState, id: string): boolean {
  if (!has(s, 'a.vigil') || !VIGIL_BY_ID.has(id) || !canDawn(s)) return false;
  dawn(s, id);
  return true;
}

export function polestarGain(s: GameState): number {
  const P = ECON.polestar;
  const l = (s.brightestAge - P.offset) / P.div;
  return l > 0 ? Math.floor(l ** P.power) : 0;
}

export function canPrecess(s: GameState): boolean {
  return has(s, 'a.pole') && polestarGain(s) >= 1;
}

export function precess(s: GameState): boolean {
  if (!canPrecess(s)) return false;
  const gain = polestarGain(s);
  s.polestars += gain;
  s.polestarsTotal += gain;
  s.precessions++;
  s.age++;
  s.bestAgeStarlight = Math.max(s.bestAgeStarlight, s.starlightAge);
  s.starlight = hasAxiom(s, 'memory') ? Math.floor(0.1 * s.bestAgeStarlight) : 0;
  s.starlightAge = 0;
  const keep: Record<string, true> = {};
  for (const n of NODES) if (n.c === 'automaton' && s.nodes[n.id]) keep[n.id] = true;
  s.nodes = keep;
  s.vigil = null;
  s.brightestAge = -Infinity;
  s.night++;
  s.cometAt = -1;
  resetNight(s);
  return true;
}

export function buyHall(s: GameState, h: number): boolean {
  const def = HALLS[h];
  if (!def || s.halls[h].owned || s.polestars < def.cost) return false;
  s.polestars -= def.cost;
  s.halls[h].owned = true;
  invalidate(s);
  return true;
}

export function buyAxiom(s: GameState, id: string): boolean {
  const a = AXIOMS.find((x) => x.id === id);
  if (!a || s.axioms[id] || s.polestars < a.cost) return false;
  if (id === 'lim16' && !s.axioms.lim12) return false;
  if (id === 'p13' && !s.axioms.p11) return false;
  s.polestars -= a.cost;
  s.axioms[id] = true;
  invalidate(s);
  return true;
}

/** Which of the 79 resonances the current drafts of all Halls would sound together. */
export function greatChordCoverage(s: GameState, useDraft = true): { covered: Set<string>; total: number } {
  const ps = new Set<number>();
  s.halls.forEach((h) => {
    if (!h.owned) return;
    for (const x of h.spheres) if (x.owned && (useDraft ? x.draftMounted : x.mounted)) ps.add(period(useDraft ? x.draftGears : x.gears));
  });
  const arr = [...ps];
  const covered = new Set<string>();
  for (let i = 0; i < arr.length; i++)
    for (let j = 0; j < i; j++) {
      const r = ratioKey(arr[i], arr[j]);
      if (r && r.a <= 16) covered.add(r.key);
    }
  return { covered, total: ALL_RES.length };
}
