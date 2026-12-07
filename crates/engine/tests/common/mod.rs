//! Helpers shared by the ported engine tests (tests/helpers.ts and vitest matchers).
#![allow(dead_code)]

use brass_engine::actions::{engage, set_draft_period};
use brass_engine::decimal::Decimal;
use brass_engine::state::{GameState, new_game};

/// vitest `toBeCloseTo(expected, digits)`.
pub fn close_to(received: f64, expected: f64, digits: i32) {
    let ok = received == expected || (expected - received).abs() < 10f64.powi(-digits) / 2.0;
    assert!(
        ok,
        "expected {received} to be close to {expected} ({digits} digits)"
    );
}

pub struct Tuned {
    pub depth: f64,
    pub primes3: bool,
    pub hall: usize,
}

impl Default for Tuned {
    fn default() -> Self {
        Tuned {
            depth: 6.0,
            primes3: true,
            hall: 0,
        }
    }
}

/// `tuned(periods, { s, depth, primes3, hall })`: the given periods mounted in a Hall (masses at
/// level 0).
pub fn tuned_in(s: &mut GameState, periods: &[f64], opts: Tuned) {
    let h = opts.hall;
    s.works.mainspring = true;
    s.works.prime3 = opts.primes3;
    s.nodes.set("g.fifth");
    s.nodes.set("g.seventh");
    let depth = opts.depth;
    s.works.depth = depth;
    s.halls[h].owned = true;
    for hall in &mut s.halls {
        for sp in &mut hall.spheres {
            while (sp.gears.len() as f64) < depth {
                sp.gears.push(1.0);
            }
            while (sp.draft_gears.len() as f64) < depth {
                sp.draft_gears.push(1.0);
            }
        }
    }
    for i in 0..s.halls[h].spheres.len() {
        let owned = i < periods.len();
        let sp = &mut s.halls[h].spheres[i];
        sp.owned = owned;
        sp.draft_mounted = owned;
        if owned && !set_draft_period(s, h, i, periods[i]) {
            panic!("cannot build {}", periods[i]);
        }
    }
    assert!(engage(s), "engage failed");
    s.engages_this_night = 0.0;
    s.lumen = Decimal::from(0.0);
}

/// `tuned(periods)` on `newGame(1)`.
pub fn tuned(periods: &[f64]) -> GameState {
    let mut s = new_game(1.0);
    tuned_in(&mut s, periods, Tuned::default());
    s
}

pub fn tuned_with(periods: &[f64], opts: Tuned) -> GameState {
    let mut s = new_game(1.0);
    tuned_in(&mut s, periods, opts);
    s
}

/// `serialize` parsed back, without `events` (the tests' `strip`).
pub fn strip(s: &str) -> serde_json::Value {
    let mut v: serde_json::Value = serde_json::from_str(s).unwrap();
    v.as_object_mut().unwrap().remove("events");
    v
}
