//! Port of tests/tuning.test.ts.

mod common;

use brass_engine::jsmath::pow;
use brass_engine::math::{gcd, lcm_safe};
use brass_engine::resonance::{ratio_key, resonances_at_limit};
use brass_engine::tuning::{OrreryInput, avg_per_beat, brightest_in, compile_orrery, payout_over};
use common::close_to;

fn rng(mut seed: u64) -> impl FnMut() -> f64 {
    move || {
        seed = (seed * 1664525 + 1013904223) % (1 << 32);
        seed as f64 / 4294967296.0
    }
}

/// Reference: rule 5.3 evaluated beat by beat.
fn brute(
    periods: &[f64],
    masses: &[f64],
    limit: f64,
    strength: &dyn Fn(&str) -> f64,
    b0: f64,
    b1: f64,
) -> f64 {
    let mut total = 0.0;
    let mut b = b0 + 1.0;
    while b <= b1 {
        let s: Vec<usize> = (0..periods.len())
            .filter(|&i| b % periods[i] == 0.0)
            .collect();
        b += 1.0;
        if s.is_empty() {
            continue;
        }
        let mut sum = 0.0;
        for &i in &s {
            sum += masses[i] * periods[i];
        }
        let mut res: Vec<String> = Vec::new();
        for &i in &s {
            for &j in &s {
                if i < j
                    && let Some(r) = ratio_key(periods[i], periods[j])
                    && r.a <= limit
                    && !res.contains(&r.key)
                {
                    res.push(r.key);
                }
            }
        }
        let mut m = 1.0;
        for k in &res {
            m *= 1.0 + strength(k);
        }
        total += sum * m;
    }
    total
}

fn input<'a>(
    periods: &[f64],
    log_masses: Vec<f64>,
    strength: &'a dyn Fn(&str) -> f64,
    limit: f64,
) -> OrreryInput<'a> {
    OrreryInput {
        periods: periods.to_vec(),
        log_masses,
        strength,
        limit,
        log_g: 0.0,
        jet_only: false,
        comet_mult: None,
        overtones: false,
    }
}

fn logs(xs: &[f64]) -> Vec<f64> {
    xs.iter().map(|&x| brass_engine::jsmath::log10(x)).collect()
}

#[test]
fn math_gcd_and_lcm() {
    assert_eq!(gcd(12.0, 18.0), 6.0);
    assert_eq!(lcm_safe(4.0, 6.0), 12.0);
}

/// Not in the TypeScript suite: the integer fast path of `gcd` gives what the float Euclid
/// (`while (b) [a, b] = [b, a % b]`) gives, bit for bit, including off the fast path.
#[test]
fn math_gcd_matches_the_float_euclid() {
    fn float_gcd(mut a: f64, mut b: f64) -> f64 {
        while b != 0.0 && !b.is_nan() {
            (a, b) = (b, a % b);
        }
        a
    }
    let xs = [
        0.0,
        -0.0,
        1.0,
        2.0,
        3.0,
        6.0,
        12.0,
        18.0,
        60.0,
        2520.0,
        4_294_967_296.0,
        9_007_199_254_740_991.0,
        9_007_199_254_740_992.0,
        -4.0,
        1.5,
        0.25,
        f64::NAN,
        f64::INFINITY,
    ];
    for &a in &xs {
        for &b in &xs {
            let (got, want) = (gcd(a, b), float_gcd(a, b));
            assert!(
                got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan()),
                "gcd({a}, {b}): {got} vs {want}"
            );
        }
    }
}

#[test]
fn math_lcm_above_2_pow_53_is_infinity() {
    assert_eq!(
        lcm_safe(2f64.powi(40) + 1.0, 2f64.powi(40) - 1.0),
        f64::INFINITY
    );
}

#[test]
fn resonances_counts_per_limit_match_the_spec() {
    let counts: Vec<usize> = [4.0, 6.0, 8.0, 10.0, 12.0, 16.0]
        .iter()
        .map(|&n| resonances_at_limit(n).len())
        .collect();
    assert_eq!(counts, vec![5, 11, 21, 31, 45, 79]);
}

#[test]
fn resonances_ratio_key_reduces_and_orders() {
    let r = ratio_key(6.0, 4.0).unwrap();
    assert_eq!((r.a, r.b, r.key.as_str()), (3.0, 2.0, "3:2"));
    assert!(ratio_key(5.0, 5.0).is_none());
}

#[test]
fn resonances_tiers_follow_the_largest_prime() {
    let t = |k: &str| {
        resonances_at_limit(16.0)
            .iter()
            .find(|r| r.key == k)
            .unwrap()
            .tier
    };
    assert_eq!(t("2:1"), 0.5);
    assert_eq!(t("3:2"), 0.5);
    assert_eq!(t("5:4"), 0.75);
    assert_eq!(t("7:4"), 1.0);
    assert_eq!(t("11:8"), 1.25);
    assert_eq!(t("13:12"), 1.5);
}

