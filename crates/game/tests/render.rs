//! Canvas/SVG helpers that need no engine (src/render/{theme,rosette}.ts; tests/render.test.ts).

use brass_game::render::rosette::ratio_path;
use serde_json::Value;

#[test]
fn ratio_figures_match_the_typescript_codex() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("fixtures/ratio_path.json")).unwrap();
    for c in cases {
        let f = |k: &str| c[k].as_f64().unwrap();
        assert_eq!(
            ratio_path(f("a"), f("b"), f("s")),
            c["d"].as_str().unwrap(),
            "{c}"
        );
    }
}

#[test]
fn draws_one_segment_per_sample_and_different_ratios_differ() {
    let p = ratio_path(3.0, 2.0, 48.0);
    assert!(p.starts_with('M'));
    assert_eq!(p.matches('M').count(), 36);
    assert_ne!(ratio_path(5.0, 4.0, 48.0), p);
}
