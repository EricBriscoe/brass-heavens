//! The Rust Decimal against break_infinity.js 2.2.0 (fixtures recorded with a
//! TypeScript script, `scripts/fixtures/decimal.ts` at de95a17, not kept).

use brass_engine::decimal::{Decimal, js_number_to_string};
use serde_json::Value;

fn fixtures() -> Vec<Value> {
    serde_json::from_str(include_str!("fixtures/decimal.json")).unwrap()
}

/// Numbers that JSON could not carry arrive as "NaN" / "Infinity" / "-Infinity".
fn n(v: &Value) -> f64 {
    match v {
        Value::Number(x) => x.as_f64().unwrap(),
        Value::String(s) => match s.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            other => panic!("unexpected number {other}"),
        },
        other => panic!("unexpected {other}"),
    }
}

fn d(v: &Value) -> Decimal {
    Decimal::parse(v.as_str().unwrap())
}

fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits() || (a == 0.0 && b == 0.0)
}

fn close(a: f64, b: f64) -> bool {
    same(a, b) || (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
}

#[test]
fn matches_break_infinity() {
    let mut failures = Vec::new();
    let mut inexact = 0;
    for c in fixtures() {
        let op = c["op"].as_str().unwrap();
        let got: Option<Decimal> = match op {
            "numstr" => {
                let s = js_number_to_string(n(&c["x"]));
                if s != c["s"].as_str().unwrap() {
                    failures.push(format!("{c}: got {s}"));
                }
                None
            }
            "parse" => Some(d(&c["a"])),
            "num" => Some(Decimal::from(n(&c["x"]))),
            "me" => Some(Decimal::from_mantissa_exponent(n(&c["x"]), n(&c["y"]))),
            "add" => Some(d(&c["a"]) + d(&c["b"])),
            "sub" => Some(d(&c["a"]) - d(&c["b"])),
            "mul" => Some(d(&c["a"]) * d(&c["b"])),
            "div" => Some(d(&c["a"]) / d(&c["b"])),
            "addn" => Some(d(&c["a"]) + Decimal::from(n(&c["x"]))),
            "subn" => Some(d(&c["a"]) - Decimal::from(n(&c["x"]))),
            "muln" => Some(d(&c["a"]) * n(&c["x"])),
            "divn" => Some(d(&c["a"]) / Decimal::from(n(&c["x"]))),
            "maxn" => Some(d(&c["a"]).max(Decimal::from(n(&c["x"])))),
            "pow" => Some(Decimal::pow(n(&c["x"]), n(&c["y"]))),
            "cmp" => {
                let (a, b) = (d(&c["a"]), d(&c["b"]));
                let got = (a.lt(b), a.gt(b), a.gte(b));
                let want = (
                    c["lt"].as_bool().unwrap(),
                    c["gt"].as_bool().unwrap(),
                    c["gte"].as_bool().unwrap(),
                );
                if got != want {
                    failures.push(format!("{c}: got {got:?}"));
                }
                None
            }
            "log10" | "tonum" => {
                let a = d(&c["a"]);
                let got = if op == "log10" {
                    a.log10()
                } else {
                    a.to_number()
                };
                let want = n(&c["r"]);
                if !same(got, want) {
                    if close(got, want) {
                        inexact += 1;
                    } else {
                        failures.push(format!("{c}: got {got}"));
                    }
                }
                None
            }
            other => panic!("unknown op {other}"),
        };
        if let Some(g) = got {
            let (m, e, s) = (n(&c["m"]), n(&c["e"]), c["s"].as_str().unwrap());
            if same(g.m, m) && same(g.e, e) && g.to_string() == s {
                continue;
            }
            // pow goes through libm: allow the last bit, never a different exponent.
            if op == "pow" && close(g.m, m) && same(g.e, e) {
                inexact += 1;
                continue;
            }
            failures.push(format!("{c}: got m={} e={} s={}", g.m, g.e, g));
        }
    }
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(
        inexact <= 10,
        "{inexact} results differ from JS in the last bits"
    );
}

#[test]
fn zero_and_ordering() {
    assert!(Decimal::ZERO.is_zero());
    assert_eq!(Decimal::from(0.0).to_string(), "0");
    assert!(Decimal::from(5.0).gte(Decimal::from(5.0)));
    assert!(Decimal::parse("1e+400").gt(Decimal::from(f64::MAX)));
    assert!(Decimal::parse("not a number").is_nan());
}
