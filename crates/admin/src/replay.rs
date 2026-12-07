//! Replays a player's game from their save snapshots and logged commands (src/admin/replay.ts).
//! The engine is deterministic, so between snapshots the replay re-simulates the real game; at each
//! snapshot it resyncs to the saved state and records how far the re-simulation had drifted.
//!
//! Loading a snapshot is a fetch, so moves are split in two: `needs_seek`/`needs_step` name the
//! snapshots a move will load, the caller fetches them, then `seek`/`step` run synchronously.

use crate::api::{EventRow, SnapRow};
use brass_engine::advance::{AdvanceOpts, advance_time};
use brass_engine::automation::auto_buy;
use brass_engine::commands::{Command, apply_command, parse_command};
use brass_engine::decimal::Decimal;
use brass_engine::state::GameState;
use serde_json::Value;
use std::cmp::Ordering;

/// A logged command.
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub id: String,
    pub at: f64,
    pub gt: f64,
    pub cmd: Command,
    pub src: String,
}

/// One stretch of play that starts at a snapshot; `start` is its place on the replay axis (game seconds).
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub snap: SnapRow,
    pub start: f64,
    pub span: f64,
    pub acts: Vec<Act>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub segments: Vec<Segment>,
    pub end: f64,
}

/// `a.at - b.at || id order`.
fn by_time(a: (f64, &str), b: (f64, &str)) -> Ordering {
    let d = a.0 - b.0;
    if d < 0.0 {
        Ordering::Less
    } else if d > 0.0 {
        Ordering::Greater
    } else {
        a.1.cmp(b.1)
    }
}

fn sorted_events(events: &[EventRow]) -> Vec<&EventRow> {
    let mut v: Vec<&EventRow> = events.iter().collect();
    v.sort_by(|a, b| by_time((a.at, &a.id), (b.at, &b.id)));
    v
}

/// Well-formed commands from `act` records, in the order they happened.
pub fn acts_from(events: &[EventRow]) -> Vec<Act> {
    let mut out = Vec::new();
    for e in sorted_events(events) {
        if e.kind != "act" {
            continue;
        }
        let Some(text) = e.data.as_deref().filter(|d| !d.is_empty()) else {
            continue;
        };
        let Ok(d) = serde_json::from_str::<Value>(text) else {
            continue;
        };
        let Some(cmd) = parse_command(&d) else {
            continue;
        };
        let src = match d.get("src") {
            None | Some(Value::Null) => "player".to_string(),
            v => crate::js::str(v),
        };
        out.push(Act {
            id: e.id.clone(),
            at: e.at,
            gt: e.gt,
            cmd,
            src,
        });
    }
    out
}

pub fn build_timeline(snaps: &[SnapRow], events: &[EventRow]) -> Timeline {
    let mut ss: Vec<&SnapRow> = snaps.iter().collect();
    ss.sort_by(|a, b| by_time((a.at, &a.id), (b.at, &b.id)));
    let acts = acts_from(events);
    let evs = sorted_events(events);
    let mut segments = Vec::new();
    let mut start = 0.0;
    for (k, snap) in ss.iter().enumerate() {
        let next = ss.get(k + 1);
        let in_seg = |at: f64| at >= snap.at && next.is_none_or(|n| at < n.at);
        let mine: Vec<Act> = acts.iter().filter(|a| in_seg(a.at)).cloned().collect();
        let span = match next {
            Some(n) if n.gt >= snap.gt => n.gt - snap.gt,
            // The last stretch, or one that ended in a reset or import: it runs to its last record.
            _ => {
                let tail = evs
                    .iter()
                    .filter(|e| in_seg(e.at))
                    .fold(snap.gt, |m, e| f64::max(m, e.gt));
                f64::max(0.0, tail - snap.gt)
            }
        };
        segments.push(Segment {
            snap: (*snap).clone(),
            start,
            span,
            acts: mine,
        });
        start += span;
    }
    Timeline {
        segments,
        end: start,
    }
}

/// Where a record (wall time `at`, game clock `gt`) sits on the replay axis.
pub fn pos_of(tl: &Timeline, at: f64, gt: f64) -> f64 {
    let Some(seg) = tl.segments.iter().rfind(|s| s.snap.at <= at) else {
        return 0.0;
    };
    seg.start + f64::max(0.0, f64::min(seg.span, gt - seg.snap.gt))
}

/// Loads a snapshot's state by id.
pub type Load<'a> = dyn FnMut(&str) -> Result<GameState, String> + 'a;

pub struct Replayer {
    pub tl: Timeline,
    pub state: Option<GameState>,
    pub pos: f64,
    pub resyncs: u32,
    /// Lumen (log10) the re-simulation was off by at the last resync; ~0 means the replay is faithful.
    pub last_drift: Option<f64>,
    seg: Option<usize>,
    next_act: usize,
}

