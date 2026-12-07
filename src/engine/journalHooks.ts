import { onSegment, pushEvent } from './milestones';
import { JOURNAL } from './content/journal';
import type { GameState } from './state';

/** Unlock journal pages whose trigger has come true. */
export function checkJournal(s: GameState): void {
  for (const p of JOURNAL) {
    if (s.journal[p.id] !== undefined) continue;
    if (p.when(s)) {
      s.journal[p.id] = s.night;
      pushEvent(s, { t: 'journal', id: p.id });
    }
  }
}

onSegment(checkJournal);
