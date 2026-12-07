export const MAX_SAFE = Number.MAX_SAFE_INTEGER;

export function gcd(a: number, b: number): number {
  while (b) [a, b] = [b, a % b];
  return a;
}

/** Least common multiple; Infinity when the result would exceed 2^53 (treated as "never"). */
export function lcmSafe(a: number, b: number): number {
  if (!Number.isFinite(a) || !Number.isFinite(b)) return Infinity;
  const q = a / gcd(a, b);
  if (q > MAX_SAFE / b) return Infinity;
  return q * b;
}

export function lcmAll(xs: number[]): number {
  let l = 1;
  for (const x of xs) l = lcmSafe(l, x);
  return l;
}

export function largestPrimeFactor(n: number): number {
  let best = 1;
  for (let p = 2; p * p <= n; p++) while (n % p === 0) { best = p; n /= p; }
  return n > 1 ? Math.max(best, n) : best;
}

export function popcount(x: number): number {
  let c = 0;
  while (x) { x &= x - 1; c++; }
  return c;
}

/** Number of multiples of L in (b0, b1]. */
export function multiplesIn(L: number, b0: number, b1: number): number {
  if (L === Infinity) return 0;
  return Math.floor(b1 / L) - Math.floor(b0 / L);
}

/** log10(10^a + 10^b) without overflow. */
export function logAdd(a: number, b: number): number {
  if (a === -Infinity) return b;
  if (b === -Infinity) return a;
  const m = Math.max(a, b);
  return m + Math.log10(10 ** (a - m) + 10 ** (b - m));
}

/** Deterministic PRNG (mulberry32). */
export function mulberry32(seed: number): () => number {
  let t = seed >>> 0;
  return () => {
    t = (t + 0x6d2b79f5) >>> 0;
    let r = Math.imul(t ^ (t >>> 15), 1 | t);
    r = (r + Math.imul(r ^ (r >>> 7), 61 | r)) ^ r;
    return ((r ^ (r >>> 14)) >>> 0) / 4294967296;
  };
}
