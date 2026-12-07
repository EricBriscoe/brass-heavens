import Decimal from 'break_infinity.js';
import type { GameState } from './state';
import { invalidate } from './cache';
import { gcd } from './math';
import { HALLS } from './content/halls';
import { VIGIL_BY_ID } from './content/vigils';
import {
  type BuyItem, blocker, costOf, period, periodsList, primesFor, mountsAllowed, massGrowth,
} from './derived';

export function canAfford(s: GameState, item: BuyItem): boolean {
  return s.lumen.gte(costOf(s, item));
}

function setDepth(s: GameState, depth: number): void {
  s.works.depth = depth;
  for (const h of s.halls)
    for (const sp of h.spheres) {
      while (sp.gears.length < depth) sp.gears.push(1);
      while (sp.draftGears.length < depth) sp.draftGears.push(1);
    }
}

/** Gears (ascending primes, padded with 1) for a period, or null if it cannot be built. */
export function gearsFor(p: number, depth: number, primes: number[]): number[] | null {
  const out: number[] = [];
  let n = p;
  for (const q of [2, 3, 5, 7, 11, 13]) {
    while (n % q === 0) {
      if (!primes.includes(q)) return null;
      out.push(q);
      n /= q;
    }
  }
  if (n !== 1 || out.length > depth) return null;
  while (out.length < depth) out.push(1);
  return out;
}

/** Smallest buildable period not used by another draft-mounted sphere in the Hall. */
export function freePeriod(s: GameState, hall: number, except: number): number | null {
  const used = new Set(
    s.halls[hall].spheres.filter((x, i) => i !== except && x.owned && x.draftMounted).map((x) => period(x.draftGears)),
  );
  return periodsList(s, hall).find((p) => !used.has(p)) ?? null;
}

function apply(s: GameState, item: BuyItem): void {
  switch (item.kind) {
    case 'mainspring':
      s.works.mainspring = true;
      break;
    case 'escapement':
      s.works.escapement++;
      break;
    case 'depth':
      setDepth(s, s.works.depth + 1);
      break;
    case 'prime3':
      s.works.prime3 = true;
      break;
    case 'sphere': {
      const sp = s.halls[item.hall].spheres[item.sphere];
      sp.owned = true;
      const mounted = s.halls[item.hall].spheres.filter((x) => x.owned && x.draftMounted).length;
      const p = freePeriod(s, item.hall, item.sphere);
      sp.draftMounted = mounted < mountsAllowed(s, item.hall) && p !== null;
      if (p !== null) sp.draftGears = gearsFor(p, s.works.depth, primesFor(s, item.hall))!;
      break;
    }
    case 'mass':
      s.halls[item.hall].spheres[item.sphere].massLevel++;
      break;
  }
  invalidate(s);
}

export function buy(s: GameState, item: BuyItem): boolean {
  if (blocker(s, item)) return false;
  const c = costOf(s, item);
  if (s.lumen.lt(c)) return false;
  s.lumen = s.lumen.sub(c);
  apply(s, item);
  return true;
}

/** Buy as many levels as affordable (mass and escapement). Returns levels bought. */
export function buyMax(s: GameState, item: BuyItem): number {
  if (item.kind === 'mass') {
    if (blocker(s, item)) return 0;
    const g = massGrowth(s);
    const c0 = costOf(s, item);
    if (s.lumen.lt(c0)) return 0;
    // sum_{k<n} c0 g^k = c0 (g^n - 1)/(g - 1) <= lumen
    let n = Math.floor(Decimal.log10(s.lumen.mul(g - 1).div(c0).add(1)) / Math.log10(g));
    const total = (k: number) => c0.mul(Decimal.pow(g, k).sub(1)).div(g - 1);
    while (n > 0 && total(n).gt(s.lumen)) n--;
    if (n <= 0) return 0;
    s.lumen = s.lumen.sub(total(n)).max(0);
    s.halls[item.hall].spheres[item.sphere].massLevel += n;
    invalidate(s);
    return n;
  }
  let n = 0;
  while (n < 10000 && buy(s, item)) n++;
  return n;
}

export function setGear(s: GameState, hall: number, sphere: number, slot: number, prime: number): void {
  const sp = s.halls[hall].spheres[sphere];
  if (slot < 0 || slot >= sp.draftGears.length) return;
  sp.draftGears[slot] = prime;
}

export function setDraftPeriod(s: GameState, hall: number, sphere: number, p: number): boolean {
  const g = gearsFor(p, s.works.depth, primesFor(s, hall));
  if (!g) return false;
  s.halls[hall].spheres[sphere].draftGears = g;
  return true;
}

