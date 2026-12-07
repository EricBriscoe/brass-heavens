import type { GameState } from './state';
import { ECON } from './content/economy';
import { mulberry32 } from './math';
import { cometWindowSec } from './derived';

/** Seconds between the opening of comet k-1 and comet k. */
export function cometInterval(s: GameState, k: number): number {
  const r = mulberry32((s.seed ^ Math.imul(k + 1, 0x9e3779b1)) >>> 0)();
  const sec = ECON.comet.minSec + (ECON.comet.maxSec - ECON.comet.minSec) * r;
  return s.vigil === 'comet' ? sec / 4 : sec;
}

/** Make sure the next comet is scheduled and not already behind the clock. */
export function normalizeComets(s: GameState): void {
  if (s.cometAt < 0) s.cometAt = s.clock + cometInterval(s, s.cometIndex);
  const w = cometWindowSec(s);
  while (s.clock >= s.cometAt + w) {
    s.cometIndex++;
    s.cometAt += cometInterval(s, s.cometIndex);
    s.cometHit = false;
  }
}

/** The next n comet windows as [start, end) clock times. */
export function upcomingComets(s: GameState, n: number): { start: number; end: number; index: number }[] {
  const w = cometWindowSec(s);
  const out = [];
  let at = s.cometAt < 0 ? s.clock + cometInterval(s, s.cometIndex) : s.cometAt;
  for (let k = 0; k < n; k++) {
    out.push({ start: at, end: at + w, index: s.cometIndex + k });
    at += cometInterval(s, s.cometIndex + k + 1);
  }
  return out;
}
