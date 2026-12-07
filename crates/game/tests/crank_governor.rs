//! Ported from tests/crank.test.ts ("crank governor").

use brass_game::crank_governor::{CrankGovernor, GovernorOpts, Press, SlipInfo};
use std::cell::RefCell;
use std::rc::Rc;

/// The test's LCG, exactly as in the TypeScript test.
fn rng(mut seed: f64) -> impl FnMut() -> f64 {
    move || {
        seed = (seed * 1103515245.0 + 12345.0) % 2f64.powi(31);
        seed / 2f64.powi(31)
    }
}

#[test]
fn counts_a_fast_human_burst_in_full_and_hands_it_over_once() {
    let mut g = CrankGovernor::new(GovernorOpts::default());
    let mut r = rng(1.0);
    let mut t = 1000.0;
    for _ in 0..25 {
        t += 50.0 + r() * 60.0;
        assert_eq!(g.press(t, true), Press::Ok);
    }
    assert_eq!(g.take(), 25);
    assert_eq!(g.take(), 0);
}

#[test]
fn caps_a_flood_of_presses_at_about_20_a_second_after_a_burst_of_30() {
    let mut g = CrankGovernor::new(GovernorOpts::default());
    let mut r = rng(2.0);
    let mut t = 0.0;
    for _ in 0..2000 {
        t += 1.0 + r() * 4.0;
        g.press(t, true);
    }
    let n = g.take();
    assert!(n >= 30);
    assert!(n as f64 <= 30.0 + (t / 1000.0 * 20.0).ceil() + 1.0);
    assert_eq!(g.stats().dropped, 2000 - n);
}

#[test]
fn ignores_clicks_made_by_scripts() {
    let mut g = CrankGovernor::new(GovernorOpts::default());
    for i in 0..10 {
        assert_eq!(g.press(100.0 * i as f64, false), Press::Ignored);
    }
    assert_eq!(g.take(), 0);
    assert_eq!(g.stats().ignored, 10);
}

#[test]
fn slips_for_a_few_seconds_when_presses_come_at_machine_regular_intervals_then_catches_again() {
    let slips: Rc<RefCell<Vec<SlipInfo>>> = Rc::default();
    let seen = slips.clone();
    let mut g = CrankGovernor::new(GovernorOpts {
        on_slip: Some(Box::new(move |x| seen.borrow_mut().push(x))),
        ..Default::default()
    });
    let mut t = 0.0;
    let mut results = Vec::new();
    for _ in 0..40 {
        t += 50.0;
        results.push(g.press(t, true));
    }
    assert!(results.contains(&Press::Slipping));
    assert_eq!(slips.borrow().len(), 1);
    assert!((slips.borrow()[0].mean_ms - 50.0).abs() < 1e-5);
    assert!(g.take() <= 31);
    t += 50.0;
    assert_eq!(g.press(t, true), Press::Slipping);
    assert_eq!(g.take(), 0);
    t += 4000.0;
    assert_eq!(g.press(t, true), Press::Ok);
    assert_eq!(g.take(), 1);
}

#[test]
fn does_not_slip_for_human_jitter_or_for_slow_steady_clicking() {
    let mut g = CrankGovernor::new(GovernorOpts::default());
    let mut r = rng(3.0);
    let mut t = 0.0;
    for _ in 0..200 {
        t += 70.0 + r() * 40.0;
        assert_eq!(g.press(t, true), Press::Ok);
    }
    for _ in 0..60 {
        t += 400.0;
        assert_eq!(g.press(t, true), Press::Ok);
    }
    assert_eq!(g.stats().slips, 0);
}
