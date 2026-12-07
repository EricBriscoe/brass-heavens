/**
 * Every player action as a plain, serializable command. The UI applies commands; the playtest
 * recorder logs them; the replay viewer re-applies them to re-simulate a playthrough.
 */
import type { GameState, AutoSettings } from './state';
import { type BuyItem, blocker, costOf, primesFor } from './derived';
import { buy, buyMax, engage, queueEngage, resetDraft, setDraftPeriod, setGear, toggleMount } from './actions';
import { crank } from './advance';
import { buyAxiom, buyHall, buyNode, dawn, precess, startVigil } from './prestige';
import { applyPeriods } from './harmonist';
import { invalidate } from './cache';

/** Most turns one batched crank command may carry (a frame's worth of very fast presses). */
export const MAX_CRANK_BATCH = 100;

export type Command =
  | { c: 'crank'; n?: number }
  | { c: 'buy'; item: BuyItem }
  | { c: 'buyMax'; item: BuyItem }
  | { c: 'buyAllMass' }
  | { c: 'setGear'; h: number; i: number; slot: number; p: number }
  | { c: 'setDraftPeriod'; h: number; i: number; p: number }
  | { c: 'toggleMount'; h: number; i: number }
  | { c: 'applyPeriods'; h: number; idx: number[]; periods: number[] }
  | { c: 'engage' }
  | { c: 'queueEngage'; on: boolean }
  | { c: 'resetDraft' }
  | { c: 'dawn' }
  | { c: 'startVigil'; id: string }
  | { c: 'buyNode'; id: string }
  | { c: 'precess' }
  | { c: 'buyHall'; h: number }
  | { c: 'buyAxiom'; id: string }
  | { c: 'auto'; key: keyof AutoSettings; value: boolean | number | string };

const HALLS_N = 4;
const SPHERES_N = 10;
const isInt = (x: unknown, lo: number, hi: number): x is number => typeof x === 'number' && Number.isInteger(x) && x >= lo && x <= hi;
const isId = (x: unknown): x is string => typeof x === 'string' && x.length > 0 && x.length <= 40;
const isObj = (x: unknown): x is Record<string, unknown> => typeof x === 'object' && x !== null && !Array.isArray(x);

const AUTO_BOOL = new Set(['mass', 'works', 'harmonist', 'cometCatch', 'dawn']);

function parseItem(x: unknown): BuyItem | null {
  if (!isObj(x)) return null;
  switch (x.kind) {
    case 'mainspring':
    case 'escapement':
    case 'depth':
    case 'prime3':
      return { kind: x.kind };
    case 'sphere':
    case 'mass':
      return isInt(x.hall, 0, HALLS_N - 1) && isInt(x.sphere, 0, SPHERES_N - 1) ? { kind: x.kind, hall: x.hall, sphere: x.sphere } : null;
  }
  return null;
}

/** Check an untrusted value (from a log or the network) and return a well-formed command, or null. */
export function parseCommand(x: unknown): Command | null {
  if (!isObj(x) || typeof x.c !== 'string') return null;
  const h = x.h, i = x.i;
  switch (x.c) {
    case 'crank':
      if (x.n === undefined) return { c: 'crank' };
      return isInt(x.n, 1, MAX_CRANK_BATCH) ? { c: 'crank', n: x.n } : null;
    case 'buyAllMass': case 'engage': case 'resetDraft': case 'dawn': case 'precess':
      return { c: x.c };
    case 'buy': case 'buyMax': {
      const item = parseItem(x.item);
      return item ? { c: x.c, item } : null;
    }
    case 'setGear':
      return isInt(h, 0, HALLS_N - 1) && isInt(i, 0, SPHERES_N - 1) && isInt(x.slot, 0, 15) && isInt(x.p, 1, 13) ? { c: 'setGear', h, i, slot: x.slot, p: x.p } : null;
    case 'setDraftPeriod':
      return isInt(h, 0, HALLS_N - 1) && isInt(i, 0, SPHERES_N - 1) && isInt(x.p, 1, 1e9) ? { c: 'setDraftPeriod', h, i, p: x.p } : null;
    case 'toggleMount':
      return isInt(h, 0, HALLS_N - 1) && isInt(i, 0, SPHERES_N - 1) ? { c: 'toggleMount', h, i } : null;
    case 'applyPeriods': {
      const idx = x.idx, periods = x.periods;
      if (!isInt(h, 0, HALLS_N - 1) || !Array.isArray(idx) || !Array.isArray(periods) || idx.length !== periods.length || idx.length > SPHERES_N) return null;
      if (!idx.every((v) => isInt(v, 0, SPHERES_N - 1)) || !periods.every((v) => isInt(v, 1, 1e9))) return null;
      return { c: 'applyPeriods', h, idx: idx as number[], periods: periods as number[] };
    }
    case 'queueEngage':
      return typeof x.on === 'boolean' ? { c: 'queueEngage', on: x.on } : null;
    case 'startVigil': case 'buyNode': case 'buyAxiom':
      return isId(x.id) ? { c: x.c, id: x.id } : null;
    case 'buyHall':
      return isInt(h, 0, HALLS_N - 1) ? { c: 'buyHall', h } : null;
    case 'auto': {
      const k = x.key, v = x.value;
      if (typeof k !== 'string') return null;
      if (AUTO_BOOL.has(k) && typeof v === 'boolean') return { c: 'auto', key: k as keyof AutoSettings, value: v };
      if (k === 'harmonistGoal' && (v === 'income' || v === 'bright')) return { c: 'auto', key: k, value: v };
      if (k === 'dawnMinStarlight' && typeof v === 'number' && Number.isFinite(v) && v >= 1) return { c: 'auto', key: k, value: Math.floor(v) };
      return null;
    }
  }
  return null;
}

