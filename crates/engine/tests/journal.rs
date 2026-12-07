//! Port of tests/journal.test.ts.

use brass_engine::advance::{AdvanceOpts, advance_time, crank};
use brass_engine::content::journal::JOURNAL;
use brass_engine::journal_hooks::check_journal;
use brass_engine::state::{GameEvent, new_game};

#[test]
fn has_about_thirty_pages_with_unique_ids() {
    assert!(JOURNAL.len() >= 28);
    let mut ids: Vec<&str> = JOURNAL.iter().map(|p| p.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), JOURNAL.len());
}

#[test]
fn the_first_crank_opens_page_i_once_and_nothing_else() {
    let mut s = new_game(1.0);
    crank(&mut s, 1.0);
    advance_time(&mut s, 0.01, AdvanceOpts::default());
    assert_eq!(s.journal.get("crank"), Some(&1.0));
    assert_eq!(s.journal.keys().collect::<Vec<_>>(), vec!["crank"]);
    let count = |s: &brass_engine::state::GameState| {
        s.events
            .iter()
            .filter(|e| matches!(e, GameEvent::Journal { .. }))
            .count()
    };
    let n = count(&s);
    check_journal(&mut s);
    assert_eq!(count(&s), n);
}

#[test]
fn every_trigger_runs_on_a_fresh_game_without_throwing() {
    let s = new_game(2.0);
    for p in JOURNAL {
        let _ = (p.when)(&s);
    }
}
