export interface SphereDef {
  id: string;
  name: string;
  /** Planetary glyph, text presentation. */
  glyph: string;
  /** Lumen cost in the Hall of Brass. */
  cost: number;
  mass: number;
  /** Firmament node that unlocks this sphere. */
  node?: string;
  color: string;
}

const T = '︎';
export const SPHERES: SphereDef[] = [
  { id: 'copper', name: 'Copper', glyph: '♀' + T, cost: 0, mass: 1, color: '#d08a5a' },
  { id: 'tin', name: 'Tin', glyph: '♃' + T, cost: 100, mass: 3, color: '#b9c0c4' },
  { id: 'iron', name: 'Iron', glyph: '♂' + T, cost: 8e3, mass: 10, color: '#9a6a58' },
  { id: 'lead', name: 'Lead', glyph: '♄' + T, cost: 1.5e6, mass: 40, color: '#8a8fa0' },
  { id: 'quicksilver', name: 'Quicksilver', glyph: '☿' + T, cost: 1.5e8, mass: 200, color: '#cfd8dc' },
  { id: 'silver', name: 'Silver', glyph: '☽' + T, cost: 2e10, mass: 1200, color: '#e8ecef' },
  { id: 'electrum', name: 'Electrum', glyph: '♅' + T, cost: 5e12, mass: 8e3, node: 'f.s7', color: '#e6c86e' },
  { id: 'crystal', name: 'Crystal', glyph: '♆' + T, cost: 2e15, mass: 6e4, node: 'f.s8', color: '#a8d8e8' },
  { id: 'lodestone', name: 'Lodestone', glyph: '⚳' + T, cost: 1e18, mass: 5e5, node: 'f.s9', color: '#7c6f64' },
  { id: 'meteoric', name: 'Meteoric Iron', glyph: '⚴' + T, cost: 1e21, mass: 5e6, node: 'f.s10', color: '#b0a090' },
];
