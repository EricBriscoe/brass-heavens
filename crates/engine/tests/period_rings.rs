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
