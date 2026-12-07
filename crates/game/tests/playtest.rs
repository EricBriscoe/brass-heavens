//! The playtest controller's rules (src/app/playtest.svelte.ts): nothing leaves the page before the
//! player answers the notice, "off" in any tab stops every tab, a sandbox never touches this
//! browser's unsent play, and deleting starts afresh under a new id.

use brass_game::playtest::{GameView, KEYS, Playtest};
use brass_game::saveguard::KeyValue;
use brass_game::telemetry::Rec;
use serde_json::{Value, json};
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

struct Game {
    gt: f64,
    play: f64,
}
impl GameView for Game {
    fn gt(&self) -> f64 {
        self.gt
    }
    fn play_seconds(&self) -> f64 {
        self.play
    }
    fn night(&self) -> f64 {
        1.0
    }
    fn age(&self) -> f64 {
        2.0
    }
    fn export(&self) -> String {
        "BH1:save".into()
    }
}

fn ids() -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        n += 1;
        format!("id-{n:08}")
    }
}

fn queued(p: &Playtest<Mem>) -> Vec<Rec> {
    p.rec.to_persist().unwrap_or_default()
}

fn kinds(p: &Playtest<Mem>) -> Vec<String> {
    queued(p).iter().map(|r| r.k.clone()).collect()
}

const G: Game = Game {
    gt: 10.0,
    play: 30.0,
};

#[test]
fn a_player_keeps_a_valid_id_and_gets_a_new_one_otherwise() {
    let m = Mem::default();
    let p = Playtest::new(m.clone(), false, &mut ids());
    assert_eq!(p.player, "id-00000001");
    assert_eq!(m.get(KEYS.player).as_deref(), Some("id-00000001"));
    m.set(KEYS.player, "bad id!");
    assert_ne!(
        Playtest::new(m.clone(), false, &mut ids()).player,
        "bad id!"
    );
    m.set(KEYS.player, "kept-player-01");
    assert_eq!(
        Playtest::new(m.clone(), false, &mut ids()).player,
        "kept-player-01"
    );
}

