//! Port of tests/harmonist.test.ts.

mod common;

use brass_engine::derived::periods_from;
use brass_engine::harmonist::{Goal, SearchInput, build_search_input, eval_tuning, search_tuning};
use brass_engine::jsmath::{log10, pow};
use brass_engine::math::mulberry32;
use brass_engine::resonance::all_res;
use brass_engine::tuning::{OrreryInput, avg_per_beat, compile_orrery};
use common::{Tuned, tuned_with};
use std::collections::BTreeMap;

fn strengths() -> BTreeMap<String, f64> {
    all_res().iter().map(|r| (r.key.clone(), r.tier)).collect()
}

fn combos(a: &[f64], k: usize) -> Vec<Vec<f64>> {
    fn go(a: &[f64], k: usize, start: usize, cur: &mut Vec<f64>, out: &mut Vec<Vec<f64>>) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        for i in start..=a.len() - (k - cur.len()) {
            cur.push(a[i]);
            go(a, k, i + 1, cur, out);
            cur.pop();
        }
    }
    let mut out = Vec::new();
    go(a, k, 0, &mut Vec::new(), &mut out);
    out
}

fn exhaustive(inp: &SearchInput) -> (Vec<f64>, f64) {
    let mut best = (Vec::new(), f64::NEG_INFINITY);
    for c in combos(&inp.candidates, inp.log_masses.len()) {
        let st = |k: &str| inp.strengths[k];
        let comp = compile_orrery(&OrreryInput {
            periods: c.clone(),
            log_masses: inp.log_masses.clone(),
            strength: &st,
            limit: inp.limit,
            log_g: 0.0,
            jet_only: false,
            comet_mult: None,
            overtones: false,
        });
        let v = avg_per_beat(&comp);
        if v > best.1 {
            best = (c, v);
        }
    }
    best
}

fn input(candidates: Vec<f64>, log_masses: Vec<f64>, limit: f64, max_cycle: f64) -> SearchInput {
    SearchInput {
        candidates,
        log_masses,
        strengths: strengths(),
        limit,
        log_g: 0.0,
        jet_only: false,
        overtones: false,
        goal: Goal::Income,
        max_cycle,
        coprime: false,
        other_periods: Vec::new(),
        sphere_idx: None,
    }
}

fn logs(xs: &[f64]) -> Vec<f64> {
    xs.iter().map(|&x| log10(x)).collect()
}

#[test]
fn finds_the_exhaustive_best_for_3_spheres_with_primes_2_and_3_at_depth_2() {
    let inp = input(
        periods_from(&[2.0, 3.0], 2.0),
        logs(&[1.0, 3.0, 10.0]),
        4.0,
        1e9,
    );
    let ex = exhaustive(&inp);
    let mut rng = mulberry32(1.0);
    let r = search_tuning(&inp, 5000.0, &mut || rng.next());
    let mut got = r.periods.clone();
    got.sort_by(f64::total_cmp);
    assert_eq!(got, ex.0);
    assert_eq!(ex.0, vec![2.0, 3.0, 6.0]);
}

#[test]
fn level_ii_budget_reaches_95_percent_of_the_exhaustive_best_on_the_limit_6_case() {
    let inp = input(
        periods_from(&[2.0, 3.0, 5.0], 4.0)
            .into_iter()
            .filter(|&p| p <= 60.0)
            .collect(),
        logs(&[1.0, 3.0, 10.0, 40.0, 200.0, 1200.0]),
        6.0,
        1e9,
    );
    let ex = exhaustive(&inp);
    let mut rng = mulberry32(2.0);
    let r = search_tuning(&inp, 5000.0, &mut || rng.next());
    assert!(pow(10.0, eval_tuning(&inp, &r.periods, None).avg - ex.1) > 0.95);
}

#[test]
fn respects_the_cycle_cap_and_the_coprime_constraint() {
    let mut inp = input(
        periods_from(&[2.0, 3.0, 5.0, 7.0], 3.0),
        vec![0.0, 0.5, 1.0, 1.6],
        8.0,
        50.0,
    );
    inp.coprime = true;
    let mut rng = mulberry32(3.0);
    let r = search_tuning(&inp, 3000.0, &mut || rng.next());
    let ps = &r.periods;
    for i in 0..ps.len() {
        for j in 0..i {
            let (mut a, mut b) = (ps[i], ps[j]);
            while b != 0.0 {
                (a, b) = (b, a % b);
            }
            assert_eq!(a, 1.0);
        }
    }
    assert!(eval_tuning(&inp, ps, None).full_l <= 50.0);
}

#[test]
fn bright_goal_prefers_the_larger_chord_within_the_cap() {
    let base = input(
        periods_from(&[2.0, 3.0], 4.0),
        vec![0.0, 0.5, 1.0],
        4.0,
        1000.0,
    );
    let mut r1 = mulberry32(4.0);
    let inc = search_tuning(&base, 3000.0, &mut || r1.next());
    let mut bright = base.clone();
    bright.goal = Goal::Bright;
    let mut r2 = mulberry32(4.0);
    let br = search_tuning(&bright, 3000.0, &mut || r2.next());
    assert!(
        eval_tuning(&base, &br.periods, None).full > eval_tuning(&base, &inc.periods, None).full
    );
}

#[test]
fn build_search_input_honours_vigil_rules() {
    let mut s = tuned_with(
        &[3.0, 9.0],
        Tuned {
            depth: 3.0,
            ..Tuned::default()
        },
    );
    s.vigil = Some("long".into());
    let inp = build_search_input(&s, 0, Goal::Income, 600.0);
    assert!(inp.candidates.iter().all(|&p| p >= 30.0));
    s.vigil = Some("silence".into());
    assert!(
        build_search_input(&s, 0, Goal::Income, 600.0)
            .candidates
            .iter()
            .all(|&p| p % 2.0 == 1.0)
    );
}

#[test]
fn the_brightest_goal_counts_resonances_against_the_other_halls() {
    // Alone, the longer period is brighter; against a Hall holding period 2, period 4 also
    // sounds 2:1 across the Halls (5:2 is past Limit 4).
    let mut inp = input(vec![4.0, 5.0], vec![0.0], 4.0, 1e6);
    inp.goal = Goal::Bright;
    let best = |inp: &SearchInput| {
        let mut r = mulberry32(1.0);
        search_tuning(inp, 50.0, &mut || r.next()).periods
    };
    assert_eq!(best(&inp), vec![5.0]);
    inp.other_periods = vec![2.0];
    assert_eq!(best(&inp), vec![4.0]);
}
