//! Playtest recording rules (src/app/playtest.svelte.ts), without I/O: the browser glue supplies
//! storage, the clock, ids and the game, sends the batches this hands out, and runs the
//! server-side forget. Records are queued from the start but nothing is sent until the player
//! answers the notice "That's fine"; "Don't send" (here or in any tab) stops sending and deletes.

use crate::saveguard::KeyValue;
use crate::telemetry::{Batch, Meta, Rec, Recorder, RecorderOpts};
use serde_json::{Map, Value, json};

pub struct Keys {
    pub player: &'static str,
    pub name: &'static str,
    pub recording: &'static str,
    pub queue: &'static str,
    pub notice: &'static str,
}

/// localStorage keys (unchanged from the TypeScript game).
pub const KEYS: Keys = Keys {
    player: "brass-heavens/player",
    name: "brass-heavens/player-name",
    recording: "brass-heavens/recording",
    queue: "brass-heavens/telemetry-queue",
    notice: "brass-heavens/notice-seen",
};

pub const CRANK_RUN_MS: f64 = 1000.0;
pub const SNAP_EVERY_PLAY_SEC: f64 = 300.0;
pub const METRIC_EVERY_MS: f64 = 30_000.0;
pub const FLUSH_EVERY_MS: f64 = 10_000.0;

/// Which errors a page reports: each distinct message once, and at most [`ErrorGate::MAX`], so a
/// failure that repeats every frame cannot crowd the player's real records out of the upload queue.
#[derive(Default)]
pub struct ErrorGate {
    seen: Vec<String>,
}

impl ErrorGate {
    pub const MAX: usize = 20;

    /// Whether to report this error (and remember it).
    pub fn admit(&mut self, msg: &str) -> bool {
        let key = slice_utf16(msg, 200);
        if self.seen.len() >= Self::MAX || self.seen.contains(&key) {
            return false;
        }
        self.seen.push(key);
        true
    }
}
const SNAP_AFTER: [&str; 5] = ["dawn", "precess", "startVigil", "buyHall", "buyAxiom"];

/// What the recorder needs to know about the game.
pub trait GameView {
    /// Game clock in seconds (the replay timeline).
    fn gt(&self) -> f64;
    fn play_seconds(&self) -> f64;
    fn night(&self) -> f64;
    fn age(&self) -> f64;
    /// The save as the player would export it (`BH1:` …).
    fn export(&self) -> String;
}

/// A JSON number written as JavaScript would: whole numbers without a fraction.
pub fn jnum(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9.007_199_254_740_992e15 {
        Value::from(x as i64)
    } else {
        json!(x)
    }
}

