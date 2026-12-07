export interface AxiomDef { id: string; name: string; desc: string; cost: number }

export const AXIOMS: AxiomDef[] = [
  { id: 'p11', name: 'Eleventh Wheel', desc: 'Unlocks the 11-gear.', cost: 4 },
  { id: 'p13', name: 'Thirteenth Wheel', desc: 'Unlocks the 13-gear.', cost: 10 },
  { id: 'lim12', name: 'Duodecad', desc: 'Limit 12.', cost: 6 },
  { id: 'lim16', name: 'Sedecad', desc: 'Limit 16: every resonance can sound.', cost: 15 },
  { id: 'memory', name: 'Memory of Light', desc: 'Begin each Age with 10% of your best Age’s Starlight.', cost: 5 },
  { id: 'sympathy', name: 'Sympathetic Strings', desc: 'Insight ×3 for resonances sounding in a Syzygy.', cost: 8 },
  { id: 'perpetual', name: 'Perpetual Motion', desc: 'Offline progress up to 7 days.', cost: 8 },
  { id: 'cartography', name: 'Stellar Cartography', desc: 'Firmament stars cost 25% less.', cost: 12 },
];
