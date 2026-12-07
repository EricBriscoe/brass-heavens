//! Playtest recorder: queues records, sends them in size-capped batches, retries with backoff, and
//! survives page closes. It does no I/O itself: the caller takes a batch with [`Recorder::begin_flush`],
//! sends it, and reports back with [`Recorder::end_flush`]; storage goes through [`Recorder::to_persist`].

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;

/// The server takes at most this many records per batch (the Worker's MAX_RECS).
pub const MAX_BATCH_RECS: usize = 500;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rec {
    /// Unique id (session + counter), so a record sent twice is stored once.
    pub i: String,
    /// Kind: act, ev, metric, snap, ui, err, session, dropped …
    pub k: String,
    /// Wall-clock ms.
    pub at: f64,
    /// Game clock (seconds; includes offline catch-up) when recorded: the replay timeline.
    pub gt: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<Value>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Meta {
    pub player: String,
    pub session: String,
    pub build: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<Value>,
}

pub struct RecorderOpts {
    pub max_batch_bytes: usize,
    pub max_queue_bytes: usize,
}

impl Default for RecorderOpts {
    fn default() -> Self {
        RecorderOpts {
            max_batch_bytes: 200_000,
            max_queue_bytes: 2_000_000,
        }
    }
}

/// One batch to POST to /api/ingest.
pub struct Batch {
    pub body: String,
    /// Records it carries from the front of the queue; hand back to `end_flush`.
    pub taken: usize,
}

#[derive(Serialize)]
struct Body<'a> {
    v: u8,
    #[serde(flatten)]
    meta: &'a Meta,
    recs: &'a [Rec],
}

fn bytes<T: Serialize>(x: &T) -> usize {
    serde_json::to_string(x).map(|s| s.len()).unwrap_or(0)
}

pub struct Recorder {
    o: RecorderOpts,
    queue: VecDeque<(Rec, usize)>,
    queue_bytes: usize,
    enabled: bool,
    sending: bool,
    fails: i32,
    next_try: f64,
    seq: u64,
}

impl Recorder {
    /// `loaded`: records a previous page left in storage (the caller then clears storage).
    pub fn new(loaded: Vec<Rec>, o: RecorderOpts) -> Self {
        let mut r = Recorder {
            o,
            queue: VecDeque::new(),
            queue_bytes: 0,
            enabled: true,
            sending: false,
            fails: 0,
            next_try: 0.0,
            seq: 0,
        };
        for rec in loaded {
            r.push(rec);
        }
        r
    }

    fn push(&mut self, r: Rec) {
        let n = bytes(&r) + 1;
        self.queue.push_back((r, n));
        self.queue_bytes += n;
        while self.queue_bytes > self.o.max_queue_bytes && self.queue.len() > 1 {
            let (_, n) = self.queue.pop_front().unwrap();
            self.queue_bytes -= n;
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Turning off forgets everything queued (the caller also clears storage).
    pub fn set_enabled(&mut self, v: bool) {
        self.enabled = v;
        if !v {
            self.queue.clear();
            self.queue_bytes = 0;
        }
    }

    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    pub fn sending(&self) -> bool {
        self.sending
    }

    pub fn record(&mut self, k: &str, d: Option<Value>, gt: f64, at: f64, session: &str) {
        if !self.enabled {
            return;
        }
        self.seq += 1;
        let i = format!("{session}.{}", self.seq);
        self.push(Rec {
            i,
            k: k.into(),
            at,
            gt: brass_engine::decimal::js_round(gt * 10.0) / 10.0,
            d,
        });
    }

    /// The next batch to send, or None (off, busy, empty, or backing off).
    pub fn begin_flush(&mut self, now: f64, meta: &Meta) -> Option<Batch> {
        if !self.enabled || self.sending || self.queue.is_empty() || now < self.next_try {
            return None;
        }
        let head = bytes(&Body {
            v: 1,
            meta,
            recs: &[],
        });
        let mut batch: Vec<Rec> = Vec::new();
        let mut size = head;
        let mut taken = 0;
        while taken < self.queue.len() {
            let (r, n) = &self.queue[taken];
            if n + head > self.o.max_batch_bytes {
                // Too big to ever send: replace it with a note.
                let note = Rec {
                    i: r.i.clone(),
                    k: "dropped".into(),
                    at: r.at,
                    gt: r.gt,
                    d: Some(serde_json::json!({ "kind": r.k, "bytes": n })),
                };
                self.queue_bytes = self.queue_bytes - n + 100;
                self.queue[taken] = (note, 100);
                continue;
            }
            if size + n > self.o.max_batch_bytes || batch.len() >= MAX_BATCH_RECS {
                break;
            }
            size += n;
            batch.push(r.clone());
            taken += 1;
        }
        if batch.is_empty() {
            return None;
        }
        self.sending = true;
        let body = serde_json::to_string(&Body {
            v: 1,
            meta,
            recs: &batch,
        })
        .ok()?;
        Some(Batch { body, taken })
    }

    /// Report the result of the batch from `begin_flush`.
    pub fn end_flush(&mut self, now: f64, taken: usize, ok: bool) {
        self.sending = false;
        if ok {
            for _ in 0..taken.min(self.queue.len()) {
                let (_, n) = self.queue.pop_front().unwrap();
                self.queue_bytes -= n;
            }
            self.fails = 0;
            self.next_try = 0.0;
        } else {
            self.fails += 1;
            self.next_try = now + (2000.0 * 2f64.powi(self.fails - 1)).min(60_000.0);
        }
    }

    /// Unsent records to write to storage on page hide; None while off.
    pub fn to_persist(&self) -> Option<Vec<Rec>> {
        self.enabled
            .then(|| self.queue.iter().map(|(r, _)| r.clone()).collect())
    }
}
