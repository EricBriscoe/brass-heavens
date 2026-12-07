//! A port of break_infinity.js 2.2.0's `Decimal` (mantissa × 10^exponent), limited to what the game
//! uses, with the library's exact arithmetic so saves and simulations match the TypeScript game.
//!
//! Both fields are `f64`, as in JavaScript, so NaN states and the library's quirks carry over
//! (for example, a non-finite mantissa given to `from_mantissa_exponent` yields zero).
//! Transcendental functions come from `jsmath` (V8's own algorithms, in pure Rust), so native tests
//! and WebAssembly agree.

use std::fmt;
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::sync::OnceLock;

const MAX_SIGNIFICANT_DIGITS: f64 = 17.0;
const EXP_LIMIT: f64 = 9e15;
const NUMBER_EXP_MAX: f64 = 308.0;
const NUMBER_EXP_MIN: f64 = -324.0;
const ROUND_TOLERANCE: f64 = 1e-10;

/// 10^p for integer p in -323..=308, correctly rounded (the library's lookup table); NaN otherwise.
fn power_of_10(p: f64) -> f64 {
    static TABLE: OnceLock<Vec<f64>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (-323..=308)
            .map(|i| format!("1e{i}").parse().unwrap())
            .collect()
    });
    if p.fract() != 0.0 || !(-323.0..=308.0).contains(&p) {
        return f64::NAN;
    }
    table[(p + 323.0) as usize]
}

/// JavaScript's `Math.round`: halves go toward +∞.
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// JavaScript's `Math.pow` (see [`crate::jsmath::pow`]).
pub fn js_pow(x: f64, y: f64) -> f64 {
    crate::jsmath::pow(x, y)
}

fn is_integer(x: f64) -> bool {
    x.is_finite() && x.trunc() == x
}

fn is_safe_integer(x: f64) -> bool {
    is_integer(x) && x.abs() <= 9_007_199_254_740_991.0
}

/// The significant digits of a positive double's exact decimal value, when there are few enough
/// (at most 18 matter) that it can sit exactly halfway between two shortest outputs.
fn exact_digits(x: f64) -> Option<String> {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1u64 << 52) - 1);
    let (mut m, mut e) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | 1 << 52, biased - 1075)
    };
    if m == 0 {
        return None;
    }
    let zeros = m.trailing_zeros();
    m >>= zeros;
    e += zeros as i32;
    // x = m·2^e with m odd: m·2^e (e >= 0) or m·5^-e (e < 0) holds its digits. Past these bounds
    // there are more than 18 of them. Digits ending in zeros never make a tie: the two neighbours
    // would be 10^z apart with z <= e, and two outputs that far apart cannot both read back as x.
    let v = match e {
        0..=74 => u128::from(m) << e,
        -27..=-1 => u128::from(m) * 5u128.pow(e.unsigned_abs()),
        _ => return None,
    };
    Some(v.to_string())
}

/// `"129"` → `"130"`, or `None` when the carry adds a digit.
fn increment(digits: &str) -> Option<String> {
    let mut d = digits.as_bytes().to_vec();
    for i in (0..d.len()).rev() {
        if d[i] < b'9' {
            d[i] += 1;
            return String::from_utf8(d).ok();
        }
        d[i] = b'0';
    }
    None
}

/// ECMAScript's digits s and exponent n for x > 0 (x = 0.s × 10^n): the fewest digits that read
/// back as x, the closest to x among those, and on an exact tie the even one. Rust's shortest
/// output is the same, except that it breaks exact ties upward (94253725651651.625 → …63, where
/// V8 has …62). From the worker port (crates/worker/src/js.rs), which found the difference.
fn shortest_digits(x: f64) -> (String, i32) {
    let sci = format!("{x:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let n = exp.parse::<i32>().unwrap_or(0) + 1;
    if let Some(exact) = exact_digits(x)
        && exact.len() == digits.len() + 1
        && exact.ends_with('5')
    {
        let low = exact[..digits.len()].to_string();
        let even = if low.ends_with(['0', '2', '4', '6', '8']) {
            Some(low)
        } else {
            increment(&low)
        };
        if let Some(even) = even
            && even != digits
            && !even.ends_with('0')
            && format!("0.{even}e{n}").parse::<f64>() == Ok(x)
        {
            return (even, n);
        }
    }
    (digits, n)
}

/// JavaScript's `String(x)` for a number (ECMAScript Number::toString with radix 10).
pub fn js_number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x < 0.0 {
        return format!("-{}", js_number_to_string(-x));
    }
    if x.is_infinite() {
        return "Infinity".into();
    }
    let (digits, n) = shortest_digits(x);
    let k = digits.len() as i32;
    if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let sign = if n > 0 { "+" } else { "-" };
        let e = (n - 1).abs();
        if k == 1 {
            format!("{digits}e{sign}{e}")
        } else {
            format!("{}.{}e{sign}{e}", &digits[..1], &digits[1..])
        }
    }
}

