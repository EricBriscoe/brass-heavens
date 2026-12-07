import Decimal from 'break_infinity.js';
import { newGame, type GameState } from '../src/engine/state';
import { setDraftPeriod, engage } from '../src/engine/actions';

/** A game with the given periods mounted in a Hall (masses at level 0). */
export function tuned(periods: number[], opts: { depth?: number; primes3?: boolean; hall?: number; s?: GameState } = {}): GameState {
  const s = opts.s ?? newGame(1);
  const h = opts.hall ?? 0;
  s.works.mainspring = true;
  s.works.prime3 = opts.primes3 ?? true;
  s.nodes['g.fifth'] = true;
  s.nodes['g.seventh'] = true;
  const depth = opts.depth ?? 6;
  s.works.depth = depth;
  s.halls[h].owned = true;
  for (const hall of s.halls)
    for (const sp of hall.spheres) {
      while (sp.gears.length < depth) sp.gears.push(1);
      while (sp.draftGears.length < depth) sp.draftGears.push(1);
    }
  s.halls[h].spheres.forEach((sp, i) => {
    sp.owned = i < periods.length;
    sp.draftMounted = sp.owned;
    if (sp.owned && !setDraftPeriod(s, h, i, periods[i])) throw new Error(`cannot build ${periods[i]}`);
  });
  if (!engage(s)) throw new Error('engage failed');
  s.engagesThisNight = 0;
  s.lumen = new Decimal(0);
  return s;
}
