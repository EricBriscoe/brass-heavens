//! Ported from tests/saveguard.test.ts and tests/tablock.test.ts. The tab-lock protocol is tested
//! over an in-memory channel; the browser wiring (BroadcastChannel) is covered by the e2e tests.

use brass_game::saveguard::{KeyValue, SaveGuard};
use brass_game::tablock::{LockMsg, TabLock};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Default)]
struct Mem(Rc<RefCell<HashMap<String, String>>>);
impl KeyValue for Mem {
    fn get(&self, k: &str) -> Option<String> {
        self.0.borrow().get(k).cloned()
    }
    fn set(&self, k: &str, v: &str) {
        self.0.borrow_mut().insert(k.into(), v.into());
    }
}

#[test]
fn a_tab_that_wakes_after_another_tab_saved_may_not_write() {
    let store = Mem::default();
    let mut a = SaveGuard::new(store.clone(), "w", "tab-a");
    a.claim();
    assert!(a.can_write());
    a.wrote();
    let mut b = SaveGuard::new(store.clone(), "w", "tab-b");
    b.claim();
    assert!(b.can_write());
    b.wrote();
    b.wrote();
    assert!(!a.can_write());
    assert!(b.can_write());
}

#[test]
fn taking_over_re_claims_the_latest_save() {
    let store = Mem::default();
    let mut a = SaveGuard::new(store.clone(), "w", "tab-a");
    let mut b = SaveGuard::new(store.clone(), "w", "tab-b");
    a.claim();
    a.wrote();
    b.claim();
    b.wrote();
    assert!(!a.can_write());
    a.claim();
    assert!(a.can_write());
    a.wrote();
    assert!(!b.can_write());
}

/// Deliver every message to every other tab until the channel is quiet.
fn settle(tabs: &mut [&mut TabLock], mut outbox: Vec<LockMsg>) {
    while let Some(m) = outbox.pop() {
        for t in tabs.iter_mut() {
            if let Some(reply) = t.receive(&m) {
                outbox.push(reply);
            }
        }
    }
}

#[test]
fn a_second_tab_learns_the_game_runs_elsewhere_and_can_take_over() {
    let (mut a, hello_a) = TabLock::open("a");
    settle(&mut [&mut a], vec![hello_a]);
    let (mut b, hello_b) = TabLock::open("b");
    settle(&mut [&mut a, &mut b], vec![hello_b]);
    assert!(a.active());
    assert!(!b.active());
    assert_eq!((a.lost_count(), b.lost_count()), (0, 1));
    let take = b.take();
    settle(&mut [&mut a, &mut b], vec![take]);
    assert!(!a.active());
    assert!(b.active());
    assert_eq!(a.lost_count(), 1);
}

#[test]
fn a_lone_tab_stays_active() {
    let (mut a, hello) = TabLock::open("a");
    settle(&mut [&mut a], vec![hello]);
    assert!(a.active());
    assert_eq!(a.lost_count(), 0);
}

#[test]
fn lock_messages_keep_the_typescript_wire_format() {
    let m = LockMsg::Hello { id: "x1".into() };
    assert_eq!(
        serde_json::to_string(&m).unwrap(),
        r#"{"t":"hello","id":"x1"}"#
    );
    let back: LockMsg = serde_json::from_str(r#"{"t":"take","id":"zz"}"#).unwrap();
    assert_eq!(back, LockMsg::Take { id: "zz".into() });
}
