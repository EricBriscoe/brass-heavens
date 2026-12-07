import type { GameState, GameEvent } from './state';
import { VIGIL_BY_ID } from './content/vigils';
import { invalidate } from './cache';

const MAX_EVENTS = 400;

export function pushEvent(s: GameState, e: GameEvent): void {
  if (s.events.length < MAX_EVENTS) s.events.push(e);
}

type Hook = (s: GameState) => void;
const hooks: Hook[] = [];

/** Register a check that runs after every time segment (journal triggers, etc.). */
export function onSegment(h: Hook): void {
  hooks.push(h);
}

export function afterSegment(s: GameState): void {
  if (s.vigil && !s.vigilsDone[s.vigil]) {
    const v = VIGIL_BY_ID.get(s.vigil);
    if (v && s.brightest >= v.goal) {
      s.vigilsDone[s.vigil] = true;
      pushEvent(s, { t: 'vigil', id: s.vigil });
      invalidate(s);
    }
  }
  for (const h of hooks) h(s);
}
