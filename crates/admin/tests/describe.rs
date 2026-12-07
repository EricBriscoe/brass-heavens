//! Log lines for recorded events, against the TypeScript dashboard (scripts/fixtures/describe.ts).

use brass_admin::describe::describe;
use serde_json::Value;

#[test]
fn matches_the_typescript_dashboard() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("fixtures/describe.json")).unwrap();
    let mut failures = Vec::new();
    for c in &cases {
        let got = describe(c["k"].as_str().unwrap(), c["data"].as_str());
        if got != c["s"].as_str().unwrap() {
            failures.push(format!("{c}\n   got {got:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
