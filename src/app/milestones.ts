import type { GameState } from '../engine/state';
import { ALL_RES, resonancesAtLimit } from '../engine/resonance';

export interface Milestone {
  id: string;
  label: string;
  when: (s: GameState) => boolean;
  /** Balance-bot time in minutes (a person is expected to take about twice as long). */
  botMin: number | null;
}

const found = (s: GameState, k: string) => !!s.codex[k]?.discovered;

/** Pacing milestones, in order, matching the balance bot's report (spec 6.1). */
export const MILESTONES: Milestone[] = [
  { id: 'res1', label: 'First resonance', when: (s) => ALL_RES.some((r) => found(s, r.key)), botMin: 2 },
  { id: 'prime3', label: 'Gear cutter 3', when: (s) => s.works.prime3 || !!s.nodes['g.third'], botMin: 4 },
  { id: 'limit4', label: 'All five Limit-4 resonances', when: (s) => resonancesAtLimit(4).every((r) => found(s, r.key)), botMin: 10 },
  { id: 'six', label: 'Six spheres', when: (s) => s.halls[0].spheres.filter((x) => x.owned).length >= 6 || s.dawns > 0, botMin: 49 },
  { id: 'dawnOpen', label: 'Dawn opens', when: (s) => !!s.flags.dawnOpen, botMin: 60 },
  { id: 'dawn1', label: 'First Dawn taken', when: (s) => s.dawns >= 1, botMin: null },
  { id: 'fifth', label: 'Prime 5 (Limit 6)', when: (s) => !!s.nodes['g.fifth'] || s.precessions > 0, botMin: 86 },
  { id: 'vigils', label: 'Vigils open', when: (s) => !!s.nodes['a.vigil'], botMin: 146 },
  { id: 'seventh', label: 'Prime 7 (Limit 8)', when: (s) => !!s.nodes['g.seventh'] || s.precessions > 0, botMin: 161 },
  { id: 'precess1', label: 'First Precession', when: (s) => s.precessions >= 1, botMin: 347 },
  { id: 'hall3', label: 'Third Hall', when: (s) => s.halls.filter((h) => h.owned).length >= 3, botMin: 467 },
  { id: 'lim16', label: 'Limit 16 with primes 11 and 13', when: (s) => !!(s.axioms.lim16 && s.axioms.p11 && s.axioms.p13), botMin: 528 },
  { id: 'ended', label: 'The Great Chord', when: (s) => s.ended, botMin: 601 },
];
