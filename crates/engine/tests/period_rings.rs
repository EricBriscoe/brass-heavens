//! What a period would ring with the other spheres in the draft (the Workbench's period list).

mod common;

use brass_engine::derived::period_rings;
use brass_engine::state::ResState;
use common::{Tuned, tuned_with};

fn rings(s: &brass_engine::state::GameState, i: usize, p: f64) -> Vec<(usize, String, bool)> {
    period_rings(s, 0, i, p)
        .into_iter()
        .map(|r| (r.with, r.key, r.new))
        .collect()
}

// A new game is at Limit 4. Spheres 0, 1, 2 on periods 2, 3, 4.
#[test]
fn a_period_lists_what_it_would_ring_with_the_other_draft_spheres() {
    let mut s = tuned_with(&[2.0, 3.0, 4.0], Tuned::default());
    s.codex = Default::default();
    s.codex.insert(
        "3:2",
        ResState {
            insight: 0.0,
            discovered: true,
        },
    );
    assert_eq!(
        rings(&s, 0, 2.0),
        [(1, "3:2".into(), false), (2, "2:1".into(), true)]
    );
    assert_eq!(
        rings(&s, 0, 1.0),
        [(1, "3:1".into(), true), (2, "4:1".into(), true)]
    );
    // 3 with 3 is no resonance.
    assert_eq!(rings(&s, 0, 3.0), [(2, "4:3".into(), true)]);
    // 9:4 is past Limit 4.
    assert_eq!(rings(&s, 0, 9.0), [(1, "3:1".into(), true)]);
}

#[test]
fn spheres_unmounted_in_the_draft_are_left_out() {
    let mut s = tuned_with(&[2.0, 3.0, 4.0], Tuned::default());
    s.halls[0].spheres[2].draft_mounted = false;
    assert_eq!(period_rings(&s, 0, 0, 2.0).len(), 1);
    // An unmounted sphere's own list still shows what it would ring if mounted.
    let keys: Vec<String> = period_rings(&s, 0, 2, 6.0)
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(keys, ["3:1", "2:1"]);
}

// How a draft's income per beat would change with one sphere on another period.
#[test]
fn a_period_gain_matches_engaging_the_draft_with_that_period() {
    use brass_engine::actions::set_draft_period;
    use brass_engine::live::{compile_hall, draft_period_gain};
    use brass_engine::tuning::avg_per_beat;
    let s = tuned_with(&[2.0, 3.0, 4.0], Tuned::default());
    let avg =
        |s: &brass_engine::state::GameState| avg_per_beat(&compile_hall(s, 0, true).unwrap().c);
    assert_eq!(draft_period_gain(&s, 0, 0, 2.0), Some(0.0));
    for p in [1.0, 5.0, 6.0, 8.0, 12.0] {
        let mut t = s.clone();
        set_draft_period(&mut t, 0, 0, p);
        let want = avg(&t) - avg(&s);
        let got = draft_period_gain(&s, 0, 0, p).unwrap();
        assert!((got - want).abs() < 1e-12, "p {p}: {got} vs {want}");
    }
    // Sphere 0 on 5 rings nothing within Limit 4, so the draft loses its resonances with it.
    assert!(draft_period_gain(&s, 0, 0, 5.0).unwrap() < 0.0);
}

#[test]
fn a_sphere_unmounted_in_the_draft_has_no_gain() {
    use brass_engine::live::draft_period_gain;
    let mut s = tuned_with(&[2.0, 3.0, 4.0], Tuned::default());
    s.halls[0].spheres[2].draft_mounted = false;
    assert_eq!(draft_period_gain(&s, 0, 2, 6.0), None);
    assert!(draft_period_gain(&s, 0, 0, 2.0).is_some());
}

#[test]
fn a_period_another_draft_sphere_is_on_has_no_gain() {
    use brass_engine::live::{draft_period_gain, draft_period_gains};
    let mut s = tuned_with(&[2.0, 3.0, 4.0], Tuned::default());
    // Tin is on 3 and Iron on 4: Copper on either would share a period, which cannot be engaged.
    assert_eq!(draft_period_gain(&s, 0, 0, 3.0), None);
    assert_eq!(draft_period_gain(&s, 0, 0, 4.0), None);
    // Once Iron leaves the draft, its period is free.
    s.halls[0].spheres[2].draft_mounted = false;
    let gains = draft_period_gains(&s, 0, 0, &[1.0, 3.0, 4.0]);
    assert!(gains[0].is_some() && gains[2].is_some());
    assert_eq!(gains[1], None);
    assert_eq!(gains[0], draft_period_gain(&s, 0, 0, 1.0));
}

// A period is allowed exactly when choosing it keeps a valid draft valid, under each Vigil's rule.
#[test]
fn a_period_is_allowed_exactly_when_the_draft_stays_valid() {
    use brass_engine::actions::{period_allowed, set_draft_period, validate_draft};
    use brass_engine::derived::periods_list;
    for (vigil, start) in [
        (None, [2.0, 3.0, 4.0]),
        (Some("silence"), [3.0, 5.0, 9.0]),
        (Some("long"), [30.0, 45.0, 60.0]),
        (Some("strangers"), [2.0, 3.0, 5.0]),
    ] {
        let mut s = tuned_with(&start, Tuned::default());
        s.vigil = vigil.map(String::from);
        assert_eq!(validate_draft(&s), Vec::<String>::new(), "{vigil:?} start");
        let (mut allowed, mut barred) = (0, 0);
        for i in 0..3 {
            for p in periods_list(&s, 0) {
                let mut t = s.clone();
                set_draft_period(&mut t, 0, i, p);
                let ok = validate_draft(&t).is_empty();
                assert_eq!(
                    period_allowed(&s, 0, i, p),
                    ok,
                    "{vigil:?}: sphere {i} on {p}"
                );
                if ok { allowed += 1 } else { barred += 1 }
            }
        }
        assert!(
            allowed > 0 && barred > 0,
            "{vigil:?}: {allowed} allowed, {barred} barred"
        );
    }
}

#[test]
fn an_unmounted_spheres_period_does_not_bar_others() {
    use brass_engine::actions::period_allowed;
    let mut s = tuned_with(&[2.0, 3.0, 4.0], Tuned::default());
    assert!(!period_allowed(&s, 0, 0, 4.0));
    s.halls[0].spheres[2].draft_mounted = false;
    assert!(period_allowed(&s, 0, 0, 4.0));
}