/** Spend on every owned sphere's mass, always buying the cheapest level next. Returns levels bought. */
export function buyAllMass(s: GameState, max = 3000): number {
  const items: BuyItem[] = [];
  s.halls.forEach((h, hall) => h.owned && h.spheres.forEach((x, sphere) => x.owned && items.push({ kind: 'mass', hall, sphere })));
  let n = 0;
  for (; n < max; n++) {
    let best: BuyItem | null = null;
    let bestCost = null;
    for (const it of items) {
      if (blocker(s, it)) continue;
      const c = costOf(s, it);
      if (!bestCost || c.lt(bestCost)) { best = it; bestCost = c; }
    }
    if (!best || !buy(s, best)) break;
  }
  return n;
}

const ownedSphere = (s: GameState, h: number, i: number) => s.halls[h]?.owned && s.halls[h].spheres[i]?.owned;

/** Apply a command. Returns false (and changes nothing) if it is not legal right now. */
export function applyCommand(s: GameState, cmd: Command): boolean {
  let ok: boolean;
  switch (cmd.c) {
    // Cranking changes no tuning, so it skips the recompile below (level-ups invalidate themselves).
    case 'crank': return crank(s, Math.min(MAX_CRANK_BATCH, cmd.n ?? 1)) > 0;
    case 'buy': ok = buy(s, cmd.item); break;
    case 'buyMax': ok = buyMax(s, cmd.item) > 0; break;
    case 'buyAllMass': ok = buyAllMass(s) > 0; break;
    case 'setGear': {
      const sp = ownedSphere(s, cmd.h, cmd.i) ? s.halls[cmd.h].spheres[cmd.i] : null;
      ok = !!sp && cmd.slot < sp.draftGears.length && (cmd.p === 1 || primesFor(s, cmd.h).includes(cmd.p));
      if (ok) setGear(s, cmd.h, cmd.i, cmd.slot, cmd.p);
      break;
    }
    case 'setDraftPeriod':
      ok = !!ownedSphere(s, cmd.h, cmd.i) && setDraftPeriod(s, cmd.h, cmd.i, cmd.p);
      break;
    case 'toggleMount':
      ok = !!ownedSphere(s, cmd.h, cmd.i);
      if (ok) toggleMount(s, cmd.h, cmd.i);
      break;
    case 'applyPeriods':
      ok = !!s.halls[cmd.h]?.owned && cmd.idx.every((i) => ownedSphere(s, cmd.h, i));
      if (ok) applyPeriods(s, cmd.h, cmd.idx, cmd.periods);
      break;
    case 'engage': ok = engage(s); break;
    case 'queueEngage': queueEngage(s, cmd.on); ok = true; break;
    case 'resetDraft': resetDraft(s); ok = true; break;
    case 'dawn': ok = dawn(s); break;
    case 'startVigil': ok = startVigil(s, cmd.id); break;
    case 'buyNode': ok = buyNode(s, cmd.id); break;
    case 'precess': ok = precess(s); break;
    case 'buyHall': ok = buyHall(s, cmd.h); break;
    case 'buyAxiom': ok = buyAxiom(s, cmd.id); break;
    case 'auto':
      (s.auto as unknown as Record<string, unknown>)[cmd.key] = cmd.value;
      ok = true;
      break;
  }
  if (ok) invalidate(s);
  return ok;
}
