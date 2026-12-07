import { gcd, largestPrimeFactor } from './math';
import { RES_NAMES } from './content/names';

export interface ResDef {
  key: string;
  a: number;
  b: number;
  /** Strength per mastery level (spec 5.4). */
  tier: number;
  /** Largest prime in a*b. */
  prime: number;
  name: string;
  index: number;
}

export interface Ratio { a: number; b: number; key: string }

/** Period ratio reduced to lowest terms with a > b; null for equal periods. */
export function ratioKey(p: number, q: number): Ratio | null {
  if (p === q) return null;
  const g = gcd(p, q);
  const a = Math.max(p, q) / g;
  const b = Math.min(p, q) / g;
  return { a, b, key: `${a}:${b}` };
}

const TIER: Record<number, number> = { 2: 0.5, 3: 0.5, 5: 0.75, 7: 1, 11: 1.25, 13: 1.5 };

function build(): ResDef[] {
  const out: ResDef[] = [];
  for (let a = 2; a <= 16; a++)
    for (let b = 1; b < a; b++) {
      if (gcd(a, b) !== 1) continue;
      const prime = largestPrimeFactor(a * b);
      const key = `${a}:${b}`;
      out.push({ key, a, b, prime, tier: TIER[prime] ?? 0.5, name: RES_NAMES[key] ?? key, index: out.length });
    }
  return out;
}

/** All 79 resonances that exist at Limit 16, ordered by a then b. */
export const ALL_RES: ResDef[] = build();
export const RES_BY_KEY: Map<string, ResDef> = new Map(ALL_RES.map((r) => [r.key, r]));

export function resonancesAtLimit(limit: number): ResDef[] {
  return ALL_RES.filter((r) => r.a <= limit);
}

/** Mastery level from Insight (spec 5.4). */
export function levelFromInsight(insight: number): number {
  return 1 + Math.floor(Math.log(1 + insight / 100) / Math.log(4));
}

/** Insight needed to reach a level. */
export function insightForLevel(level: number): number {
  return 100 * (4 ** (level - 1) - 1);
}
