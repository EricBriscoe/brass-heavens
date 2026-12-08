//! Number and time formatting, matching the TypeScript game's `format.ts` character for character
//! (including JavaScript's `toFixed`/`toPrecision` rounding, which rounds exact halves up).

use brass_engine::decimal::{Decimal, js_number_to_string, js_parse_float, js_pow};
use std::cell::Cell;

/// How large numbers are written (a player setting).
pub use brass_engine::state::Notation;

thread_local! {
    static CURRENT: Cell<Notation> = const { Cell::new(Notation::Scientific) };
}

pub fn set_notation(n: Notation) {
    CURRENT.with(|c| c.set(n));
}

pub fn notation() -> Notation {
    CURRENT.with(|c| c.get())
}

const NAMES: [&str; 12] = [
    "",
    "thousand",
    "million",
    "billion",
    "trillion",
    "quadrillion",
    "quintillion",
    "sextillion",
    "septillion",
    "octillion",
    "nonillion",
    "decillion",
];

/// Add one to a string of decimal digits ("199" → "200", "99" → "100").
fn increment(digits: &str) -> String {
    let mut b = digits.as_bytes().to_vec();
    let mut i = b.len();
    loop {
        if i == 0 {
            b.insert(0, b'1');
            break;
        }
        i -= 1;
        if b[i] == b'9' {
            b[i] = b'0';
        } else {
            b[i] += 1;
            break;
        }
    }
    String::from_utf8(b).unwrap()
}

/// True when `rest` (the exact digits after the last kept one) is exactly one half.
fn is_tie(rest: &str) -> bool {
    rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0')
}

/// JavaScript's `x.toFixed(f)`.
pub fn js_to_fixed(x: f64, f: usize) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.abs() >= 1e21 {
        return js_number_to_string(x);
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let ax = x.abs();
    // Rust rounds exact halves to even; JavaScript rounds them up. Only exact halves differ.
    let long = format!("{ax:.prec$}", prec = f + 60);
    let (int, frac) = long.split_once('.').unwrap();
    if !is_tie(&frac[f..]) {
        return format!("{sign}{ax:.f$}");
    }
    let up = increment(&format!("{int}{}", &frac[..f]));
    if f == 0 {
        return format!("{sign}{up}");
    }
    let (a, b) = up.split_at(up.len() - f);
    format!("{sign}{a}.{b}")
}

/// JavaScript's `x.toPrecision(p)` for finite x.
pub fn js_to_precision(x: f64, p: usize) -> String {
    if !x.is_finite() {
        return js_number_to_string(x);
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let ax = x.abs();
    let (mut digits, mut e) = if ax == 0.0 {
        ("0".repeat(p), 0i64)
    } else {
        let long = format!("{ax:.prec$e}", prec = p - 1 + 60);
        let (mant, exp) = long.split_once('e').unwrap();
        let all: String = mant.chars().filter(|c| *c != '.').collect();
        let e: i64 = exp.parse().unwrap();
        if is_tie(&all[p..]) {
            (increment(&all[..p]), e)
        } else {
            let short = format!("{ax:.prec$e}", prec = p - 1);
            let (mant, exp) = short.split_once('e').unwrap();
            (
                mant.chars().filter(|c| *c != '.').collect(),
                exp.parse().unwrap(),
            )
        }
    };
    if digits.len() > p {
        digits.truncate(p);
        e += 1;
    }
    let p = p as i64;
    if e < -6 || e >= p {
        let m = if p > 1 {
            format!("{}.{}", &digits[..1], &digits[1..])
        } else {
            digits
        };
        let es = if e >= 0 { "+" } else { "-" };
        return format!("{sign}{m}e{es}{}", e.abs());
    }
    if e == p - 1 {
        return format!("{sign}{digits}");
    }
    if e >= 0 {
        let k = (e + 1) as usize;
        return format!("{sign}{}.{}", &digits[..k], &digits[k..]);
    }
    format!("{sign}0.{}{digits}", "0".repeat((-(e + 1)) as usize))
}

/// `Math.floor(x).toLocaleString('en-US')` for |x| < 1e15.
fn grouped(x: f64) -> String {
    let v = x.floor() as i64;
    let s = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if v < 0 { format!("-{out}") } else { out }
}

fn small(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let a = x.abs();
    if a >= 1000.0 {
        return grouped(x);
    }
    if a >= 100.0 {
        return js_to_fixed(x, 0);
    }
    let places = if a >= 10.0 { 1 } else { 2 };
    js_number_to_string(js_parse_float(&js_to_fixed(x, places)))
}

/// m in [1, 10).
fn big(m: f64, mut e: f64, notation: Notation) -> String {
    if notation == Notation::Scientific {
        let mut t = js_to_fixed(m, 2);
        if t == "10.00" {
            t = "1.00".into();
            e += 1.0;
        }
        return format!("{t}e{}", js_number_to_string(e));
    }
    let e3 = (e / 3.0).floor() * 3.0;
    let mut m3 = m * js_pow(10.0, e - e3);
    let mut t = js_to_precision(m3, 3);
    let name = |i: f64| -> Option<&'static str> {
        (i >= 0.0 && i < NAMES.len() as f64)
            .then(|| NAMES[i as usize])
            .filter(|n| !n.is_empty())
    };
    if js_parse_float(&t) >= 1000.0 {
        m3 /= 1000.0;
        t = js_to_precision(m3, 3);
        return match (notation, name((e3 + 3.0) / 3.0)) {
            (Notation::Named, Some(n)) => format!("{t} {n}"),
            _ => format!("{t}e{}", js_number_to_string(e3 + 3.0)),
        };
    }
    if notation == Notation::Named {
        return match name(e3 / 3.0) {
            Some(n) => format!("{t} {n}"),
            None => big(m, e, Notation::Scientific),
        };
    }
    format!("{t}e{}", js_number_to_string(e3))
}

