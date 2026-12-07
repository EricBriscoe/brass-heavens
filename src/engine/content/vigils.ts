export interface VigilDef {
  id: string;
  name: string;
  rule: string;
  /** log10 of the Brightest Chord needed. */
  goal: number;
  reward: string;
}

export const VIGILS: VigilDef[] = [
  { id: 'silence', name: 'Silence', rule: 'No 2-gear: odd periods only.', goal: 9, reward: 'Octave-family resonances (2:1, 4:1, 8:1, 16:1) gain double strength.' },
  { id: 'three', name: 'Three', rule: 'At most three spheres mounted.', goal: 8, reward: 'All mass ×2.' },
  { id: 'still', name: 'The Still Hand', rule: 'Only three Engages for the whole Night.', goal: 12, reward: 'Tempo ×1.5.' },
  { id: 'long', name: 'The Long Count', rule: 'Every period must be at least 30.', goal: 14, reward: '+1 to the brightness used for Starlight.' },
  { id: 'fog', name: 'Fog', rule: 'No Ephemeris, no draft preview, no Harmonist. Tune by ear and eye.', goal: 12, reward: 'Insight ×2.' },
  { id: 'strangers', name: 'Strangers', rule: 'No two periods may share a factor.', goal: 10, reward: 'Resonances between two primes (3:2, 5:3, 7:5 …) gain 50% strength.' },
  { id: 'comet', name: 'The Comet', rule: 'Chimes pay only inside comet windows; comets come four times as often.', goal: 13, reward: 'Comet multiplier ×2.' },
  { id: 'lead', name: 'Lead', rule: 'No mass upgrades.', goal: 9, reward: 'Mass costs grow ×1.18 per level instead of ×1.20.' },
];

export const VIGIL_BY_ID = new Map(VIGILS.map((v) => [v.id, v]));
