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

/// Comets a schedule may fall behind the clock and still be walked one by one, as TypeScript does.
/// A million is at least 19 years of play with comets off; only a crafted save gets there (and
/// TypeScript then walks for as long as the clock is large, or forever at Infinity).
const MAX_COMET_SKIPS: u32 = 1_000_000;

/// Make sure the next comet is scheduled and not already behind the clock.
pub fn normalize_comets(s: &mut GameState) {
    if s.comet_at < 0.0 {
        s.comet_at = s.clock + comet_interval(s, s.comet_index);
    }
    let w = comet_window_sec(s);
    let mut skips = 0;
    while s.clock >= s.comet_at + w {
        if skips == MAX_COMET_SKIPS {
            // Restart the schedule from now. A clock too large for its seconds to count gets no
            // more comets, so time can still move past this point.
            s.comet_at = s.clock + comet_interval(s, s.comet_index);
            if !(s.clock < s.comet_at) {
                s.comet_at = f64::INFINITY;
            }
            s.comet_hit = false;
            return;
        }
        skips += 1;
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
