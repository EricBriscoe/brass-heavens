//! `Number.prototype.toFixed`, `toExponential` and break_infinity's `Decimal.toExponential`,
//! checked against V8 (vectors from node; `{"$n": ...}` marks -0, infinities and NaN).

use brass_engine::decimal::{Decimal, js_to_exponential, js_to_fixed};
use brass_engine::js::{Json, parse_json, revive_numbers};

fn cases(key: &str) -> Vec<Vec<Json>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/format.json");
    let mut v = parse_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    // The reviver reads "-0" as Number("-0") = -0.
    revive_numbers(&mut v);
    v.get(key)
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .map(|c| c.as_array().unwrap().clone())
        .collect()
}

#[test]
fn to_fixed_matches_v8() {
    for c in cases("fixed") {
        let (x, f, want) = (
            c[0].as_f64().unwrap(),
            c[1].as_f64().unwrap(),
            c[2].as_str().unwrap(),
        );
        assert_eq!(js_to_fixed(x, f as usize), want, "({x}).toFixed({f})");
    }
}

#[test]
fn to_exponential_matches_v8() {
    for c in cases("exp") {
        let (x, f, want) = (
            c[0].as_f64().unwrap(),
            c[1].as_f64().unwrap(),
            c[2].as_str().unwrap(),
        );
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
            c[1].as_f64().unwrap(),
            c[2].as_str().unwrap(),
        );
        assert_eq!(
            Decimal::parse(s).to_exponential(f as usize),
            want,
            "new Decimal({s}).toExponential({f})"
        );
    }
}
