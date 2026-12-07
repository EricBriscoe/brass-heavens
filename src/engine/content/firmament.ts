export type Constellation = 'gearwright' | 'lyre' | 'foundry' | 'escapement' | 'automaton';

export interface NodeDef {
  id: string;
  c: Constellation;
  name: string;
  desc: string;
  cost: number;
  requires?: string;
  /** Position within the constellation drawing, 0..1. */
  x: number;
  y: number;
}

export const CONSTELLATIONS: { id: Constellation; name: string; blurb: string }[] = [
  { id: 'gearwright', name: 'The Gearwright', blurb: 'New wheels and deeper trains.' },
  { id: 'lyre', name: 'The Lyre', blurb: 'Wider limits and faster mastery.' },
  { id: 'foundry', name: 'The Foundry', blurb: 'More spheres, heavier metal.' },
  { id: 'escapement', name: 'The Escapement', blurb: 'Tempo, rest, and comets.' },
  { id: 'automaton', name: 'The Automaton', blurb: 'Hands that work while you sleep.' },
];

export const NODES: NodeDef[] = [
  { id: 'g.third', c: 'gearwright', name: 'Third Wheel', desc: 'Begin every Night with the 3-gear already cut.', cost: 1, x: 0.15, y: 0.75 },
  { id: 'g.fifth', c: 'gearwright', name: 'Fifth Wheel', desc: 'Unlocks the 5-gear.', cost: 2, requires: 'g.third', x: 0.35, y: 0.55 },
  { id: 'g.seventh', c: 'gearwright', name: 'Seventh Wheel', desc: 'Unlocks the 7-gear.', cost: 20, requires: 'g.fifth', x: 0.55, y: 0.35 },
  { id: 'g.deep1', c: 'gearwright', name: 'Deep Trains I', desc: 'Train Depth can be raised to 5.', cost: 8, requires: 'g.third', x: 0.3, y: 0.9 },
  { id: 'g.deep2', c: 'gearwright', name: 'Deep Trains II', desc: 'Train Depth can be raised to 6.', cost: 70, requires: 'g.deep1', x: 0.6, y: 0.85 },
  { id: 'g.deep3', c: 'gearwright', name: 'Deep Trains III', desc: 'Train Depth can be raised to 7.', cost: 350, requires: 'g.deep2', x: 0.85, y: 0.7 },

  { id: 'l.senarius', c: 'lyre', name: 'Senarius', desc: 'Limit 6: ratios up to 6 resonate.', cost: 3, x: 0.2, y: 0.8 },
  { id: 'l.octonary', c: 'lyre', name: 'Octonary', desc: 'Limit 8.', cost: 25, requires: 'l.senarius', x: 0.4, y: 0.55 },
  { id: 'l.decad', c: 'lyre', name: 'Decad', desc: 'Limit 10.', cost: 90, requires: 'l.octonary', x: 0.6, y: 0.3 },
  { id: 'l.attune1', c: 'lyre', name: 'Attunement I', desc: 'Insight ×2.', cost: 5, x: 0.15, y: 0.4 },
  { id: 'l.attune2', c: 'lyre', name: 'Attunement II', desc: 'Insight ×2.', cost: 40, requires: 'l.attune1', x: 0.3, y: 0.15 },
  { id: 'l.attune3', c: 'lyre', name: 'Attunement III', desc: 'Insight ×2.', cost: 200, requires: 'l.attune2', x: 0.55, y: 0.08 },
  { id: 'l.overtones', c: 'lyre', name: 'Overtones', desc: 'Each repeat of a resonance in one chord adds 10% of its strength, up to +100%.', cost: 60, requires: 'l.octonary', x: 0.85, y: 0.5 },

  { id: 'f.heavy1', c: 'foundry', name: 'Heavy Metals I', desc: 'All mass ×3.', cost: 3, x: 0.15, y: 0.7 },
  { id: 'f.s7', c: 'foundry', name: 'Electrum', desc: 'A seventh sphere.', cost: 4, x: 0.3, y: 0.45 },
  { id: 'f.head1', c: 'foundry', name: 'Head Start I', desc: 'Begin every Night with three spheres mounted.', cost: 6, requires: 'f.heavy1', x: 0.3, y: 0.85 },
  { id: 'f.s8', c: 'foundry', name: 'Crystal', desc: 'An eighth sphere.', cost: 30, requires: 'f.s7', x: 0.45, y: 0.25 },
  { id: 'f.heavy2', c: 'foundry', name: 'Heavy Metals II', desc: 'All mass ×3.', cost: 35, requires: 'f.heavy1', x: 0.5, y: 0.65 },
  { id: 'f.head2', c: 'foundry', name: 'Head Start II', desc: 'Begin every Night with five spheres mounted and Train Depth 3.', cost: 50, requires: 'f.head1', x: 0.55, y: 0.9 },
  { id: 'f.s9', c: 'foundry', name: 'Lodestone', desc: 'A ninth sphere.', cost: 120, requires: 'f.s8', x: 0.65, y: 0.12 },
  { id: 'f.assay', c: 'foundry', name: 'Assay', desc: 'Mass doubles every 20 levels instead of 25.', cost: 150, requires: 'f.heavy2', x: 0.75, y: 0.55 },
  { id: 'f.heavy3', c: 'foundry', name: 'Heavy Metals III', desc: 'All mass ×3.', cost: 220, requires: 'f.heavy2', x: 0.8, y: 0.8 },
  { id: 'f.s10', c: 'foundry', name: 'Meteoric Iron', desc: 'A tenth sphere.', cost: 450, requires: 'f.s9', x: 0.88, y: 0.25 },

  { id: 'e.spring1', c: 'escapement', name: 'Stronger Spring I', desc: 'Tempo ×2.', cost: 2, x: 0.15, y: 0.6 },
  { id: 'e.long1', c: 'escapement', name: 'Long Mainspring I', desc: 'Offline progress up to 16 hours.', cost: 5, x: 0.25, y: 0.9 },
  { id: 'e.comet', c: 'escapement', name: 'Comet Watch', desc: 'Comets begin to cross the Index.', cost: 10, x: 0.35, y: 0.3 },
  { id: 'e.spring2', c: 'escapement', name: 'Stronger Spring II', desc: 'Tempo ×2.', cost: 30, requires: 'e.spring1', x: 0.45, y: 0.6 },
  { id: 'e.tails', c: 'escapement', name: 'Longer Tails', desc: 'Comet windows last twice as long.', cost: 40, requires: 'e.comet', x: 0.55, y: 0.15 },
  { id: 'e.long2', c: 'escapement', name: 'Long Mainspring II', desc: 'Offline progress up to 24 hours.', cost: 45, requires: 'e.long1', x: 0.5, y: 0.88 },
  { id: 'e.bright', c: 'escapement', name: 'Brighter Comets', desc: 'Comets multiply conjunctions by 10 instead of 5.', cost: 140, requires: 'e.tails', x: 0.78, y: 0.2 },
  { id: 'e.long3', c: 'escapement', name: 'Long Mainspring III', desc: 'Offline progress up to 48 hours.', cost: 160, requires: 'e.long2', x: 0.75, y: 0.85 },
  { id: 'e.spring3', c: 'escapement', name: 'Stronger Spring III', desc: 'Tempo ×2.', cost: 180, requires: 'e.spring2', x: 0.8, y: 0.55 },

  { id: 'a.apprentice', c: 'automaton', name: 'Apprentice', desc: 'Buys mass for you.', cost: 4, x: 0.12, y: 0.8 },
  { id: 'a.harm1', c: 'automaton', name: 'Harmonist I', desc: 'An assistant that proposes tunings.', cost: 12, x: 0.25, y: 0.45 },
  { id: 'a.journeyman', c: 'automaton', name: 'Journeyman', desc: 'Buys spheres, escapements, depth and wheels for you.', cost: 15, requires: 'a.apprentice', x: 0.35, y: 0.85 },
  { id: 'a.vigil', c: 'automaton', name: 'Vigil Gate', desc: 'Opens the Vigils: Nights played under one rule.', cost: 20, x: 0.45, y: 0.2 },
  { id: 'a.harm2', c: 'automaton', name: 'Harmonist II', desc: 'The Harmonist searches far wider.', cost: 80, requires: 'a.harm1', x: 0.5, y: 0.55 },
  { id: 'a.comet', c: 'automaton', name: 'Comet-catcher', desc: 'Re-engages at the right beat so a Grand Conjunction lands in each comet.', cost: 200, requires: 'a.harm2', x: 0.65, y: 0.3 },
  { id: 'a.harm3', c: 'automaton', name: 'Harmonist III', desc: 'The Harmonist searches widest, and may engage its own tunings.', cost: 260, requires: 'a.harm2', x: 0.7, y: 0.65 },
  { id: 'a.dawn', c: 'automaton', name: 'Auto-Dawn', desc: 'Takes the Dawn for you, by a rule you set.', cost: 300, requires: 'a.journeyman', x: 0.6, y: 0.9 },
  { id: 'a.pole', c: 'automaton', name: 'The Pole', desc: 'Unlocks Precession. Needs 25 other stars lit.', cost: 400, requires: 'a.harm3', x: 0.9, y: 0.45 },
];

export const NODE_BY_ID = new Map(NODES.map((n) => [n.id, n]));
export const POLE_MIN_NODES = 25;
