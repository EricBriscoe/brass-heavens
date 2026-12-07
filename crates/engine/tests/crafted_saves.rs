//! Not in the TypeScript suite: values a save can carry never drive an unbounded loop or
//! allocation (security review). TypeScript loops forever, or for years, on some of these.

mod common;

use brass_engine::advance::{AdvanceOpts, advance_time};
use brass_engine::automation::comet_catch;
use brass_engine::comets::{comet_interval, normalize_comets};
use brass_engine::derived::comet_window_sec;
use brass_engine::save::{deserialize, serialize};
use brass_engine::state::{GameState, new_game};
use common::tuned;
use std::time::{Duration, Instant};

fn quick<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    let limit = if cfg!(debug_assertions) { 10 } else { 1 };
    assert!(
        t.elapsed() < Duration::from_secs(limit),
        "{what} took {:?}",
        t.elapsed()
    );
    out
}

fn with_comets(clock: f64, comet_at: f64) -> GameState {
    let mut s = new_game(3.0);
    s.nodes.set("e.comet");
    s.clock = clock;
    s.comet_at = comet_at;
    s
}

#[test]
fn a_comet_schedule_a_few_intervals_behind_is_walked_as_in_typescript() {
    // As TypeScript does it: one comet at a time until the window is ahead of the clock.
    let mut s = with_comets(50_000.0, 10.0);
    let (mut at, mut index) = (s.comet_at, s.comet_index);
    let w = comet_window_sec(&s);
    while s.clock >= at + w {
        index += 1.0;
        at += comet_interval(&s, index);
    }
    normalize_comets(&mut s);
    assert_eq!((s.comet_at, s.comet_index), (at, index));
    assert!(index > 40.0);
}

#[test]
fn a_comet_schedule_far_behind_the_clock_restarts_from_now() {
    for clock in [1e12, 1e15] {
        let mut s = with_comets(clock, 0.0);
        quick("normalize", || normalize_comets(&mut s));
        assert!(
            s.clock < s.comet_at && s.comet_at <= s.clock + 1200.0,
            "{clock}"
        );
        quick("advance", || {
            advance_time(&mut s, 60.0, AdvanceOpts::default())
        });
    }
}

#[test]
fn clocks_outside_the_game_do_not_hang_time() {
    for clock in [1e300, f64::INFINITY, f64::NAN, -1e300] {
        let mut s = with_comets(clock, 5.0);
        quick(&format!("clock {clock}"), || {
            normalize_comets(&mut s);
            advance_time(&mut s, 60.0, AdvanceOpts::default());
        });
    }
}

#[test]
fn the_comet_catcher_gives_up_on_a_comet_far_in_the_future() {
    for at in [1e9, 1e300] {
        let mut s = tuned(&[8.0, 9.0]);
        s.nodes.set("e.comet");
        s.nodes.set("a.comet");
        s.comet_at = at;
        assert!(!quick("comet_catch", || comet_catch(&mut s)), "{at}");
    }
}

#[test]
fn such_saves_load_and_play() {
    let mut s = with_comets(1e300, 0.0);
    s.comet_index = 1e18;
    let mut back = deserialize(&serialize(&s)).unwrap();
    quick("advance", || {
        advance_time(&mut back, 3600.0, AdvanceOpts::default())
    });
}
