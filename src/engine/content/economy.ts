/** Every balance constant that is not part of a content table. */
export const ECON = {
  mainspringCost: 15,
  escapement: { base: 100, growth: 4, mult: 1.2, maxLevel: 24 },
  mass: { minBase: 10, frac: 0.2, growth: 1.2, leadVigilGrowth: 1.18, milestoneEvery: 25, assayEvery: 20 },
  /** Lumen cost to reach each Train Depth (index = depth). */
  depthCosts: [0, 0, 4e3, 1e6, 1e9, 1e12, 1e16, 1e21],
  prime3Cost: 1.5e4,
  /** Hall h (0-based) multiplies sphere and depth costs by 10^(hallCostExp*h). */
  hallCostExp: 6,
  /** Starlight = floor(mult * 10^(k * (log10 BC - offset))) */
  starlight: { offset: 7, k: 0.1, mult: 3 },
  /** First Dawn needs a Grand Conjunction of six or more spheres at least this bright (log10). */
  firstDawnLog: 8.5,
  /** Polestars = floor(((log10 BC of the Age - offset) / div)^power) */
  polestar: { offset: 24, div: 4, power: 1.5 },
  /** G = (1 + starLogBonus * log10(1 + Starlight earned ever)) * (1 + polestarBonus * Polestars earned ever) */
  starLogBonus: 1,
  polestarBonus: 0.5,
  offlineBaseHours: 8,
  comet: { minSec: 600, maxSec: 1200, windowSec: 3, mult: 5 },
  crankLeadSec: 2,
  harmonistBudget: [0, 200, 5000, 40000],
} as const;
