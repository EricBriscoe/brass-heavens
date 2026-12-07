//! The game store's bookkeeping (src/app/game.svelte.ts): toasts, and loading/writing saves with backups.

use brass_game::saveguard::KeyValue;
use brass_game::store::{SAVE_KEYS, ToastKind, Toasts, load_save, write_save};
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
impl brass_game::store::SaveStore for Mem {
    fn remove(&self, k: &str) {
        self.0.borrow_mut().remove(k);
    }
}

fn texts(t: &Toasts) -> Vec<String> {
    t.list.iter().map(|x| x.text.clone()).collect()
}

#[test]
fn toasts_keep_the_last_three_and_expire() {
    let mut t = Toasts::default();
    for (i, s) in ["a", "b", "c", "d"].iter().enumerate() {
        t.toast(s, ToastKind::Info, i as f64);
    }
    assert_eq!(texts(&t), ["b", "c", "d"]);
    t.prune(6001.5);
    assert_eq!(texts(&t), ["c", "d"], "6 s life");
    t.prune(10_000.0);
    assert!(t.list.is_empty());
}

#[test]
fn a_burst_of_journal_pages_is_one_toast() {
    let mut t = Toasts::default();
    t.toast("page one", ToastKind::Journal, 0.0);
    t.toast("page two", ToastKind::Journal, 1000.0);
    t.toast("page three", ToastKind::Journal, 2500.0);
    assert_eq!(
        texts(&t),
        ["3 new journal pages. Open the Journal to read them."]
    );
    assert_eq!(t.list[0].until, 2500.0 + 9000.0);
    t.toast("later", ToastKind::Journal, 9000.0);
    assert_eq!(t.list.len(), 2);
}

#[test]
fn toasts_wait_while_held_or_behind_a_dialog() {
    let mut t = Toasts::default();
    t.toast("x", ToastKind::Info, 0.0);
    t.held = true;
    t.prune(50_000.0);
    assert_eq!(t.list.len(), 1);
    t.held = false;
    t.prune(51_000.0);
    assert_eq!(t.list.len(), 1, "two more seconds once focus leaves");
    t.prune(52_001.0);
    assert!(t.list.is_empty());
}

#[test]
fn only_the_first_toast_in_ten_seconds_is_announced() {
    let mut t = Toasts::default();
    assert_eq!(
        t.toast("one", ToastKind::Info, 20_000.0).as_deref(),
        Some("one")
    );
    assert_eq!(t.toast("two", ToastKind::Info, 25_000.0), None);
    assert_eq!(
        t.toast("three", ToastKind::Info, 30_001.0).as_deref(),
        Some("three")
    );
}

fn parse(s: &str) -> Result<String, String> {
    s.strip_prefix("ok:")
        .map(str::to_string)
        .ok_or_else(|| "bad".into())
}

#[test]
fn a_good_save_loads() {
    let m = Mem::default();
    m.set(SAVE_KEYS.main, "ok:main");
    m.set(SAVE_KEYS.backups[0], "ok:b1");
    assert_eq!(load_save(&m, parse, || "new".into()), ("main".into(), None));
}

#[test]
fn a_damaged_save_falls_back_to_the_newest_good_backup_and_is_kept_aside() {
    let m = Mem::default();
    m.set(SAVE_KEYS.main, "garbage");
    m.set(SAVE_KEYS.backups[0], "also garbage");
    m.set(SAVE_KEYS.backups[1], "ok:b2");
    let (s, msg) = load_save(&m, parse, || "new".into());
    assert_eq!(s, "b2");
    assert_eq!(
        msg.as_deref(),
        Some(
            "Your save was damaged, so the newest backup was loaded. The damaged copy was kept aside."
        )
    );
    assert_eq!(m.get(SAVE_KEYS.damaged).as_deref(), Some("garbage"));
}

#[test]
fn with_no_readable_save_a_new_orrery_starts() {
    let m = Mem::default();
    assert_eq!(load_save(&m, parse, || "new".into()), ("new".into(), None));
    m.set(SAVE_KEYS.main, "garbage");
    let (s, msg) = load_save(&m, parse, || "new".into());
    assert_eq!(s, "new");
    assert_eq!(
        msg.as_deref(),
        Some(
            "Your save could not be read and no backup worked, so a new orrery was started. The damaged copy was kept aside."
        )
    );
    assert_eq!(m.get(SAVE_KEYS.damaged).as_deref(), Some("garbage"));
}

#[test]
fn every_eighth_save_rotates_the_backups() {
    let m = Mem::default();
    for n in 0..17 {
        write_save(&m, &format!("ok:{n}"), n).unwrap();
    }
    assert_eq!(m.get(SAVE_KEYS.main).as_deref(), Some("ok:16"));
    assert_eq!(m.get(SAVE_KEYS.backups[0]).as_deref(), Some("ok:16"));
    assert_eq!(m.get(SAVE_KEYS.backups[1]).as_deref(), Some("ok:8"));
    assert_eq!(m.get(SAVE_KEYS.backups[2]).as_deref(), Some("ok:0"));
}
