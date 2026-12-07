import type { GameState } from './state';
import type { BuyItem } from './derived';
import { blocker, costOf, has } from './derived';
import { buy, draftChanged, engage, validateDraft } from './actions';
import { cometsOn, cometWindowSec, tempo } from './derived';
import { live } from './live';
import { HALLS } from './content/halls';

const MASS_SHARE = 0.25;
const MAX_BUYS = 400;

function worksItems(s: GameState): BuyItem[] {
  const out: BuyItem[] = [{ kind: 'mainspring' }, { kind: 'prime3' }, { kind: 'depth' }];
  s.halls.forEach((h, hi) => {
    if (!h.owned) return;
    const next = h.spheres.findIndex((x) => !x.owned);
    if (next >= 0) out.push({ kind: 'sphere', hall: hi, sphere: next });
  });
  out.push({ kind: 'escapement' });
  return out;
}

/** Auto-buyers (Apprentice: mass; Journeyman: works). Safe to run offline. */
export function autoBuy(s: GameState): void {
  if (has(s, 'a.journeyman') && s.auto.works) {
    let progress = true;
    let n = 0;
    while (progress && n++ < 50) {
      progress = false;
      for (const it of worksItems(s)) if (!blocker(s, it) && buy(s, it)) progress = true;
    }
  }
  if (has(s, 'a.apprentice') && s.auto.mass) {
    const items: BuyItem[] = [];
    s.halls.forEach((h, hi) => {
      if (!h.owned) return;
      h.spheres.forEach((x, i) => { if (x.owned) items.push({ kind: 'mass', hall: hi, sphere: i }); });
    });
    if (!items.length || blocker(s, items[0])) return;
    for (let k = 0; k < MAX_BUYS; k++) {
      let best: BuyItem | null = null;
      let bestCost = null as ReturnType<typeof costOf> | null;
      for (const it of items) {
        const c = costOf(s, it);
        if (!bestCost || c.lt(bestCost)) { best = it; bestCost = c; }
      }
      if (!best || !bestCost || bestCost.gt(s.lumen.mul(MASS_SHARE))) break;
      buy(s, best);
    }
  }
}

/**
 * Comet-catcher (foreground only): if no Grand Conjunction will land in the next comet window,
 * re-engage the live tuning at the moment that puts one in the middle of it.
 */
export function cometCatch(s: GameState): boolean {
  if (!has(s, 'a.comet') || !s.auto.cometCatch || !cometsOn(s) || s.cometAt < 0 || s.cometHit || !autoEngageAllowed(s)) return false;
  const t = tempo(s);
  const L = live(s).engageL;
  if (!(t > 0) || L === Infinity || draftChanged(s) || validateDraft(s).length) return false;
  const w = cometWindowSec(s);
  const start = s.cometAt - s.clock;
  if (start + w <= 0) return false;
  const cycle = L / t;
  if (cycle <= w * 0.5) return false; // Grand Conjunctions come often enough on their own
  const toNext = (L - (s.beat % L) + s.crankLead - s.beatFrac) / t;
  for (let k = 0; toNext + k * cycle < start + w; k++) if (toNext + k * cycle >= Math.max(0, start)) return false;
  const lead = start + w / 2 - cycle; // engage resets the beat, so the next GC is one cycle away
  if (lead <= 0 && lead > -w / 4) return engage(s);
  return false;
}

/** Automation may engage on its own (never during The Still Hand, whose Engages are the player's). */
export function autoEngageAllowed(s: GameState): boolean {
  return s.vigil !== 'still';
}

/** The Harmonist may retune on its own (never in Fog, which forbids it). */
export function autoHarmonistAllowed(s: GameState): boolean {
  return s.vigil !== 'fog';
}

/** Auto-Dawn may fire: it is bought and on, and no Vigil is still waiting to be kept. */
export function autoDawnAllowed(s: GameState): boolean {
  return has(s, 'a.dawn') && s.auto.dawn && !(s.vigil && !s.vigilsDone[s.vigil]);
}

export { HALLS };
