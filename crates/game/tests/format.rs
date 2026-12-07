//! The Rust formatter against the TS one (fixtures from scripts/fixtures/format.ts), plus tests/format.test.ts.

use brass_engine::decimal::Decimal;
use brass_game::format::{Notation, fmt_dec, fmt_log, fmt_num, fmt_time};
use serde_json::Value;

fn n(v: &Value) -> f64 {
    match v {
        Value::Number(x) => x.as_f64().unwrap(),
        Value::String(s) => match s.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            o => panic!("{o}"),
        },
        o => panic!("{o}"),
    }
}

fn notation(v: &Value) -> Notation {
    match v.as_str().unwrap() {
        "scientific" => Notation::Scientific,
        "engineering" => Notation::Engineering,
        "named" => Notation::Named,
        o => panic!("{o}"),
    }
}

#[test]
fn matches_the_typescript_formatter() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("fixtures/format.json")).unwrap();
    let mut bad = Vec::new();
    for c in &cases {
        let got = match c["op"].as_str().unwrap() {
            "num" => fmt_num(n(&c["x"]), notation(&c["n"])),
            "dec" => fmt_dec(Decimal::parse(c["a"].as_str().unwrap()), notation(&c["n"])),
            "log" => fmt_log(n(&c["x"]), notation(&c["n"])),
            "time" => fmt_time(n(&c["x"])),
            o => panic!("{o}"),
        };
        if got != c["s"].as_str().unwrap() {
            bad.push(format!("{c} → got {got}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} differ:\n{}",
        bad.len(),
        cases.len(),
        bad.join("\n")
    );
}

#[test]
fn ported_format_tests() {
    let s = Notation::Scientific;
    assert_eq!(fmt_num(0.0, s), "0");
    assert_eq!(fmt_num(7.25, s), "7.25");
    assert_eq!(fmt_num(1234.0, s), "1,234");
    assert_eq!(fmt_num(999999.0, s), "999,999");
    assert_eq!(fmt_num(1.5e6, s), "1.50e6");
    assert_eq!(fmt_dec(Decimal::parse("1e400"), s), "1.00e400");
    assert_eq!(fmt_num(1.5e7, Notation::Engineering), "15.0e6");
    assert_eq!(fmt_num(1.5e7, Notation::Named), "15.0 million");
    assert_eq!(
        fmt_dec(Decimal::parse("2e400"), Notation::Named),
        "2.00e400"
    );
    assert_eq!(fmt_num(f64::NAN, s), "—");
    assert_eq!(fmt_num(f64::INFINITY, s), "∞");
    assert_eq!(fmt_log(f64::NEG_INFINITY, s), "0");
    assert_eq!(fmt_log(9.5, s), "3.16e9");
    assert_eq!(fmt_time(5.0), "0:05");
    assert_eq!(fmt_time(3725.0), "1:02:05");
    assert_eq!(fmt_time(f64::INFINITY), "never");
    assert_eq!(fmt_time(86400.0 * 400.0), "never");
}

#[test]
fn the_auto_dawn_toast_formats_starlight_like_the_top_bar() {
    use brass_game::format::{Notation, set_notation};
    set_notation(Notation::Scientific);
    assert_eq!(
        brass_game::game::auto_dawn_text(124_989_174.0),
        "Auto-Dawn: +1.25e8 Starlight"
    );
    assert_eq!(
        brass_game::game::auto_dawn_text(42.0),
        "Auto-Dawn: +42 Starlight"
    );
}