#[test]
fn closed_form_matches_brute_force_over_random_tunings() {
    let mut r = rng(7);
    let pool = [
        1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 9.0, 10.0, 12.0, 15.0, 16.0, 18.0, 20.0, 24.0, 7.0,
        14.0, 21.0,
    ];
    let mut worst: f64 = 0.0;
    for _ in 0..300 {
        let n = 2 + (r() * 6.0).floor() as usize;
        // The TypeScript test shuffles with a random sort comparator; a Fisher-Yates shuffle on the
        // same generator serves the same purpose.
        let mut ps = pool.to_vec();
        for k in (1..ps.len()).rev() {
            let j = (r() * (k + 1) as f64).floor() as usize;
            ps.swap(k, j);
        }
        ps.truncate(n);
        let ms: Vec<f64> = ps.iter().map(|_| 1.0 + (r() * 50.0).floor()).collect();
        let limit = [4.0, 6.0, 8.0, 16.0][(r() * 4.0).floor() as usize];
        let strength = |key: &str| 0.5 + (key.len() % 3) as f64 * 0.25;
        let c = compile_orrery(&input(&ps, logs(&ms), &strength, limit));
        let b0 = (r() * 500.0).floor();
        let b1 = b0 + (r() * 3000.0).floor();
        let got = pow(10.0, payout_over(&c, b0, b1, false));
        let want = brute(&ps, &ms, limit, &strength, b0, b1);
        if want > 0.0 {
            worst = worst.max((got - want).abs() / want);
        }
    }
    assert!(worst < 1e-9, "worst {worst}");
}

#[test]
fn spec_5_7_worked_example_grand_conjunction_at_beat_12_pays_555_x_1_5_pow_5() {
    let st = |_: &str| 0.5;
    let c = compile_orrery(&input(
        &[3.0, 4.0, 6.0, 12.0],
        logs(&[1.0, 3.0, 10.0, 40.0]),
        &st,
        4.0,
    ));
    assert_eq!(c.full_l, 12.0);
    assert_eq!(c.full_res_count, 5);
    let want = 555.0 * 1.5f64.powi(5);
    close_to(pow(10.0, payout_over(&c, 11.0, 12.0, false)), want, 6);
    close_to(pow(10.0, brightest_in(&c, 0.0, 12.0, false)), want, 6);
}

#[test]
fn comet_multiplies_only_conjunctions() {
    let st = |_: &str| 0.5;
    let mut inp = input(&[2.0, 3.0], vec![0.0, 0.0], &st, 4.0);
    inp.comet_mult = Some(5.0);
    let c = compile_orrery(&inp);
    close_to(
        pow(10.0, payout_over(&c, 0.0, 6.0, false)),
        2.0 + 3.0 + 2.0 + 7.5,
        9,
    );
    close_to(
        pow(10.0, payout_over(&c, 0.0, 6.0, true)),
        2.0 + 3.0 + 2.0 + 37.5,
        9,
    );
}

#[test]
fn average_per_beat_equals_payout_over_one_full_cycle_over_l() {
    let st = |_: &str| 0.5;
    let c = compile_orrery(&input(&[2.0, 3.0, 6.0], vec![0.0, 0.5, 1.0], &st, 4.0));
    close_to(
        pow(10.0, avg_per_beat(&c)),
        pow(10.0, payout_over(&c, 0.0, 6.0, false)) / 6.0,
        9,
    );
}

#[test]
fn a_lone_sphere_earns_its_mass_per_beat_on_average_whatever_its_period() {
    let st = |_: &str| 0.5;
    for p in [1.0, 7.0, 60.0] {
        let c = compile_orrery(&input(&[p], logs(&[5.0]), &st, 4.0));
        close_to(pow(10.0, avg_per_beat(&c)), 5.0, 9);
    }
}

#[test]
fn jet_only_pays_only_the_grand_conjunction() {
    let st = |_: &str| 0.5;
    let mut inp = input(&[2.0, 3.0], vec![0.0, 0.0], &st, 4.0);
    inp.jet_only = true;
    let c = compile_orrery(&inp);
    close_to(pow(10.0, payout_over(&c, 0.0, 6.0, false)), 7.5, 9);
    assert_eq!(payout_over(&c, 0.0, 5.0, false), f64::NEG_INFINITY);
}

#[test]
fn huge_lcm_subsets_contribute_nothing_and_report_infinity() {
    let (p1, p2, p3) = (13f64.powi(7), 11f64.powi(7), 7f64.powi(7));
    let st = |_: &str| 0.5;
    let c = compile_orrery(&input(&[p1, p2, p3], vec![0.0, 0.0, 0.0], &st, 16.0));
    assert_eq!(c.full_l, f64::INFINITY);
    let v = payout_over(&c, 0.0, p1, false);
    assert!(v.is_finite());
    // lone chimes only: 1 of p1, 3 of p2, 76 of p3
    close_to(pow(10.0, v) / (p1 + 3.0 * p2 + 76.0 * p3), 1.0, 9);
}