export function toggleMount(s: GameState, hall: number, sphere: number): void {
  const sp = s.halls[hall].spheres[sphere];
  if (!sp.owned) return;
  sp.draftMounted = !sp.draftMounted;
  if (sp.draftMounted) {
    const used = s.halls[hall].spheres.some((x, i) => i !== sphere && x.owned && x.draftMounted && period(x.draftGears) === period(sp.draftGears));
    if (used) {
      const p = freePeriod(s, hall, sphere);
      if (p !== null) setDraftPeriod(s, hall, sphere, p);
    }
  }
}

/** Reasons the draft cannot be engaged; empty when valid. */
export function validateDraft(s: GameState): string[] {
  const out: string[] = [];
  const vigil = s.vigil ? VIGIL_BY_ID.get(s.vigil) : undefined;
  let any = 0;
  s.halls.forEach((h, hi) => {
    if (!h.owned) return;
    const hall = HALLS[hi];
    const allowed = primesFor(s, hi);
    const mounted = h.spheres.filter((x) => x.owned && x.draftMounted);
    any += mounted.length;
    const where = hi === 0 ? '' : ` in the ${hall.name}`;
    const ps = mounted.map((x) => period(x.draftGears));
    const seen = new Set<number>();
    for (const p of ps) {
      if (seen.has(p)) out.push(`Two spheres share period ${p}${where}.`);
      seen.add(p);
    }
    const gears = new Set(mounted.flatMap((x) => x.draftGears).filter((g) => g !== 1));
    for (const g of gears) {
      if (g === 2 && hall.noTwo) out.push(`The ${hall.name} forbids the 2-gear.`);
      else if (!allowed.includes(g)) out.push(`The ${g}-gear is not cut yet.`);
    }
    if (mounted.length > mountsAllowed(s, hi)) out.push(`At most ${mountsAllowed(s, hi)} spheres may be mounted${where}.`);
    if (vigil?.id === 'silence' && gears.has(2)) out.push('Silence: no 2-gear may be used.');
    if (vigil?.id === 'long' && ps.some((p) => p < 30)) out.push('The Long Count: every period must be at least 30.');
    if (vigil?.id === 'strangers') {
      for (let i = 0; i < ps.length; i++)
        for (let j = 0; j < i; j++)
          if (gcd(ps[i], ps[j]) > 1) {
            out.push(`Strangers: periods ${ps[j]} and ${ps[i]} share a factor.`);
            i = ps.length;
            break;
          }
    }
  });
  if (!any) out.push('Mount at least one sphere.');
  if (vigil?.id === 'still' && s.engagesThisNight >= 3) out.push('The Still Hand: no Engages left tonight.');
  return [...new Set(out)];
}

/** True when the live tuning (or the draft) breaks the current Vigil's rule. */
export function vigilBroken(s: GameState, useDraft = false): boolean {
  const v = s.vigil;
  if (!v) return false;
  for (let hi = 0; hi < s.halls.length; hi++) {
    const h = s.halls[hi];
    if (!h.owned) continue;
    const mounted = h.spheres.filter((x) => x.owned && (useDraft ? x.draftMounted : x.mounted));
    const gears = mounted.map((x) => (useDraft ? x.draftGears : x.gears));
    const ps = gears.map(period);
    if (v === 'three' && mounted.length > mountsAllowed(s, hi)) return true;
    if (v === 'silence' && gears.some((g) => g.includes(2))) return true;
    if (v === 'long' && ps.some((p) => p < 30)) return true;
    if (v === 'strangers') for (let i = 0; i < ps.length; i++) for (let j = 0; j < i; j++) if (gcd(ps[i], ps[j]) > 1) return true;
  }
  return false;
}

export function draftChanged(s: GameState): boolean {
  return s.halls.some((h) =>
    h.spheres.some((x) => x.owned && (x.mounted !== x.draftMounted || (x.draftMounted && period(x.gears) !== period(x.draftGears)))),
  );
}

/** Apply the draft in every Hall and start a new Epoch. */
export function engage(s: GameState): boolean {
  if (validateDraft(s).length) return false;
  for (const h of s.halls)
    for (const x of h.spheres) {
      x.mounted = x.owned && x.draftMounted;
      x.gears = x.draftGears.slice();
    }
  s.beat = 0;
  s.beatFrac = 0;
  s.crankLead = 0;
  s.engagesThisNight++;
  s.queuedEngage = false;
  invalidate(s);
  return true;
}

/** Discard the draft and copy the live tuning back. */
export function resetDraft(s: GameState): void {
  for (const h of s.halls)
    for (const x of h.spheres) {
      x.draftMounted = x.mounted;
      x.draftGears = x.gears.slice();
    }
}

export function queueEngage(s: GameState, on: boolean): void {
  s.queuedEngage = on && validateDraft(s).length === 0;
}
