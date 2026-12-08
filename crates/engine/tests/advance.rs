//! Port of tests/advance.test.ts.

mod common;

use brass_engine::actions::{queue_engage, set_draft_period};
use brass_engine::advance::{
    AdvanceOpts, advance_beats, advance_time, catch_up, crank, new_report,
};
use brass_engine::content::halls::HALLS;
use brass_engine::decimal::Decimal;
use brass_engine::derived::{gc_mult, limit, log_g, log_global, log_mass, strength};
use brass_engine::jsmath::{log10, pow};
use brass_engine::state::{GameEvent, new_game};
use brass_engine::tuning::{ChordInput, OrreryInput, chord_value, compile_orrery};
use common::{Tuned, close_to, tuned, tuned_in};
use std::time::Instant;

fn rel(a: Decimal, b: Decimal) -> f64 {
    ((a - b).abs() / b.max(Decimal::from(1e-300))).to_number()
}

fn adv(s: &mut brass_engine::state::GameState, secs: f64) {
    advance_time(s, secs, AdvanceOpts::default());
}

#[test]
fn one_span_equals_many_small_spans() {
    let mut a = tuned(&[2.0, 3.0, 6.0, 4.0]);
    let mut b = tuned(&[2.0, 3.0, 6.0, 4.0]);
    a.nodes.set("e.spring1"); // tempo 2
    b.nodes.set("e.spring1");
    adv(&mut a, 60.0);
    for _ in 0..240 {
        adv(&mut b, 0.25);
    }
    assert_eq!(a.beat, b.beat);
    assert!(a.lumen.gt(Decimal::from(0.0)));
    assert!(rel(a.lumen, b.lumen) < 1e-9);
    // toEqual ignores key order; the spans discover the resonances in a different order.
    let sorted = |s: &brass_engine::state::GameState| {
        let mut v: Vec<_> = s.codex.iter().map(|(k, r)| (k.to_string(), *r)).collect();
        v.sort_by(|x, y| x.0.cmp(&y.0));
        v
    };
    assert_eq!(sorted(&a), sorted(&b));
}

#[test]
fn pays_the_closed_form_amount_and_counts_grand_conjunctions() {
    let mut s = tuned(&[2.0, 3.0]);
    adv(&mut s, 6.0); // tempo 1, beats 1..6
    // Copper m=1 on 2, Tin m=3 on 3: 2 + 9 + 2 + (2+9)*1.5
    close_to(s.lumen.to_number(), 29.5, 9);
    assert_eq!(s.stats.gcs, 1.0);
    let r = s.codex.get("3:2").unwrap();
    assert_eq!((r.insight, r.discovered), (6.0, true));
    assert!(
        s.events
            .iter()
            .any(|e| matches!(e, GameEvent::Discover { key } if key == "3:2"))
    );
}

#[test]
fn queued_engage_fires_exactly_on_the_grand_conjunction_beat() {
    let mut s = tuned(&[2.0, 3.0]);
    advance_beats(&mut s, 1.0, false, &mut new_report());
    set_draft_period(&mut s, 0, 1, 4.0); // draft [2,4], L = 4
    queue_engage(&mut s, true);
    assert!(s.queued_engage);
    let before = s.lumen;
    adv(&mut s, 10.0); // GC at beat 6 (5 s), then 5 s of the new tuning
    assert_eq!(s.halls[0].spheres[1].gears.iter().product::<f64>(), 4.0);
    assert_eq!(s.beat, 5.0);
    // old: beats 2..6 → 2 + 9 + 2 + 16.5 = 29.5 ; new [2,4]: beats 1..5 → 2 + (2+12)*1.5 = 23
    close_to((s.lumen - before).to_number(), 29.5 + 23.0, 9);
}

#[test]
fn comet_window_pays_x5_only_on_conjunctions() {
    let mut on = tuned(&[2.0, 3.0]);
    let mut off = tuned(&[2.0, 3.0]);
    on.nodes.set("e.comet");
    on.comet_at = 3.5; // window [3.5, 6.5) holds beats 4, 5, 6
    adv(&mut on, 10.0);
    adv(&mut off, 10.0);
    close_to((on.lumen - off.lumen).to_number(), 4.0 * 16.5, 9);
    assert_eq!(on.stats.comets, 1.0);
}

