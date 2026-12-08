//! Port of tests/review-fixes.test.ts.

mod common;

use brass_engine::actions::{engage, vigil_broken};
use brass_engine::advance::{AdvanceOpts, advance_time, catch_up};
use brass_engine::automation::{
    auto_dawn_allowed, auto_engage_allowed, auto_harmonist_allowed, comet_catch,
};
use brass_engine::milestones::after_segment;
use brass_engine::prestige::start_vigil;
use brass_engine::state::{GameState, new_game};
use common::tuned;
use std::time::Instant;

fn ready_for_vigil() -> GameState {
    let mut s = new_game(11.0);
    s.dawns = 3.0;
    s.flags.set("dawnOpen");
    for n in ["g.third", "g.fifth", "f.head1", "f.head2", "a.vigil"] {
        s.nodes.set(n);
    }
    s
}

fn vigil_begins_on_a_tuning_that_keeps_its_rule(id: &str) {
    let mut s = ready_for_vigil();
    assert!(start_vigil(&mut s, id));
    assert_eq!(s.vigil.as_deref(), Some(id));
    assert!(!vigil_broken(&s, false));
    assert!(s.halls[0].spheres.iter().any(|x| x.mounted));
}

#[test]
fn review_2_silence_with_head_start_ii() {
    vigil_begins_on_a_tuning_that_keeps_its_rule("silence");
}

#[test]
fn review_2_three_with_head_start_ii() {
    vigil_begins_on_a_tuning_that_keeps_its_rule("three");
}

#[test]
fn review_2_long_with_head_start_ii() {
    vigil_begins_on_a_tuning_that_keeps_its_rule("long");
}

#[test]
fn review_2_strangers_with_head_start_ii() {
    vigil_begins_on_a_tuning_that_keeps_its_rule("strangers");
}

#[test]
fn review_2_a_chord_sounded_while_the_running_tuning_breaks_the_rule_does_not_keep_the_vigil() {
    let mut s = tuned(&[1.0, 2.0, 3.0, 4.0, 6.0]);
    s.vigil = Some("three".into()); // five spheres mounted: breaks Three
    for x in &mut s.halls[0].spheres {
        x.mass_level = 400.0;
    }
    for _ in 0..50 {
        advance_time(&mut s, 60.0, AdvanceOpts::default());
        after_segment(&mut s);
    }
    assert!(s.brightest > 8.0);
    assert!(s.vigils_done.get("three").is_none());
}

#[test]
fn review_3_the_comet_catcher_never_spends_the_still_hands_engages() {
    let mut s = tuned(&[8.0, 9.0]);
    s.nodes.set("e.comet");
    s.nodes.set("a.comet");
    s.vigil = Some("still".into());
    s.comet_at = 100.0;
    for _ in 0..1100 {
        comet_catch(&mut s);
        advance_time(&mut s, 0.1, AdvanceOpts::default());
    }
    assert_eq!(s.engages_this_night, 0.0);
}

#[test]
fn review_3_auto_dawn_waits_while_a_vigil_is_unkept() {
    let mut s = new_game(1.0);
    s.nodes.set("a.dawn");
    s.auto.dawn = true;
    assert!(auto_dawn_allowed(&s));
    s.vigil = Some("long".into());
    assert!(!auto_dawn_allowed(&s));
    s.vigils_done.set("long");
    // Kept once, with ranks left to keep: the Night is still the player's.
    assert!(!auto_dawn_allowed(&s));
    s.vigil_ranks.insert("long", 5.0);
    assert!(auto_dawn_allowed(&s));
}

#[test]
fn review_3_the_harmonist_stays_out_of_fog_and_does_not_engage_during_the_still_hand() {
    let mut s = new_game(1.0);
    assert!(auto_harmonist_allowed(&s));
    assert!(auto_engage_allowed(&s));
    s.vigil = Some("fog".into());
    assert!(!auto_harmonist_allowed(&s));
    s.vigil = Some("still".into());
    assert!(!auto_engage_allowed(&s));
}

#[test]
fn review_6_a_seven_day_catch_up_calls_the_automation_hook_at_most_200_times_and_finishes() {
    let mut s = tuned(&[2.0, 3.0, 4.0, 6.0, 12.0]);
    s.nodes.set("e.comet");
    s.axioms.set("perpetual");
    let mut calls = 0;
    let t0 = Instant::now();
    let rep = catch_up(
        &mut s,
        7.0 * 86400.0,
        Some(&mut |_: &mut GameState| calls += 1),
    );
    let ms = t0.elapsed().as_millis();
    assert!(rep.seconds > 0.0);
    assert!(calls <= 200);
    assert!(calls > 10);
    println!(
        "7-day catch-up: {} segments, {calls} automation calls, {ms} ms",
        rep.segments
    );
}

#[test]
fn review_4_engage_works_with_an_unchanged_draft_and_restarts_the_cycle() {
    let mut s = tuned(&[8.0, 9.0]);
    advance_time(&mut s, 30.0, AdvanceOpts::default());
    assert!(s.beat > 0.0);
    assert!(engage(&mut s));
    assert_eq!(s.beat, 0.0);
}
