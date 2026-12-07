import Decimal from 'break_infinity.js';
import type { GameState, SphereSlot } from './state';
import { ECON } from './content/economy';
import { SPHERES } from './content/spheres';
import { HALLS } from './content/halls';
import { RES_BY_KEY, levelFromInsight } from './resonance';

export type BuyItem =
  | { kind: 'mainspring' }
  | { kind: 'escapement' }
  | { kind: 'depth' }
  | { kind: 'prime3' }
  | { kind: 'sphere'; hall: number; sphere: number }
  | { kind: 'mass'; hall: number; sphere: number };

const LOG2 = Math.log10(2);
const LOG3 = Math.log10(3);

export const has = (s: GameState, id: string): boolean => !!s.nodes[id];
export const hasAxiom = (s: GameState, id: string): boolean => !!s.axioms[id];

export function period(gears: number[]): number {
  let p = 1;
  for (const g of gears) p *= g;
  return p;
}

export function tempo(s: GameState): number {
  if (!s.works.mainspring) return 0;
  let t = ECON.escapement.mult ** s.works.escapement;
  for (const id of ['e.spring1', 'e.spring2', 'e.spring3']) if (has(s, id)) t *= 2;
  if (s.vigilsDone.still) t *= 1.5;
  return t;
}

export function limit(s: GameState): number {
  if (hasAxiom(s, 'lim16')) return 16;
  if (hasAxiom(s, 'lim12')) return 12;
  if (has(s, 'l.decad')) return 10;
  if (has(s, 'l.octonary')) return 8;
  if (has(s, 'l.senarius')) return 6;
  return 4;
}

export function primesUnlocked(s: GameState): number[] {
  const p = [2];
  if (s.works.prime3 || has(s, 'g.third')) p.push(3);
  if (has(s, 'g.fifth')) p.push(5);
  if (has(s, 'g.seventh')) p.push(7);
  if (hasAxiom(s, 'p11')) p.push(11);
  if (hasAxiom(s, 'p13')) p.push(13);
  return p;
}

/** Gears usable in a Hall (the Hall of Glass forbids the 2-gear). */
export function primesFor(s: GameState, hall: number): number[] {
  const p = primesUnlocked(s);
  return HALLS[hall].noTwo ? p.filter((x) => x !== 2) : p;
}

export function depthCap(s: GameState): number {
  let d = 4;
  for (const id of ['g.deep1', 'g.deep2', 'g.deep3']) if (has(s, id)) d++;
  return d;
}

/** All periods buildable from these primes with at most `depth` gears, ascending. */
export function periodsFrom(primes: number[], depth: number): number[] {
  let set = new Set<number>([1]);
  for (let d = 0; d < depth; d++) {
    const next = new Set(set);
    for (const v of set) for (const p of primes) next.add(v * p);
    set = next;
  }
  return [...set].sort((a, b) => a - b);
}

export function periodsList(s: GameState, hall: number): number[] {
  return periodsFrom(primesFor(s, hall), s.works.depth);
}

export function periodsAvailable(s: GameState, hall: number): number {
  return periodsList(s, hall).length;
}

export function massEvery(s: GameState): number {
  return has(s, 'f.assay') ? ECON.mass.assayEvery : ECON.mass.milestoneEvery;
}

export function logMass(s: GameState, hall: number, i: number): number {
  const sp = s.halls[hall].spheres[i];
  const lv = sp.massLevel;
  let l = Math.log10(SPHERES[i].mass) + Math.log10(1 + lv) + Math.floor(lv / massEvery(s)) * LOG2;
  for (const id of ['f.heavy1', 'f.heavy2', 'f.heavy3']) if (has(s, id)) l += LOG3;
  if (s.vigilsDone.three) l += LOG2;
  const mm = HALLS[hall].massMult;
  if (mm) l += Math.log10(mm);
  return l;
}

export function massOf(s: GameState, hall: number, i: number): number {
  return 10 ** logMass(s, hall, i);
}

const OCTAVES = new Set(['2:1', '4:1', '8:1', '16:1']);
const PRIMES = new Set([2, 3, 5, 7, 11, 13]);

export function insightOf(s: GameState, key: string): number {
  return s.codex[key]?.insight ?? 0;
}

export function levelOf(s: GameState, key: string): number {
  return levelFromInsight(insightOf(s, key));
}

/** Resonance strength (spec 5.4) for a Hall; pass hall = -1 for a Syzygy chord. */
export function strength(s: GameState, key: string, hall: number): number {
  const def = RES_BY_KEY.get(key);
  if (!def) return 0;
  let st = def.tier * levelOf(s, key);
  if (s.vigilsDone.silence && OCTAVES.has(key)) st *= 2;
  if (s.vigilsDone.strangers && PRIMES.has(def.a) && PRIMES.has(def.b)) st *= 1.5;
  if (hall >= 0 && HALLS[hall].strengthBonus) st *= 1 + HALLS[hall].strengthBonus!;
  return st;
}

