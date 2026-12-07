export interface HallDef {
  id: 'brass' | 'glass' | 'jet' | 'gold';
  name: string;
  rule: string;
  /** Polestar cost (Brass is free). */
  cost: number;
  mounts: number;
  noTwo?: boolean;
  strengthBonus?: number;
  jetOnly?: boolean;
  gcMult?: number;
  massMult?: number;
  tint: string;
}

export const HALLS: HallDef[] = [
  { id: 'brass', name: 'Hall of Brass', rule: 'The original orrery.', cost: 0, mounts: 10, tint: '#c9a45c' },
  { id: 'glass', name: 'Hall of Glass', rule: 'No 2-gear. Resonances are 50% stronger here.', cost: 3, mounts: 10, noTwo: true, strengthBonus: 0.5, tint: '#9fd3e0' },
  { id: 'jet', name: 'Hall of Jet', rule: 'Only the Grand Conjunction pays, and it pays ×10.', cost: 12, mounts: 10, jetOnly: true, gcMult: 10, tint: '#8c8aa8' },
  { id: 'gold', name: 'Hall of Gold', rule: 'Mass ×100, but only six spheres may be mounted.', cost: 40, mounts: 6, massMult: 100, tint: '#f0cf6a' },
];
