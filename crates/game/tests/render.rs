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

mod drawing {
    use brass_engine::state::{Star, new_game};
    use brass_engine::tuning::{Compiled, OrreryInput, compile_orrery};
    use brass_game::render::ephemeris::{conjunction_marks, horizon};
    use brass_game::render::orrery::nearest_star;
    use brass_game::render::plate::plate_names;
    use brass_game::render::rosette::{orbit_layout, pair_segments};

    fn compiled(periods: &[f64]) -> Compiled {
        let st = |_: &str| 1.0;
        compile_orrery(&OrreryInput {
            periods: periods.to_vec(),
            log_masses: vec![0.0; periods.len()],
            strength: &st,
            limit: 7.0,
            log_g: 0.0,
            jet_only: false,
            comet_mult: None,
            overtones: false,
        })
    }

    #[test]
    fn orbits_go_out_by_period_and_ties_keep_their_order() {
        let (order, radii) = orbit_layout(&[5.0, 2.0, 3.0, 2.0], 100.0);
        assert_eq!(order, vec![1, 3, 2, 0]);
        assert!(radii[1] < radii[3] && radii[3] < radii[2] && radii[2] < radii[0]);
        assert!((radii[1] - 100.0 * (0.26 + 0.72 * 0.5 / 4.0)).abs() < 1e-9);
    }

    #[test]
    fn a_pair_draws_one_segment_per_beat_of_its_shared_cycle_capped_at_720() {
        let s = pair_segments(2.0, 3.0, 10.0, 20.0, 50.0, 50.0);
        assert_eq!(s.len(), 6);
        // At t = 0 both spheres sit at the top.
        assert!((s[0][0] - 50.0).abs() < 1e-9 && (s[0][1] - 40.0).abs() < 1e-9);
        assert!((s[0][2] - 50.0).abs() < 1e-9 && (s[0][3] - 30.0).abs() < 1e-9);
        assert_eq!(pair_segments(997.0, 991.0, 1.0, 2.0, 0.0, 0.0).len(), 720);
        assert!(pair_segments(1999.0, 1997.0, 1.0, 2.0, 0.0, 0.0).is_empty());
    }

    #[test]
    fn conjunction_marks_are_unique_and_the_fullest_come_first() {
        let c = compiled(&[2.0, 3.0, 4.0]);
        let b2 = horizon(&c, 0.0, None);
        assert_eq!(b2, 48.0);
        let m = conjunction_marks(&c, 0.0, b2);
        assert_eq!(m[0], (12.0, 3));
        let mut ds: Vec<u64> = m.iter().map(|x| x.0 as u64).collect();
        ds.sort_unstable();
        ds.dedup();
        assert_eq!(ds.len(), m.len());
        assert!(m.windows(2).all(|w| w[0].1 >= w[1].1));
        assert!(m.iter().all(|&(d, n)| d <= b2 && n >= 2));
        // Mid-cycle, distances count from the current beat.
        let m5 = conjunction_marks(&c, 5.0, b2);
        assert!(m5.contains(&(7.0, 3)));
    }

    #[test]
    fn the_horizon_reaches_past_the_next_grand_conjunction_and_the_draft() {
        let c = compiled(&[2.0, 3.0, 5.0]);
        assert_eq!(c.full_l, 30.0);
        assert!((horizon(&c, 0.0, None) - 48.0).abs() < 1e-9);
        assert!((horizon(&c, 0.0, Some(100.0)) - 115.0).abs() < 1e-9);
        let big = compiled(&[7.0, 11.0, 13.0]);
        assert!((horizon(&big, 1.0, None) - 1000.0 * 1.15).abs() < 1e-9);
    }

    #[test]
    fn plate_names_list_eight_then_count_the_rest() {
        assert_eq!(plate_names(&["2:1", "3:2"]), "Octave, Fifth");
        let keys = ["2:1"; 10];
        assert!(plate_names(&keys).ends_with(", and 2 more"));
        assert_eq!(plate_names(&["99:98"]), "99:98");
    }

    #[test]
    fn the_nearest_star_within_eight_pixels_is_found() {
        let mut s = new_game(1.0);
        s.stars.clear();
        for (x, y) in [(0.1, 0.1), (0.5, 0.5), (0.52, 0.5)] {
            s.stars.push(Star {
                night: 1.0,
                log_bright: 3.0,
                periods: vec![2.0, 3.0],
                x,
                y,
                mag: 1.0,
            });
        }
        assert_eq!(nearest_star(&s, 100.0, 100.0, 51.5, 50.0), Some(2));
        assert_eq!(nearest_star(&s, 100.0, 100.0, 10.0, 12.0), Some(0));
        assert_eq!(nearest_star(&s, 100.0, 100.0, 80.0, 80.0), None);
    }
}
