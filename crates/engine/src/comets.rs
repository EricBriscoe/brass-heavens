//! Comet schedule (`src/engine/comets.ts`).

use crate::content::economy::econ;
use crate::derived::comet_window_sec;
use crate::jsmath::{imul, to_int32};
use crate::math::mulberry32;
use crate::state::GameState;

/// Seconds between the opening of comet k-1 and comet k.
pub fn comet_interval(s: &GameState, k: f64) -> f64 {
    let seed = to_int32(s.seed) ^ imul(to_int32(k + 1.0), 0x9e37_79b1_u32 as i32);
    let r = mulberry32(seed as u32 as f64).next();
    let c = &econ().comet;
    let sec = c.min_sec + (c.max_sec - c.min_sec) * r;
    if s.vigil.as_deref() == Some("comet") {
        sec / 4.0
    } else {
        sec
    }
}

/// Make sure the next comet is scheduled and not already behind the clock.
pub fn normalize_comets(s: &mut GameState) {
    if s.comet_at < 0.0 {
        s.comet_at = s.clock + comet_interval(s, s.comet_index);
    }
    let w = comet_window_sec(s);
    while s.clock >= s.comet_at + w {
        s.comet_index += 1.0;
        s.comet_at += comet_interval(s, s.comet_index);
        s.comet_hit = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CometWindow {
    pub start: f64,
    pub end: f64,
    pub index: f64,
}

/// The next n comet windows as [start, end) clock times.
pub fn upcoming_comets(s: &GameState, n: usize) -> Vec<CometWindow> {
    let w = comet_window_sec(s);
    let mut out = Vec::with_capacity(n);
    let mut at = if s.comet_at < 0.0 {
        s.clock + comet_interval(s, s.comet_index)
    } else {
        s.comet_at
    };
    for k in 0..n {
        out.push(CometWindow {
            start: at,
            end: at + w,
            index: s.comet_index + k as f64,
        });
        at += comet_interval(s, s.comet_index + k as f64 + 1.0);
    }
    out
}