pub fn fmt_num(x: f64, notation: Notation) -> String {
    if x.is_nan() {
        return "—".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "∞".into() } else { "-∞".into() };
    }
    if x.abs() < 1e6 {
        return small(x);
    }
    let e = libm::log10(x.abs()).floor();
    let sign = if x < 0.0 { "-" } else { "" };
    format!("{sign}{}", big(x.abs() / js_pow(10.0, e), e, notation))
}

pub fn fmt_dec(x: Decimal, notation: Notation) -> String {
    if x.is_nan() {
        return "—".into();
    }
    if x.e < 6.0 {
        return fmt_num(x.to_number(), notation);
    }
    let sign = if x.m < 0.0 { "-" } else { "" };
    format!("{sign}{}", big(x.m.abs(), x.e, notation))
}

/// Format a value given as log10.
pub fn fmt_log(l: f64, notation: Notation) -> String {
    if l == f64::NEG_INFINITY || l.is_nan() {
        return "0".into();
    }
    if l < 6.0 {
        return small(js_pow(10.0, l));
    }
    let e = l.floor();
    big(js_pow(10.0, l - e), e, notation)
}

/// `fmt_num` in the player's current notation.
pub fn fmt(x: f64) -> String {
    fmt_num(x, notation())
}

pub fn fmt_time(sec: f64) -> String {
    if !sec.is_finite() || sec > 365.0 * 86400.0 {
        return "never".into();
    }
    let sec = sec.ceil().max(0.0);
    let d = (sec / 86400.0).floor();
    let h = ((sec % 86400.0) / 3600.0).floor();
    let m = ((sec % 3600.0) / 60.0).floor();
    let ss = format!("{:02}", (sec % 60.0) as i64);
    if d > 0.0 {
        return format!("{d}d {h}h");
    }
    if h > 0.0 {
        return format!("{h}:{:02}:{ss}", m as i64);
    }
    format!("{m}:{ss}")
}

/// `fmt_log` in the player's current notation (`fmtLog(l)`).
pub fn fmt_l(l: f64) -> String {
    fmt_log(l, notation())
}

/// `fmt_dec` in the player's current notation (`fmt(decimal)`).
pub fn fmt_d(x: Decimal) -> String {
    fmt_dec(x, notation())
}

/// How an income ratio (new ÷ old) reads: Greater for more, Less for less, None when within half
/// a percent either way, which the Workbench calls "same as now".
pub fn income_change(ratio: f64) -> Option<std::cmp::Ordering> {
    if ratio > 1.005 {
        Some(std::cmp::Ordering::Greater)
    } else if ratio < 0.995 {
        Some(std::cmp::Ordering::Less)
    } else {
        None
    }
}