#[test]
fn nothing_is_sent_until_the_notice_is_answered_yes() {
    let m = Mem::default();
    let mut p = Playtest::new(m.clone(), false, &mut ids());
    p.ui("tab", json!({"tab": "Works"}), 1000.0, &G);
    for t in [0.0, 60_000.0, 3_600_000.0] {
        assert!(
            p.begin_flush(t, "b", None).is_none(),
            "sent before the notice was answered"
        );
    }
    assert!(p.acknowledge(true, 5000.0, &G).is_none());
    assert_eq!(m.get(KEYS.notice).as_deref(), Some("1"));
    let batch = p
        .begin_flush(5000.0, "b", None)
        .expect("sends once the player agrees");
    let body: Value = serde_json::from_str(&batch.body).unwrap();
    let ks: Vec<&str> = body["recs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["k"].as_str().unwrap())
        .collect();
    assert_eq!(ks, ["ui", "ui"]);
    assert_eq!(
        body["recs"][1]["d"],
        json!({"what": "notice", "record": true})
    );
    assert_eq!(body["player"], "id-00000001");
}

#[test]
fn answering_no_turns_sending_off_everywhere_and_asks_to_delete() {
    let m = Mem::default();
    let mut p = Playtest::new(m.clone(), false, &mut ids());
    p.ui("tab", json!({}), 1000.0, &G);
    assert!(
        p.acknowledge(false, 2000.0, &G).is_some(),
        "the caller must ask the server to forget"
    );
    assert!(!p.enabled);
    assert_eq!(m.get(KEYS.recording).as_deref(), Some("off"));
    assert_eq!(m.get(KEYS.queue).as_deref(), Some("[]"));
    assert!(p.begin_flush(3000.0, "b", None).is_none());
    p.ui("tab", json!({}), 4000.0, &G);
    assert!(queued(&p).is_empty());
}

#[test]
fn turning_sending_off_in_another_tab_stops_this_one() {
    let m = Mem::default();
    let mut p = Playtest::new(m.clone(), false, &mut ids());
    p.acknowledge(true, 0.0, &G);
    m.set(KEYS.recording, "off");
    p.ui("tab", json!({}), 1000.0, &G);
    assert!(p.begin_flush(1000.0, "b", None).is_none());
    assert!(!p.enabled);

    let mut q = Playtest::new(Mem::default(), false, &mut ids());
    q.acknowledge(true, 0.0, &G);
    q.on_storage(Some(KEYS.recording), Some("off"));
    assert!(!q.enabled);
    assert!(q.begin_flush(0.0, "b", None).is_none());
}

#[test]
fn a_sandbox_neither_takes_nor_writes_this_browsers_unsent_play() {
    let m = Mem::default();
    m.set(
        KEYS.queue,
        r#"[{"i":"x.1","k":"act","at":1,"gt":0,"d":{"c":"crank"}}]"#,
    );
    m.set(KEYS.notice, "1");
    let mut p = Playtest::new(m.clone(), true, &mut ids());
    p.ui("tab", json!({}), 1000.0, &G);
    p.snapshot("periodic", 1000.0, &G);
    p.persist();
    assert!(p.begin_flush(1000.0, "b", None).is_none());
    assert!(
        m.get(KEYS.queue).unwrap().contains("x.1"),
        "the sandbox cleared the real queue"
    );
    // The real game, opened next, still has it.
    let real = Playtest::new(m.clone(), false, &mut ids());
    assert_eq!(kinds(&real), ["act"]);
}

#[test]
fn unsent_play_survives_a_page_close() {
    let m = Mem::default();
    let mut p = Playtest::new(m.clone(), false, &mut ids());
    p.ui("tab", json!({}), 1000.0, &G);
    p.persist();
    let next = Playtest::new(m.clone(), false, &mut ids());
    assert_eq!(kinds(&next), ["ui"]);
    assert_eq!(
        m.get(KEYS.queue).as_deref(),
        Some("[]"),
        "taken from storage once loaded"
    );
}

#[test]
fn crank_turns_are_pooled_into_one_record_per_second() {
    let mut p = Playtest::new(Mem::default(), false, &mut ids());
    p.crank(1, 1.0, 10_000.0, 5.0);
    p.crank(2, 1.0, 10_500.0, 5.5);
    assert!(queued(&p).is_empty());
    p.crank(1, 0.0, 11_200.0, 6.0);
    let q = queued(&p);
    assert_eq!(q.len(), 1);
    assert_eq!(q[0].gt, 5.0);
    assert_eq!(
        q[0].d,
        Some(json!({"c": "crank", "n": 3, "moved": 2, "ms": 1200, "src": "player"}))
    );
    p.tick(12_300.0, &G, false);
    assert_eq!(
        queued(&p).iter().filter(|r| r.k == "act").count(),
        2,
        "a run ends after a second without turns"
    );
}

#[test]
fn snapshots_follow_big_moves_engages_play_time_and_replaced_states() {
    let mut p = Playtest::new(Mem::default(), false, &mut ids());
    p.command(json!({"c": "dawn"}), "player", 0.0, &G);
    p.command(json!({"c": "engage"}), "player", 70_000.0, &G);
    p.command(json!({"c": "engage"}), "auto", 100_000.0, &G);
    let snaps: Vec<String> = queued(&p)
        .iter()
        .filter(|r| r.k == "snap")
        .map(|r| {
            r.d.as_ref().unwrap()["reason"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(snaps, ["dawn", "engage"]);
    let first_act = queued(&p).into_iter().find(|r| r.k == "act").unwrap();
    assert_eq!(first_act.d, Some(json!({"c": "dawn", "src": "player"})));

    let mut q = Playtest::new(Mem::default(), false, &mut ids());
    q.snapshot("session start", 0.0, &G);
    q.tick(
        1000.0,
        &Game {
            gt: 20.0,
            play: 330.0,
        },
        false,
    );
    q.tick(
        2000.0,
        &Game {
            gt: 20.0,
            play: 340.0,
        },
        false,
    );
    q.tick(
        3000.0,
        &Game {
            gt: 20.0,
            play: 340.0,
        },
        true,
    );
    let reasons: Vec<String> = queued(&q)
        .iter()
        .map(|r| {
            r.d.as_ref().unwrap()["reason"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(reasons, ["session start", "periodic", "state replaced"]);
    let snap = &queued(&q)[0];
    assert_eq!(
        snap.d,
        Some(
            json!({"reason": "session start", "save": "BH1:save", "night": 1, "age": 2, "play": 30})
        )
    );
}

#[test]
fn forgetting_starts_afresh_under_new_ids() {
    let m = Mem::default();
    let mut ids = ids();
    let mut p = Playtest::new(m.clone(), false, &mut ids);
    p.acknowledge(true, 0.0, &G);
    let session = p.session.clone();
    let _forget = p.begin_forget(1000.0, &G);
    assert!(!p.enabled);
    let old = p.rotate_ids(&mut ids);
    assert_eq!(old, "id-00000001");
    assert_ne!(p.player, old);
    assert_ne!(p.session, session);
    assert_eq!(m.get(KEYS.player), Some(p.player.clone()));
}

#[test]
fn a_name_is_kept_to_forty_characters() {
    let m = Mem::default();
    let mut p = Playtest::new(m.clone(), false, &mut ids());
    p.set_name(&"é".repeat(50));
    assert_eq!(p.name.chars().count(), 40);
    assert_eq!(m.get(KEYS.name), Some(p.name.clone()));
}

#[test]
fn an_error_that_repeats_is_reported_once_and_a_storm_is_capped() {
    use brass_game::playtest::ErrorGate;
    let mut gate = ErrorGate::default();
    assert!(gate.admit("panicked at index out of bounds"));
    for _ in 0..100 {
        assert!(
            !gate.admit("panicked at index out of bounds"),
            "a repeat every frame is not reported again"
        );
    }
    assert!(gate.admit("RuntimeError: unreachable"));
    let mut admitted = 2;
    for i in 0..100 {
        if gate.admit(&format!("error number {i}")) {
            admitted += 1;
        }
    }
    assert_eq!(
        admitted,
        ErrorGate::MAX,
        "at most MAX distinct errors per page"
    );
}