impl Replayer {
    pub fn new(tl: Timeline) -> Self {
        Replayer {
            tl,
            state: None,
            pos: 0.0,
            resyncs: 0,
            last_drift: None,
            seg: None,
            next_act: 0,
        }
    }

    pub fn segment(&self) -> Option<&Segment> {
        self.seg.and_then(|k| self.tl.segments.get(k))
    }

    fn seg_at(&self, pos: f64) -> usize {
        self.tl
            .segments
            .iter()
            .rposition(|s| s.start <= pos)
            .unwrap_or(0)
    }

    fn clamp(&self, pos: f64) -> f64 {
        f64::max(0.0, f64::min(self.tl.end, pos))
    }

    /// Snapshot ids [`Replayer::seek`] to `pos` will load.
    pub fn needs_seek(&self, pos: f64) -> Vec<String> {
        if self.tl.segments.is_empty() {
            return vec![];
        }
        vec![
            self.tl.segments[self.seg_at(self.clamp(pos))]
                .snap
                .id
                .clone(),
        ]
    }

    /// Snapshot ids [`Replayer::step`] by `d` will load.
    pub fn needs_step(&self, d: f64) -> Vec<String> {
        let (Some(_), Some(k)) = (&self.state, self.seg) else {
            return self.needs_seek(self.pos + d);
        };
        let target = f64::min(self.tl.end, self.pos + d);
        let mut out = vec![];
        let mut k = k;
        while target > self.tl.segments[k].start + self.tl.segments[k].span
            && k + 1 < self.tl.segments.len()
        {
            k += 1;
            out.push(self.tl.segments[k].snap.id.clone());
        }
        out
    }

    fn run(&mut self, dt: f64) {
        if dt > 1e-9
            && let Some(s) = &mut self.state
        {
            let mut hook = auto_buy;
            let opts = AdvanceOpts {
                on_segment: Some(&mut hook),
                segment_sec: Some(f64::max(1.0, dt / 2000.0)),
                ..AdvanceOpts::default()
            };
            advance_time(s, dt, opts);
        }
    }

    /// Re-simulate within the current segment up to game clock `gt`, applying its commands on the way.
    fn advance_to(&mut self, gt: f64) {
        let Some(k) = self.seg else { return };
        while let Some(a) = self.tl.segments[k]
            .acts
            .get(self.next_act)
            .filter(|a| a.gt <= gt + 1e-9)
            .cloned()
        {
            self.next_act += 1;
            let clock = self.state.as_ref().map_or(0.0, |s| s.clock);
            self.run(a.gt - clock);
            if let Some(s) = &mut self.state {
                apply_command(s, &a.cmd);
            }
        }
        let clock = self.state.as_ref().map_or(0.0, |s| s.clock);
        self.run(gt - clock);
    }

    fn enter(&mut self, k: usize, load: &mut Load) -> Result<(), String> {
        self.seg = Some(k);
        self.next_act = 0;
        self.state = Some(load(&self.tl.segments[k].snap.id)?);
        Ok(())
    }

    pub fn seek(&mut self, pos: f64, load: &mut Load) -> Result<(), String> {
        if self.tl.segments.is_empty() {
            return Ok(());
        }
        let pos = self.clamp(pos);
        let k = self.seg_at(pos);
        self.enter(k, load)?;
        let seg = &self.tl.segments[k];
        self.advance_to(seg.snap.gt + (pos - seg.start));
        self.pos = pos;
        Ok(())
    }

    /// Play forward by `d` seconds of game time, resyncing at each snapshot crossed.
    pub fn step(&mut self, d: f64, load: &mut Load) -> Result<(), String> {
        if self.state.is_none() {
            return self.seek(self.pos + d, load);
        }
        let target = f64::min(self.tl.end, self.pos + d);
        while let Some(k) = self.seg {
            let seg = &self.tl.segments[k];
            if !(target > seg.start + seg.span && k + 1 < self.tl.segments.len()) {
                break;
            }
            let (gt0, end) = (seg.snap.gt, seg.snap.gt + seg.span);
            self.advance_to(end);
            let replayed = self.state.take();
            self.enter(k + 1, load)?;
            if self.tl.segments[k + 1].snap.gt >= gt0
                && let (Some(a), Some(b)) = (replayed, &self.state)
            {
                let one = Decimal::from(1.0);
                self.last_drift = Some((a.lumen + one).log10() - (b.lumen + one).log10());
                self.resyncs += 1;
            }
        }
        if let Some(k) = self.seg {
            let seg = &self.tl.segments[k];
            self.advance_to(seg.snap.gt + (target - seg.start));
        }
        self.pos = target;
        Ok(())
    }
}
