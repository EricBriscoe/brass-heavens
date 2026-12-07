//! `jsmath` against V8 (fixtures recorded on macOS arm64 with a TypeScript
//! script, `scripts/fixtures/jsmath.ts` at de95a17, not kept).
//!
//! `log` and `log10` are V8's fdlibm code as compiled for arm64 (with fused multiply-adds) and must
//! match bit for bit. V8's `Math.pow` there is the platform's libm, which cannot be ported, so `pow`
//! (fdlibm) may differ in the last bit only.

use brass_engine::jsmath;
use serde_json::Value;

fn bits(v: &Value) -> f64 {
    f64::from_bits(u64::from_str_radix(v.as_str().unwrap(), 16).unwrap())
}

fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

#[test]
fn log_and_log10_match_v8_bit_for_bit_and_pow_within_one_ulp() {
    let fx: Value = serde_json::from_str(include_str!("fixtures/jsmath.json")).unwrap();
    let mut failures = Vec::new();
    let (mut pows, mut pow_off) = (0, 0);
    for c in fx["cases"].as_array().unwrap() {
        let c = c.as_array().unwrap();
        let x = bits(&c[1]);
        match c[0].as_str().unwrap() {
            "log" => {
                let (got, want) = (jsmath::log(x), bits(&c[2]));
                if !same(got, want) {
                    failures.push(format!("log({x:e}) = {got:e}, V8 {want:e}"));
                }
            }
            "log10" => {
                let (got, want) = (jsmath::log10(x), bits(&c[2]));
                if !same(got, want) {
                    failures.push(format!("log10({x:e}) = {got:e}, V8 {want:e}"));
                }
            }
            "pow" => {
                let y = bits(&c[2]);
                let (got, want) = (jsmath::pow(x, y), bits(&c[3]));
                pows += 1;
                if !same(got, want) {
                    pow_off += 1;
                    let ulps = (got.to_bits() as i64 - want.to_bits() as i64).abs();
                    if !(got.is_finite() && want.is_finite() && ulps <= 1) {
                        failures.push(format!("pow({x:e}, {y:e}) = {got:e}, V8 {want:e}"));
                    }
                }
            }
            op => panic!("unknown op {op}"),
        }
    }
    println!("pow: {pow_off} of {pows} differ from V8 in the last bit");
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn integer_conversions_follow_ecmascript() {
    assert_eq!(jsmath::to_int32(4294967295.0), -1);
    assert_eq!(jsmath::to_int32(2147483648.0), -2147483648);
    assert_eq!(jsmath::to_int32(-1.5), -1);
    assert_eq!(jsmath::to_int32(f64::NAN), 0);
    assert_eq!(jsmath::to_int32(f64::INFINITY), 0);
    assert_eq!(jsmath::to_uint32(-1.0), 4294967295);
    assert_eq!(jsmath::to_uint32(1e10), 1410065408);
    assert_eq!(jsmath::imul(0x7fffffff, 3), 2147483645);
    assert_eq!(jsmath::imul(-5, 0x9e3779b1u32 as i32), -387276917);
}

#[test]
fn number_from_string_follows_ecmascript() {
    let n = jsmath::string_to_number;
    assert_eq!(n("Infinity"), f64::INFINITY);
    assert_eq!(n("-Infinity"), f64::NEG_INFINITY);
    assert_eq!(n("+Infinity"), f64::INFINITY);
    assert!(n("NaN").is_nan());
    assert!(n("inf").is_nan());
    assert!(n("12abc").is_nan());
    assert_eq!(n(""), 0.0);
    assert_eq!(n("  42\n"), 42.0);
    assert_eq!(n("0x10"), 16.0);
    assert_eq!(n("1e3"), 1000.0);
    assert_eq!(n(".5"), 0.5);
    assert_eq!(n("5."), 5.0);
    assert!(n(".").is_nan());
    assert!(n("-0x10").is_nan());
}

#[test]
fn max_and_min_follow_ecmascript() {
    assert!(jsmath::max(1.0, f64::NAN).is_nan());
    assert!(jsmath::min(f64::NAN, 1.0).is_nan());
    assert!(jsmath::max(-0.0, 0.0).is_sign_positive());
    assert!(jsmath::min(0.0, -0.0).is_sign_negative());
    assert_eq!(jsmath::max(2.0, 3.0), 3.0);
}
