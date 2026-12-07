//! Ported from tests/telemetry.test.ts. The Rust recorder does no I/O: the caller takes a batch,
//! sends it, and reports the result, so these tests drive that loop directly.

use brass_game::telemetry::{MAX_BATCH_RECS, Meta, Rec, Recorder, RecorderOpts};
use serde_json::{Value, json};

struct Harness {
    r: Recorder,
    t: f64,
    failures: u32,
    bodies: Vec<String>,
    meta: Meta,
}

impl Harness {
    fn new(fail: u32, cap: usize) -> Self {
        Self::with_store(Vec::new(), fail, cap, "s1")
    }
    fn with_store(loaded: Vec<Rec>, fail: u32, cap: usize, session: &str) -> Self {
        let meta = Meta {
            player: "p1".into(),
            session: session.into(),
            build: "test".into(),
            name: None,
            device: None,
        };
        let r = Recorder::new(
            loaded,
            RecorderOpts {
                max_batch_bytes: cap,
                ..Default::default()
            },
        );
        Harness {
            r,
            t: 1000.0,
            failures: fail,
            bodies: Vec::new(),
            meta,
        }
    }
    fn record(&mut self, k: &str, d: Value, gt: f64) {
        let (t, s) = (self.t, self.meta.session.clone());
        self.r.record(k, Some(d), gt, t, &s);
    }
    fn flush(&mut self) {
        if let Some(b) = self.r.begin_flush(self.t, &self.meta) {
            let ok = if self.failures > 0 {
                self.failures -= 1;
                false
            } else {
                self.bodies.push(b.body);
                true
            };
            self.r.end_flush(self.t, b.taken, ok);
        }
    }
    fn sent(&self) -> Vec<Value> {
        self.bodies
            .iter()
            .flat_map(|b| {
                serde_json::from_str::<Value>(b).unwrap()["recs"]
                    .as_array()
                    .unwrap()
                    .clone()
            })
            .collect()
    }
}

#[test]
fn splits_batches_under_the_size_cap_and_delivers_everything_in_order() {
    let mut h = Harness::new(0, 120_000);
    let big = "x".repeat(50_000);
    for i in 0..10 {
        h.record("snap", json!({ "n": i, "big": big }), i as f64);
    }
    for _ in 0..10 {
        if h.r.queued() == 0 {
            break;
        }
        h.flush();
    }
    assert!(h.bodies.len() > 3);
    assert!(h.bodies.iter().all(|b| b.len() <= 120_000));
    let ns: Vec<i64> = h
        .sent()
        .iter()
        .map(|x| x["d"]["n"].as_i64().unwrap())
        .collect();
    assert_eq!(ns, (0..10).collect::<Vec<_>>());
}

#[test]
fn keeps_records_after_a_failed_send_and_retries_after_a_backoff() {
    let mut h = Harness::new(1, 200_000);
    h.record("act", json!({ "c": "crank" }), 1.0);
    h.flush();
    assert_eq!(h.bodies.len(), 0);
    assert_eq!(h.r.queued(), 1);
    h.flush(); // still backing off
    assert_eq!(h.bodies.len(), 0);
    h.t += 60_000.0;
    h.flush();
    assert_eq!(h.sent().len(), 1);
    assert_eq!(h.r.queued(), 0);
}

#[test]
fn sends_nothing_while_disabled_and_forgets_what_was_queued() {
    let mut h = Harness::new(0, 200_000);
    h.record("act", json!({ "c": "crank" }), 1.0);
    h.r.set_enabled(false);
    h.record("act", json!({ "c": "crank" }), 2.0);
    h.flush();
    assert!(h.bodies.is_empty());
    assert_eq!(h.r.queued(), 0);
    assert!(h.r.to_persist().is_none());
}

#[test]
fn drops_a_single_record_too_big_to_ever_send_and_says_so() {
    let mut h = Harness::new(0, 10_000);
    h.record("snap", json!({ "big": "x".repeat(20_000) }), 1.0);
    h.record("act", json!({ "c": "crank" }), 2.0);
    h.flush();
    let kinds: Vec<String> = h
        .sent()
        .iter()
        .map(|x| x["k"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(kinds, ["dropped", "act"]);
}

#[test]
fn keeps_unsent_records_across_a_page_close_and_sends_them_next_time() {
    let mut h1 = Harness::new(99, 200_000);
    h1.record("act", json!({ "c": "engage" }), 5.0);
    let stored = h1.r.to_persist().unwrap();
    assert_eq!(stored.len(), 1);
    let mut h2 = Harness::with_store(stored, 0, 200_000, "s2");
    h2.flush();
    let kinds: Vec<String> = h2
        .sent()
        .iter()
        .map(|x| x["k"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(kinds, ["act"]);
}

#[test]
fn sends_at_most_500_records_per_batch() {
    let mut h = Harness::new(0, 200_000);
    for i in 0..1200 {
        h.record("act", json!({ "c": "crank" }), i as f64);
    }
    h.flush();
    let first: Value = serde_json::from_str(&h.bodies[0]).unwrap();
    assert!(first["recs"].as_array().unwrap().len() <= MAX_BATCH_RECS);
}

#[test]
fn a_send_in_flight_blocks_another_until_it_reports_back() {
    let mut h = Harness::new(0, 200_000);
    h.record("act", json!({}), 0.0);
    let b = h.r.begin_flush(h.t, &h.meta).unwrap();
    assert!(h.r.sending());
    assert!(h.r.begin_flush(h.t, &h.meta).is_none());
    h.r.end_flush(h.t, b.taken, true);
    assert!(!h.r.sending());
    assert_eq!(h.r.queued(), 0);
}

#[test]
fn turning_off_while_a_send_is_in_flight_is_safe() {
    let mut h = Harness::new(0, 200_000);
    h.record("act", json!({}), 0.0);
    let b = h.r.begin_flush(h.t, &h.meta).unwrap();
    h.r.set_enabled(false);
    h.r.end_flush(h.t, b.taken, true);
    assert_eq!(h.r.queued(), 0);
}