export function logGlobal(s: GameState): number {
  return Math.log10((1 + ECON.starLogBonus * Math.log10(1 + s.starlightTotal)) * (1 + ECON.polestarBonus * s.polestarsTotal));
}

export function logG(s: GameState, hall: number): number {
  const gc = HALLS[hall].gcMult;
  return logGlobal(s) + (gc ? Math.log10(gc) : 0);
}

export function insightMult(s: GameState): number {
  let m = 1;
  for (const id of ['l.attune1', 'l.attune2', 'l.attune3']) if (has(s, id)) m *= 2;
  if (s.vigilsDone.fog) m *= 2;
  return m;
}

export function offlineCapSec(s: GameState): number {
  if (hasAxiom(s, 'perpetual')) return 7 * 86400;
  if (has(s, 'e.long3')) return 48 * 3600;
  if (has(s, 'e.long2')) return 24 * 3600;
  if (has(s, 'e.long1')) return 16 * 3600;
  return ECON.offlineBaseHours * 3600;
}

export function cometsOn(s: GameState): boolean {
  return has(s, 'e.comet') || s.vigil === 'comet';
}

export function cometMult(s: GameState): number {
  return (has(s, 'e.bright') ? 10 : ECON.comet.mult) * (s.vigilsDone.comet ? 2 : 1);
}

export function cometWindowSec(s: GameState): number {
  return ECON.comet.windowSec * (has(s, 'e.tails') ? 2 : 1);
}

export function mountsAllowed(s: GameState, hall: number): number {
  return s.vigil === 'three' ? Math.min(3, HALLS[hall].mounts) : HALLS[hall].mounts;
}

export function sphereUnlocked(s: GameState, i: number): boolean {
  const n = SPHERES[i].node;
  return !n || has(s, n);
}

export function sphereCost(hall: number, i: number): number {
  return SPHERES[i].cost * 10 ** (ECON.hallCostExp * hall);
}

export function massGrowth(s: GameState): number {
  return s.vigilsDone.lead ? ECON.mass.leadVigilGrowth : ECON.mass.growth;
}

export function massBaseCost(hall: number, i: number): number {
  return Math.max(ECON.mass.minBase, ECON.mass.frac * sphereCost(hall, i));
}

export function costOf(s: GameState, item: BuyItem): Decimal {
  switch (item.kind) {
    case 'mainspring':
      return new Decimal(ECON.mainspringCost);
    case 'escapement':
      return Decimal.pow(ECON.escapement.growth, s.works.escapement).mul(ECON.escapement.base);
    case 'depth':
      return new Decimal(ECON.depthCosts[s.works.depth + 1] ?? Infinity);
    case 'prime3':
      return new Decimal(ECON.prime3Cost);
    case 'sphere':
      return new Decimal(sphereCost(item.hall, item.sphere));
    case 'mass': {
      const sp = s.halls[item.hall].spheres[item.sphere];
      return Decimal.pow(massGrowth(s), sp.massLevel).mul(massBaseCost(item.hall, item.sphere));
    }
  }
}

export function ownedCount(s: GameState, hall: number): number {
  return s.halls[hall].spheres.filter((x) => x.owned).length;
}

/** Why an item cannot be bought right now, ignoring cost; null if it can. */
export function blocker(s: GameState, item: BuyItem): string | null {
  switch (item.kind) {
    case 'mainspring':
      return s.works.mainspring ? 'Wound' : null;
    case 'escapement':
      if (!s.works.mainspring) return 'Needs the Mainspring';
      return s.works.escapement >= ECON.escapement.maxLevel ? 'The escapement can go no faster' : null;
    case 'depth':
      return s.works.depth >= depthCap(s) ? `Train Depth is at its cap (${depthCap(s)})` : null;
    case 'prime3':
      return primesUnlocked(s).includes(3) ? 'Already cut' : null;
    case 'sphere': {
      const hs = s.halls[item.hall];
      const sp = hs.spheres[item.sphere];
      if (!hs.owned) return 'Hall not built';
      if (sp.owned) return 'Owned';
      if (!sphereUnlocked(s, item.sphere)) return 'Not yet discovered';
      if (item.sphere > 0 && !hs.spheres[item.sphere - 1].owned) return `Needs ${SPHERES[item.sphere - 1].name} first`;
      if (ownedCount(s, item.hall) >= periodsAvailable(s, item.hall)) return `Needs Train Depth ${s.works.depth + 1}`;
      return null;
    }
    case 'mass': {
      const sp: SphereSlot = s.halls[item.hall].spheres[item.sphere];
      if (!sp.owned) return 'Not owned';
      if (s.vigil === 'lead') return 'Lead: no mass upgrades';
      return null;
    }
  }
}
