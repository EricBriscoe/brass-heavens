//! Port of tests/crank.test.ts (the "batched crank" cases; the crank governor is app code).

mod common;

use brass_engine::advance::crank;
use brass_engine::commands::{Command, apply_command, parse_command};
use brass_engine::save::serialize;
use brass_engine::state::new_game;
use common::{strip, tuned};
use serde_json::json;

#[test]
fn n_turns_in_one_command_equal_n_single_turns_before_the_mainspring() {
    let (mut a, mut b) = (new_game(3.0), new_game(3.0));
    assert!(apply_command(&mut a, &Command::Crank { n: Some(25.0) }));
    for _ in 0..25 {
        crank(&mut b, 1.0);
    }
    assert_eq!(strip(&serialize(&a)), strip(&serialize(&b)));
    assert_eq!(a.beat, 25.0);
    assert_eq!(a.stats.crank_clicks, 25.0);
}

#[test]
fn after_the_mainspring_a_batch_still_only_runs_2_seconds_ahead_and_every_turn_is_counted() {
    let mut s = tuned(&[1.0]);
    assert_eq!(crank(&mut s, 50.0), 2.0);
    assert_eq!(s.beat, 2.0);
    assert_eq!(s.stats.crank_clicks, 50.0);
    assert!(!apply_command(&mut s, &Command::Crank { n: Some(5.0) })); // already 2 s ahead
}

#[test]
fn parses_batch_sizes_from_logs_and_rejects_bad_ones() {
    assert_eq!(
        parse_command(&json!({"c": "crank"})),
        Some(Command::Crank { n: None })
    );
    assert_eq!(
        parse_command(&json!({"c": "crank", "n": 12})),
        Some(Command::Crank { n: Some(12.0) })
    );
    for n in [json!(0), json!(-1), json!(1.5), json!(1e6), json!("3")] {
        assert_eq!(parse_command(&json!({"c": "crank", "n": n})), None);
    }
}