#[test]
fn syzygy_correction_matches_brute_force_over_three_halls() {
    let mut s = new_game(3.0);
    tuned_in(
        &mut s,
        &[2.0, 3.0],
        Tuned {
            hall: 0,
            ..Tuned::default()
        },
    );
    tuned_in(
        &mut s,
        &[3.0, 9.0],
        Tuned {
            hall: 1,
            ..Tuned::default()
        },
    );
    tuned_in(
        &mut s,
        &[2.0, 4.0],
        Tuned {
            hall: 2,
            ..Tuned::default()
        },
    );
    s.lumen = Decimal::from(0.0);
    s.beat = 0.0;
    let n = 72;
    // brute
    let comp: Vec<_> = (0..3)
        .map(|h| {
            let idx: Vec<usize> = (0..10).filter(|&i| s.halls[h].spheres[i].mounted).collect();
            let st = |k: &str| strength(&s, k, Some(h));
            let c = compile_orrery(&OrreryInput {
                periods: idx
                    .iter()
                    .map(|&i| s.halls[h].spheres[i].gears.iter().product())
                    .collect(),
                log_masses: idx.iter().map(|&i| log_mass(&s, h, i)).collect(),
                strength: &st,
                limit: limit(&s),
                log_g: log_g(&s, h),
                jet_only: HALLS[h].jet_only,
                comet_mult: None,
                overtones: false,
            });
            (idx, c)
        })
        .collect();
    let mut want = 0.0;
    for b in 1..=n {
        let b = b as f64;
        let mut at_gc: Vec<usize> = Vec::new();
        for (h, (_, c)) in comp.iter().enumerate() {
            let mut set = 0usize;
            for (i, &p) in c.periods.iter().enumerate() {
                if b % p == 0.0 {
                    set |= 1 << i;
                }
            }
            if set != 0 {
                want += pow(10.0, c.log_f[set])
                    * if c.log_f[set] == f64::NEG_INFINITY {
                        0.0
                    } else {
                        1.0
                    };
            }
            if set == (1 << c.n) - 1 {
                at_gc.push(h);
            }
        }
        if at_gc.len() >= 2 {
            let (mut ps, mut lm) = (Vec::new(), Vec::new());
            let mut sum_gc = 0.0;
            for &h in &at_gc {
                sum_gc += pow(10.0, comp[h].1.log_full);
                for (k, &i) in comp[h].0.iter().enumerate() {
                    ps.push(comp[h].1.periods[k]);
                    lm.push(log_mass(&s, h, i) + gc_mult(h).map_or(0.0, log10));
                }
            }
            let st = |k: &str| strength(&s, k, None);
            let u = chord_value(&ChordInput {
                periods: ps,
                log_masses: lm,
                strength: &st,
                limit: limit(&s),
                log_g: log_global(&s),
                overtones: false,
            });
            want += (pow(10.0, u.log) - sum_gc).max(0.0);
        }
    }
    advance_beats(&mut s, n as f64, false, &mut new_report());
    close_to(s.lumen.to_number() / want, 1.0, 9);
    assert!(s.stats.syzygies > 0.0);
}

#[test]
fn crank_adds_one_beat_before_the_mainspring() {
    let mut s = new_game(1.0);
    crank(&mut s, 1.0);
    crank(&mut s, 1.0);
    assert_eq!(s.beat, 2.0);
    assert_eq!(s.lumen.to_number(), 2.0);
    assert_eq!(s.stats.crank_clicks, 2.0);
}

#[test]
fn after_the_mainspring_the_crank_only_runs_ahead_and_the_spring_waits() {
    let mut s = tuned(&[1.0]);
    for _ in 0..50 {
        crank(&mut s, 1.0);
    }
    assert_eq!(s.beat, 2.0); // lead capped at 2 s of beats at tempo 1
    adv(&mut s, 2.0);
    assert_eq!(s.beat, 2.0); // spring repaid the lead
    adv(&mut s, 1.0);
    assert_eq!(s.beat, 3.0);
}

#[test]
fn long_hidden_gap_is_capped_by_the_mainspring_and_segmented() {
    let mut s = tuned(&[2.0, 3.0, 6.0]);
    s.nodes.set("e.comet");
    let t0 = Instant::now();
    let rep = catch_up(&mut s, 30.0 * 86400.0, None);
    // 2 s in TypeScript; unoptimized test builds get more room.
    let limit_ms = if cfg!(debug_assertions) {
        30_000
    } else {
        2_000
    };
    assert!(t0.elapsed().as_millis() < limit_ms);
    close_to(s.night_time, 8.0 * 3600.0, 3);
    // The Age's clock stops with the mainspring too: time away past the cap earns no Polestars.
    close_to(s.age_time, 8.0 * 3600.0, 3);
    close_to(rep.seconds, 8.0 * 3600.0, 3);
    assert!(rep.segments <= 2200.0);
}

#[test]
fn offline_disabled_in_settings_grants_nothing() {
    let mut s = tuned(&[2.0, 3.0]);
    s.settings.offline = false;
    catch_up(&mut s, 3600.0, None);
    assert_eq!(s.lumen.to_number(), 0.0);
}
