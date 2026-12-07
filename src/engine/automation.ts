import type { GameState } from './state';
import type { BuyItem } from './derived';
import { blocker, costOf, has } from './derived';
import { buy } from './actions';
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

export { HALLS };
