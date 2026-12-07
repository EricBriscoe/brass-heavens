//! Integer helpers on f64 and the seeded PRNG (`src/engine/math.ts`).

use crate::jsmath;

pub const MAX_SAFE: f64 = 9_007_199_254_740_991.0;

/// JavaScript truthiness of a number.
fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

pub fn gcd(mut a: f64, mut b: f64) -> f64 {
    // Whole numbers take an integer Euclid: the same remainders as the float `%` (which is exact
    // on integers), without a libm `fmod` per step.
    if a >= 0.0 && b > 0.0 && a <= MAX_SAFE && b <= MAX_SAFE && a.fract() == 0.0 && b.fract() == 0.0
    {
        let (mut x, mut y) = (a as u64, b as u64);
        while y != 0 {
            (x, y) = (y, x % y);
        }
        return x as f64;
    }
    while truthy(b) {
        (a, b) = (b, a % b);
    }
    a
}

/// Least common multiple; Infinity when the result would exceed 2^53 (treated as "never").
pub fn lcm_safe(a: f64, b: f64) -> f64 {
    if !a.is_finite() || !b.is_finite() {
        return f64::INFINITY;
    }
    let q = a / gcd(a, b);
    if q > MAX_SAFE / b {
        return f64::INFINITY;
    }
    q * b
}

pub fn lcm_all(xs: &[f64]) -> f64 {
    let mut l = 1.0;
    for &x in xs {
        l = lcm_safe(l, x);
    }
    l
}

pub fn largest_prime_factor(mut n: f64) -> f64 {
    let mut best = 1.0;
    let mut p = 2.0;
    while p * p <= n {
        while n % p == 0.0 {
            best = p;
            n /= p;
        }
        p += 1.0;
    }
    if n > 1.0 { jsmath::max(best, n) } else { best }
}

pub fn popcount(x: usize) -> u32 {
    x.count_ones()
}

/// Number of multiples of L in (b0, b1].
pub fn multiples_in(l: f64, b0: f64, b1: f64) -> f64 {
    if l == f64::INFINITY {
        return 0.0;
    }
    (b1 / l).floor() - (b0 / l).floor()
}

/// log10(10^a + 10^b) without overflow.
pub fn log_add(a: f64, b: f64) -> f64 {
    if a == f64::NEG_INFINITY {
        return b;
    }
    if b == f64::NEG_INFINITY {
        return a;
    }
    let m = jsmath::max(a, b);
    m + jsmath::log10(jsmath::pow(10.0, a - m) + jsmath::pow(10.0, b - m))
}

/// Deterministic PRNG (mulberry32). `mulberry32(seed)` in TypeScript returns a closure; here call
/// [`Mulberry32::next`] (or pass `&mut || rng.next()` where a generator closure is wanted).
#[derive(Clone, Debug)]
pub struct Mulberry32 {
    t: u32,
}

impl Mulberry32 {
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.t = self.t.wrapping_add(0x6d2b_79f5);
        let t = self.t;
        let mut r = (t ^ (t >> 15)).wrapping_mul(1 | t);
        r = r.wrapping_add((r ^ (r >> 7)).wrapping_mul(61 | r)) ^ r;
        (r ^ (r >> 14)) as f64 / 4_294_967_296.0
    }
}

/// `mulberry32(seed)`: the seed is taken modulo 2^32, as `seed >>> 0` does.
pub fn mulberry32(seed: f64) -> Mulberry32 {
    Mulberry32 {
        t: jsmath::to_uint32(seed),
    }
}
