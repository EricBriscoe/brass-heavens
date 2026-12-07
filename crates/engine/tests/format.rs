//! `String(x)`, `Number.prototype.toFixed`, `toExponential` and break_infinity's
//! `Decimal.toExponential`, checked against V8 (fixtures recorded with a TypeScript
//! script, `scripts/fixtures/numbers.ts` at de95a17, not kept; numbers are
//! exact bit patterns).

use brass_engine::decimal::{Decimal, js_number_to_string, js_to_exponential, js_to_fixed};
use serde_json::Value;

fn fixtures() -> Value {
    serde_json::from_str(include_str!("fixtures/format.json")).unwrap()
}

fn cases(key: &str) -> Vec<Vec<Value>> {
    fixtures()[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_array().unwrap().clone())
        .collect()
}

fn bits(v: &Value) -> f64 {
    f64::from_bits(u64::from_str_radix(v.as_str().unwrap(), 16).unwrap())
}

#[test]
fn string_of_a_number_matches_v8_including_exact_ties() {
    let all = cases("strings");
    assert!(all.len() > 10_000, "{} cases", all.len());
    let mut bad = Vec::new();
    for c in &all {
        let (x, want) = (bits(&c[0]), c[1].as_str().unwrap());
        let got = js_number_to_string(x);
        if got != want {
            bad.push(format!("{x:e}: {got} vs V8 {want}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} differ, e.g. {:?}",
        bad.len(),
        all.len(),
        &bad[..bad.len().min(5)]
    );
}

#[test]
fn the_two_ties_found_by_the_worker_port() {
    assert_eq!(
        js_number_to_string(754029805213213.0 / 8.0),
        "94253725651651.62"
    );
    assert_eq!(
        js_number_to_string(64354490594277.0 / 32.0),
        "2011077831071.1562"
    );
}

#[test]
fn to_fixed_matches_v8() {
    for c in cases("fixed") {
        let (x, f, want) = (bits(&c[0]), c[1].as_u64().unwrap(), c[2].as_str().unwrap());
        assert_eq!(js_to_fixed(x, f as usize), want, "({x}).toFixed({f})");
    }
}

#[test]
fn to_exponential_matches_v8() {
    for c in cases("exp") {
        let (x, f, want) = (bits(&c[0]), c[1].as_u64().unwrap(), c[2].as_str().unwrap());
        assert_eq!(
            js_to_exponential(x, f as usize),
            want,
            "({x}).toExponential({f})"
        );
    }
}

#[test]
fn decimal_to_exponential_matches_break_infinity() {
    for c in cases("dec") {
        let (s, f, want) = (
            c[0].as_str().unwrap(),
            c[1].as_u64().unwrap(),
            c[2].as_str().unwrap(),
        );
        assert_eq!(
            Decimal::parse(s).to_exponential(f as usize),
            want,
            "new Decimal({s}).toExponential({f})"
        );
    }
}
