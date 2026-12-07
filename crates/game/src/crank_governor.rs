//! Turns raw crank presses into turns. Spamming is welcome; machines are not:
//!  - clicks made by scripts (untrusted events) are ignored;
//!  - a token bucket allows a burst of 30 and then 20 turns a second, about the fastest a hand can go;
//!  - presses at machine-regular intervals (30 fast intervals that vary by under 3%) make the crank
//!    slip for 4 seconds. Human tapping varies far more than that.
//!
//! Accepted presses are pooled and handed over once a frame as one batched command.

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlipInfo {
    pub cv: f64,
    pub mean_ms: f64,
}

pub struct GovernorOpts {
    pub rate_per_sec: f64,
    pub burst: f64,
    /// Intervals examined for regularity.
    pub window: usize,
    /// Intervals longer than this (ms) are not "fast" and reset the regularity check.
    pub fast_ms: f64,
    /// Coefficient of variation below which a run of fast presses is machine-made.
    pub min_cv: f64,
    pub slip_ms: f64,
    pub on_slip: Option<Box<dyn FnMut(SlipInfo)>>,
}

impl Default for GovernorOpts {
    fn default() -> Self {
        GovernorOpts {
            rate_per_sec: 20.0,
            burst: 30.0,
            window: 30,
            fast_ms: 250.0,
            min_cv: 0.03,
            slip_ms: 4000.0,
            on_slip: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Ok,
    Dropped,
    Slipping,
    Ignored,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GovernorStats {
    pub presses: u32,
    pub accepted: u32,
    pub dropped: u32,
    pub ignored: u32,
    pub slips: u32,
}

pub struct CrankGovernor {
    o: GovernorOpts,
    tokens: f64,
    last_refill: f64,
    last_press: f64,
    slip_until: f64,
    pending: u32,
    intervals: VecDeque<f64>,
    st: GovernorStats,
}

impl CrankGovernor {
    pub fn new(o: GovernorOpts) -> Self {
        let tokens = o.burst;
        CrankGovernor {
            o,
            tokens,
            last_refill: f64::NEG_INFINITY,
            last_press: f64::NEG_INFINITY,
            slip_until: f64::NEG_INFINITY,
            pending: 0,
            intervals: VecDeque::new(),
            st: GovernorStats::default(),
        }
    }

    fn regular(&self) -> Option<SlipInfo> {
        if self.intervals.len() < self.o.window {
            return None;
        }
        let n = self.intervals.len() as f64;
        let mean = self.intervals.iter().sum::<f64>() / n;
        let sd = (self
            .intervals
            .iter()
            .map(|b| (b - mean) * (b - mean))
            .sum::<f64>()
            / n)
            .sqrt();
        let cv = if mean > 0.0 { sd / mean } else { 0.0 };
        (cv < self.o.min_cv).then_some(SlipInfo { cv, mean_ms: mean })
    }

    /// A press at time `t` (ms, any monotonic clock). `trusted` is `Event.isTrusted`.
    pub fn press(&mut self, t: f64, trusted: bool) -> Press {
        self.st.presses += 1;
        if !trusted {
            self.st.ignored += 1;
            return Press::Ignored;
        }
        if self.last_refill > f64::NEG_INFINITY {
            self.tokens = self
                .o
                .burst
                .min(self.tokens + (t - self.last_refill) / 1000.0 * self.o.rate_per_sec);
        }
        self.last_refill = t;
        let gap = t - self.last_press;
        self.last_press = t;
        if t < self.slip_until {
            self.st.dropped += 1;
            return Press::Slipping;
        }
        if gap <= self.o.fast_ms {
            self.intervals.push_back(gap);
            if self.intervals.len() > self.o.window {
                self.intervals.pop_front();
            }
        } else {
            self.intervals.clear();
        }
        if let Some(machine) = self.regular() {
            self.slip_until = t + self.o.slip_ms;
            self.intervals.clear();
            self.st.slips += 1;
            self.st.dropped += 1;
            if let Some(f) = self.o.on_slip.as_mut() {
                f(machine);
            }
            return Press::Slipping;
        }
        if self.tokens < 1.0 {
            self.st.dropped += 1;
            return Press::Dropped;
        }
        self.tokens -= 1.0;
        self.pending += 1;
        self.st.accepted += 1;
        Press::Ok
    }

    /// Turns accepted since the last call.
    pub fn take(&mut self) -> u32 {
        std::mem::take(&mut self.pending)
    }

    pub fn slipping(&self, t: f64) -> bool {
        t < self.slip_until
    }

    pub fn stats(&self) -> GovernorStats {
        self.st
    }
}