/// Add one to a string of decimal digits (carrying; may grow by a digit).
fn increment_digits(d: &mut Vec<u8>) {
    for i in (0..d.len()).rev() {
        if d[i] == b'9' {
            d[i] = b'0';
        } else {
            d[i] += 1;
            return;
        }
    }
    d.insert(0, b'1');
}

/// `Number.prototype.toFixed(digits)`: rounds the exact binary value, ties away from zero.
pub fn js_to_fixed(x: f64, digits: usize) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return js_number_to_string(x);
    }
    let neg = x < 0.0;
    // Every double has a finite decimal expansion of at most 1074 fractional digits.
    let exact = format!("{:.1100}", x.abs());
    let (int_part, frac_part) = exact.split_once('.').expect("fractional digits");
    let mut d: Vec<u8> = int_part
        .bytes()
        .chain(frac_part.bytes().take(digits))
        .collect();
    if frac_part.as_bytes()[digits] >= b'5' {
        increment_digits(&mut d);
    }
    let body = String::from_utf8(d).expect("ascii");
    let out = if digits == 0 {
        body
    } else {
        let (i, f) = body.split_at(body.len() - digits);
        format!("{i}.{f}")
    };
    if neg { format!("-{out}") } else { out }
}

/// `Number.prototype.toExponential(digits)`: rounds the exact binary value, ties away from zero.
pub fn js_to_exponential(x: f64, digits: usize) -> String {
    if !x.is_finite() {
        return js_number_to_string(x);
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let (mut d, e): (Vec<u8>, i64) = if x == 0.0 {
        (vec![b'0'; digits + 1], 0)
    } else {
        // A double has at most 767 significant decimal digits.
        let exact = format!("{:.800e}", x.abs());
        let (mant, exp) = exact.split_once('e').expect("exponent");
        let all: Vec<u8> = mant.bytes().filter(|c| *c != b'.').collect();
        let mut d = all[..=digits].to_vec();
        let mut e: i64 = exp.parse().expect("exponent");
        if all[digits + 1] >= b'5' {
            increment_digits(&mut d);
            if d.len() > digits + 1 {
                d.pop();
                e += 1;
            }
        }
        (d, e)
    };
    let mut out = String::from(sign);
    out.push(d.remove(0) as char);
    if digits > 0 {
        out.push('.');
        out.push_str(std::str::from_utf8(&d).expect("ascii"));
    }
    out.push_str(&if e < 0 {
        format!("e-{}", -e)
    } else {
        format!("e+{e}")
    });
    out
}

/// JavaScript's `parseFloat`: the longest numeric prefix after leading white space, or NaN.
pub fn js_parse_float(s: &str) -> f64 {
    let t = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    if t[i..].starts_with("Infinity") {
        return if b.first() == Some(&b'-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - int_start;
    if i < b.len() && b[i] == b'.' {
        let frac_start = i + 1;
        let mut j = frac_start;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if digits > 0 || j > frac_start {
            digits += j - frac_start;
            i = j;
        }
    }
    if digits == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
    }
    let lit = &t[..i];
    // Rust does not accept "5." or ".5" without help in every form; normalize both.
    let lit = lit.replace(".e", "e").replace(".E", "E");
    let lit = lit.strip_suffix('.').unwrap_or(&lit).to_string();
    lit.parse().unwrap_or(f64::NAN)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decimal {
    /// Mantissa: 1 ≤ |m| < 10, or exactly 0.
    pub m: f64,
    /// Exponent: an integer between -9e15 and 9e15.
    pub e: f64,
}

impl Decimal {
    pub const ZERO: Decimal = Decimal { m: 0.0, e: 0.0 };
    const NAN: Decimal = Decimal {
        m: f64::NAN,
        e: f64::NAN,
    };

    fn normalize(mut self) -> Self {
        if self.m >= 1.0 && self.m < 10.0 {
            return self;
        }
        if self.m == 0.0 {
            return Self::ZERO;
        }
        let temp = crate::jsmath::log10(self.m.abs()).floor();
        self.m = if temp == NUMBER_EXP_MIN {
            self.m * 10.0 / 1e-323
        } else {
            self.m / power_of_10(temp)
        };
        self.e += temp;
        self
    }

    /// `Decimal.fromMantissaExponent`: normalized; a non-finite input gives zero, as in the library.
    pub fn from_mantissa_exponent(m: f64, e: f64) -> Self {
        if !m.is_finite() || !e.is_finite() {
            return Self::ZERO;
        }
        Decimal { m, e }.normalize()
    }

    fn me_nn(m: f64, e: f64) -> Self {
        Decimal { m, e }
    }

    /// `new Decimal(string)`. Invalid text gives NaN (the library throws; callers check `is_nan`).
    pub fn parse(s: &str) -> Self {
        if s.contains('e') {
            let mut parts = s.split('e');
            let m = js_parse_float(parts.next().unwrap_or(""));
            let e = js_parse_float(parts.next().unwrap_or(""));
            return Decimal { m, e }.normalize();
        }
        if s == "NaN" {
            return Self::NAN;
        }
        Self::from(js_parse_float(s))
    }

    pub fn is_nan(self) -> bool {
        self.m.is_nan() || self.e.is_nan()
    }

    pub fn is_zero(self) -> bool {
        self.m == 0.0
    }

    pub fn to_number(self) -> f64 {
        if !self.e.is_finite() {
            return f64::NAN;
        }
        if self.e > NUMBER_EXP_MAX {
            return if self.m > 0.0 {
                f64::INFINITY
            } else {
                f64::NEG_INFINITY
            };
        }
        if self.e < NUMBER_EXP_MIN {
            return 0.0;
        }
        if self.e == NUMBER_EXP_MIN {
            return if self.m > 0.0 { 5e-324 } else { -5e-324 };
        }
        let result = self.m * power_of_10(self.e);
        if !result.is_finite() || self.e < 0.0 {
            return result;
        }
        let rounded = js_round(result);
        if (rounded - result).abs() < ROUND_TOLERANCE {
            rounded
        } else {
            result
        }
    }

    pub fn abs(self) -> Self {
        Self::me_nn(self.m.abs(), self.e)
    }

    /// `decimal.mul(number)`: the library's number path, which differs from multiplying by a Decimal.
    pub fn mul_f64(self, x: f64) -> Self {
        if x < 1e307 && x > -1e307 {
            Self::from_mantissa_exponent(self.m * x, self.e)
        } else {
            Self::from_mantissa_exponent(self.m * 1e-307 * x, self.e + 307.0)
        }
    }

    pub fn recip(self) -> Self {
        Self::from_mantissa_exponent(1.0 / self.m, -self.e)
    }

    pub fn lt(self, other: Decimal) -> bool {
        if self.m == 0.0 {
            return other.m > 0.0;
        }
        if other.m == 0.0 {
            return self.m <= 0.0;
        }
        if self.e == other.e {
            return self.m < other.m;
        }
        if self.m > 0.0 {
            return other.m > 0.0 && self.e < other.e;
        }
        other.m > 0.0 || self.e > other.e
    }

    pub fn gt(self, other: Decimal) -> bool {
        if self.m == 0.0 {
            return other.m < 0.0;
        }
        if other.m == 0.0 {
            return self.m > 0.0;
        }
        if self.e == other.e {
            return self.m > other.m;
        }
        if self.m > 0.0 {
            return other.m < 0.0 || self.e > other.e;
        }
        other.m < 0.0 && self.e < other.e
    }

    pub fn gte(self, other: Decimal) -> bool {
        !self.lt(other)
    }

    pub fn lte(self, other: Decimal) -> bool {
        !self.gt(other)
    }

    pub fn max(self, other: Decimal) -> Self {
        if self.lt(other) { other } else { self }
    }

    pub fn min(self, other: Decimal) -> Self {
        if self.gt(other) { other } else { self }
    }

    pub fn log10(self) -> f64 {
        self.e + crate::jsmath::log10(self.m)
    }

    fn abs_log10(self) -> f64 {
        self.e + crate::jsmath::log10(self.m.abs())
    }

    /// `decimal.toExponential(places)`.
    pub fn to_exponential(self, places: usize) -> String {
        if self.is_nan() {
            return "NaN".into();
        }
        if self.e >= EXP_LIMIT {
            return if self.m > 0.0 {
                "Infinity"
            } else {
                "-Infinity"
            }
            .into();
        }
        if self.e <= -EXP_LIMIT || self.m == 0.0 {
            let zeros = if places > 0 {
                format!(".{}", "0".repeat(places))
            } else {
                String::new()
            };
            return format!("0{zeros}e+0");
        }
        if self.e > NUMBER_EXP_MIN && self.e < NUMBER_EXP_MAX {
            return js_to_exponential(self.to_number(), places);
        }
        let r = places as f64 + 1.0;
        let i = crate::jsmath::max(1.0, crate::jsmath::log10(self.m.abs()).ceil());
        let v = js_round(self.m * js_pow(10.0, r - i)) * js_pow(10.0, i - r);
        let sign = if self.e >= 0.0 { "+" } else { "" };
        format!(
            "{}e{sign}{}",
            js_to_fixed(v, crate::jsmath::max(r - i, 0.0) as usize),
            js_number_to_string(self.e)
        )
    }

    /// `Decimal.pow10(x)`.
    pub fn pow10(x: f64) -> Self {
        if is_integer(x) {
            return Self::me_nn(1.0, x);
        }
        Self::from_mantissa_exponent(js_pow(10.0, x % 1.0), x.trunc())
    }

    /// `Decimal.pow(base, exponent)` with two numbers, as the cost formulas call it.
    pub fn pow(base: f64, exponent: f64) -> Self {
        if base == 10.0 && is_integer(exponent) {
            return Self::me_nn(1.0, exponent);
        }
        Self::from(base).powf(exponent)
    }

    /// `decimal.pow(number)`.
    pub fn powf(self, n: f64) -> Self {
        let temp = self.e * n;
        if is_safe_integer(temp) {
            let m = js_pow(self.m, n);
            if m.is_finite() && m != 0.0 {
                return Self::from_mantissa_exponent(m, temp);
            }
        }
        let new_exponent = temp.trunc();
        let residue = temp - new_exponent;
        let m = js_pow(10.0, n * crate::jsmath::log10(self.m) + residue);
        if m.is_finite() && m != 0.0 {
            return Self::from_mantissa_exponent(m, new_exponent);
        }
        let result = Self::pow10(n * self.abs_log10());
        if self.m < 0.0 {
            let r = (n % 2.0).abs();
            return if r == 1.0 {
                -result
            } else if r == 0.0 {
                result
            } else {
                Self::NAN
            };
        }
        result
    }
}

impl From<f64> for Decimal {
    /// `new Decimal(number)`.
    fn from(v: f64) -> Self {
        if v.is_nan() {
            return Self::NAN;
        }
        if v == f64::INFINITY {
            return Self::me_nn(1.0, EXP_LIMIT);
        }
        if v == f64::NEG_INFINITY {
            return Self::me_nn(-1.0, EXP_LIMIT);
        }
        if v == 0.0 {
            return Self::ZERO;
        }
        let e = crate::jsmath::log10(v.abs()).floor();
        let m = if e == NUMBER_EXP_MIN {
            v * 10.0 / 1e-323
        } else {
            v / power_of_10(e)
        };
        Decimal { m, e }.normalize()
    }
}

impl fmt::Display for Decimal {
    /// `decimal.toString()`: plain below 1e21, otherwise `<mantissa>e±<exponent>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_nan() {
            return f.write_str("NaN");
        }
        if self.e >= EXP_LIMIT {
            return f.write_str(if self.m > 0.0 {
                "Infinity"
            } else {
                "-Infinity"
            });
        }
        if self.e <= -EXP_LIMIT || self.m == 0.0 {
            return f.write_str("0");
        }
        if self.e < 21.0 && self.e > -7.0 {
            return f.write_str(&js_number_to_string(self.to_number()));
        }
        let sign = if self.e >= 0.0 { "+" } else { "" };
        write!(
            f,
            "{}e{sign}{}",
            js_number_to_string(self.m),
            js_number_to_string(self.e)
        )
    }
}

impl Neg for Decimal {
    type Output = Decimal;
    fn neg(self) -> Decimal {
        Decimal::me_nn(-self.m, self.e)
    }
}

impl Add for Decimal {
    type Output = Decimal;
    fn add(self, other: Decimal) -> Decimal {
        if self.m == 0.0 {
            return other;
        }
        if other.m == 0.0 {
            return self;
        }
        let (big, small) = if self.e >= other.e {
            (self, other)
        } else {
            (other, self)
        };
        if big.e - small.e > MAX_SIGNIFICANT_DIGITS {
            return big;
        }
        let mantissa = js_round(1e14 * big.m + 1e14 * small.m * power_of_10(small.e - big.e));
        Decimal::from_mantissa_exponent(mantissa, big.e - 14.0)
    }
}

impl Sub for Decimal {
    type Output = Decimal;
    fn sub(self, other: Decimal) -> Decimal {
        self + -other
    }
}

impl Mul for Decimal {
    type Output = Decimal;
    fn mul(self, other: Decimal) -> Decimal {
        Decimal::from_mantissa_exponent(self.m * other.m, self.e + other.e)
    }
}

/// `decimal.mul(number)`: the library's number path.
impl Mul<f64> for Decimal {
    type Output = Decimal;
    fn mul(self, x: f64) -> Decimal {
        self.mul_f64(x)
    }
}

impl Div for Decimal {
    type Output = Decimal;
    // The library divides by multiplying with the reciprocal; keep its rounding.
    #[allow(clippy::suspicious_arithmetic_impl)]
    fn div(self, other: Decimal) -> Decimal {
        self * other.recip()
    }
}