/// Player ids are the server's `^[\w-]{8,64}$`.
pub fn valid_id(p: &str) -> bool {
    (8..=64).contains(&p.len())
        && p.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

struct Run {
    turns: u32,
    moved: f64,
    gt: f64,
    at: f64,
}

/// The glue must now wait for any upload in flight, call [`Playtest::rotate_ids`], and POST the
/// returned old id to /api/forget.
#[must_use]
pub struct Forget;

pub struct Playtest<S: KeyValue> {
    store: S,
    sandbox: bool,
    pub enabled: bool,
    pub name: String,
    pub notice_seen: bool,
    pub player: String,
    pub session: String,
    pub rec: Recorder,
    last_snap_play: f64,
    last_engage_snap: f64,
    run: Option<Run>,
}

impl<S: KeyValue> Playtest<S> {
    /// A sandbox (a copy of someone's save opened from the dashboard) records nothing and never
    /// reads or writes this browser's own playtest storage.
    pub fn new(store: S, sandbox: bool, new_id: &mut dyn FnMut() -> String) -> Self {
        let player = match store.get(KEYS.player) {
            Some(p) if valid_id(&p) => p,
            _ => {
                let p = new_id();
                if !sandbox {
                    store.set(KEYS.player, &p);
                }
                p
            }
        };
        let loaded: Vec<Rec> = if sandbox {
            Vec::new()
        } else {
            let q = store
                .get(KEYS.queue)
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            store.set(KEYS.queue, "[]");
            q
        };
        let enabled = store.get(KEYS.recording).as_deref() != Some("off");
        let mut rec = Recorder::new(loaded, RecorderOpts::default());
        rec.set_enabled(enabled && !sandbox);
        Playtest {
            name: store.get(KEYS.name).unwrap_or_default(),
            notice_seen: store.get(KEYS.notice).is_some_and(|v| !v.is_empty()),
            session: new_id(),
            store,
            sandbox,
            enabled,
            player,
            rec,
            last_snap_play: f64::NEG_INFINITY,
            last_engage_snap: f64::NEG_INFINITY,
            run: None,
        }
    }

    fn set(&self, k: &str, v: &str) {
        if !self.sandbox {
            self.store.set(k, v);
        }
    }

    pub fn record(&mut self, k: &str, d: Value, gt: f64, now: f64) {
        self.rec.record(k, Some(d), gt, now, &self.session);
    }

    /// `{what, ...data}` as a `ui` record.
    pub fn ui(&mut self, what: &str, data: Value, now: f64, g: &dyn GameView) {
        let mut m = Map::new();
        m.insert("what".into(), what.into());
        if let Value::Object(extra) = data {
            m.extend(extra);
        }
        self.record("ui", Value::Object(m), g.gt(), now);
    }

    /// Crank turns pooled into one record per second of cranking.
    pub fn crank(&mut self, turns: u32, moved: f64, now: f64, gt: f64) {
        if self
            .run
            .as_ref()
            .is_some_and(|r| now - r.at >= CRANK_RUN_MS)
        {
            self.end_run(now);
        }
        let r = self.run.get_or_insert(Run {
            turns: 0,
            moved: 0.0,
            gt,
            at: now,
        });
        r.turns += turns;
        r.moved += moved;
    }

    /// Record the pooled crank turns as one command (replays apply them at the run's start).
    pub fn end_run(&mut self, now: f64) {
        let Some(r) = self.run.take() else { return };
        let d = json!({"c": "crank", "n": r.turns, "moved": jnum(r.moved), "ms": jnum(now - r.at), "src": "player"});
        self.record("act", d, r.gt, now);
    }

    /// A command the player or automation applied: `cmd` is its JSON (`{c: …}`).
    pub fn command(&mut self, cmd: Value, src: &str, now: f64, g: &dyn GameView) {
        self.end_run(now);
        let c = cmd
            .get("c")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut m = match cmd {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        m.insert("src".into(), src.into());
        self.record("act", Value::Object(m), g.gt(), now);
        if SNAP_AFTER.contains(&c.as_str()) {
            self.snapshot(&c, now, g);
        } else if c == "engage" && now - self.last_engage_snap > 60_000.0 {
            self.last_engage_snap = now;
            self.snapshot("engage", now, g);
        }
    }

    pub fn error(&mut self, place: &str, msg: &str, stack: &str, build: &str, now: f64, gt: f64) {
        let d = json!({"where": place, "msg": slice_utf16(msg, 500), "stack": slice_utf16(stack, 2000), "build": build});
        self.record("err", d, gt, now);
    }

    pub fn snapshot(&mut self, reason: &str, now: f64, g: &dyn GameView) {
        if !self.rec.enabled() {
            return;
        }
        let play = g.play_seconds();
        self.last_snap_play = play;
        let d = json!({"reason": reason, "save": g.export(), "night": jnum(g.night()), "age": jnum(g.age()), "play": jnum(brass_engine::decimal::js_round(play))});
        self.record("snap", d, g.gt(), now);
    }

    /// Every few seconds: ends a finished crank run; snapshots on play time or a replaced state.
    pub fn tick(&mut self, now: f64, g: &dyn GameView, state_replaced: bool) {
        if self
            .run
            .as_ref()
            .is_some_and(|r| now - r.at >= CRANK_RUN_MS)
        {
            self.end_run(now);
        }
        if state_replaced {
            self.snapshot("state replaced", now, g);
        } else if g.play_seconds() - self.last_snap_play >= SNAP_EVERY_PLAY_SEC {
            self.snapshot("periodic", now, g);
        }
    }

    /// Send only after the player said yes, only while sending is on in every tab, never in a sandbox.
    pub fn can_send(&mut self) -> bool {
        if self.enabled && self.store.get(KEYS.recording).as_deref() == Some("off") {
            self.disable(); // another tab turned it off
        }
        self.enabled && self.notice_seen && !self.sandbox
    }

    /// A `storage` event from another tab.
    pub fn on_storage(&mut self, key: Option<&str>, new_value: Option<&str>) {
        if !self.sandbox && key == Some(KEYS.recording) && new_value == Some("off") {
            self.disable();
        }
    }

    /// The player answered the notice. `Some(Forget)` when they declined: anything an earlier
    /// visit sent is to be deleted.
    pub fn acknowledge(&mut self, record: bool, now: f64, g: &dyn GameView) -> Option<Forget> {
        self.notice_seen = true;
        self.set(KEYS.notice, "1");
        if !record {
            return Some(self.begin_forget(now, g));
        }
        self.set_enabled(true, now, g);
        self.ui("notice", json!({"record": true}), now, g);
        self.end_run(now);
        None
    }

    fn disable(&mut self) {
        if !self.enabled {
            return;
        }
        self.enabled = false;
        self.set(KEYS.recording, "off");
        self.run = None;
        self.rec.set_enabled(false);
        self.set(KEYS.queue, "[]");
    }

    /// Turning sending off discards everything not yet sent; nothing more leaves the page.
    pub fn set_enabled(&mut self, on: bool, now: f64, g: &dyn GameView) {
        if !on {
            return self.disable();
        }
        if self.enabled {
            return;
        }
        self.enabled = true;
        self.set(KEYS.recording, "on");
        self.rec.set_enabled(!self.sandbox);
        self.ui("recording on", json!({}), now, g);
        self.snapshot("recording on", now, g);
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = slice_utf16(name, 40);
        let n = self.name.clone();
        self.set(KEYS.name, &n);
    }

    /// First step of deleting: stop recording and drop what is queued.
    pub fn begin_forget(&mut self, now: f64, g: &dyn GameView) -> Forget {
        self.set_enabled(false, now, g);
        Forget
    }

    /// After any upload in flight has settled: the server refuses the old id from now on, so if
    /// sending is turned back on it starts afresh. Returns the old id to send to /api/forget.
    pub fn rotate_ids(&mut self, new_id: &mut dyn FnMut() -> String) -> String {
        let old = std::mem::replace(&mut self.player, new_id());
        self.session = new_id();
        let p = self.player.clone();
        self.set(KEYS.player, &p);
        old
    }

    /// On page hide: keep unsent records for next time.
    pub fn persist(&mut self) {
        if self.sandbox {
            return;
        }
        if let Some(recs) = self.rec.to_persist()
            && let Ok(s) = serde_json::to_string(&recs)
        {
            self.store.set(KEYS.queue, &s);
        }
    }

    /// The next batch to POST to /api/ingest, if sending is allowed and due.
    pub fn begin_flush(&mut self, now: f64, build: &str, device: Option<Value>) -> Option<Batch> {
        if !self.can_send() {
            return None;
        }
        let name = self.name.trim();
        let meta = Meta {
            player: self.player.clone(),
            session: self.session.clone(),
            build: build.into(),
            name: (!name.is_empty()).then(|| name.to_string()),
            device,
        };
        self.rec.begin_flush(now, &meta)
    }

    /// `ok`: the server took the batch, or will never take it (400, 410, 413), so drop it.
    pub fn end_flush(&mut self, now: f64, taken: usize, ok: bool) {
        self.rec.end_flush(now, taken, ok);
    }
}

/// `s.slice(0, n)` in UTF-16 code units, without splitting a character.
fn slice_utf16(s: &str, n: usize) -> String {
    let mut units = 0;
    s.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= n
        })
        .collect()
}
