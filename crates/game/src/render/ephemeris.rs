//! A music-box strip of upcoming chimes: one row per sphere, near-linear close to now, compressed
//! further out (src/render/ephemeris.ts).

use super::orrery::context_2d;
use super::rosette::orbit_layout;
use super::theme::{FONT_GLYPH, FONT_UI, c, fit_canvas};
use crate::format::fmt_time;
use brass_engine::comets::upcoming_comets;
use brass_engine::content::spheres::SPHERES;
use brass_engine::decimal::js_number_to_string;
use brass_engine::derived::{comets_on, tempo};
use brass_engine::live::live;
use brass_engine::state::GameState;
use brass_engine::tuning::Compiled;
use std::collections::HashSet;
use std::f64::consts::PI;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// How many beats ahead the strip shows.
pub fn horizon(c: &Compiled, beat: f64, draft_l: Option<f64>) -> f64 {
    let l = c.full_l;
    let to_gc = if l == f64::INFINITY {
        f64::INFINITY
    } else {
        l - (beat % l)
    };
    let max_p = c.periods.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let b2 = 48f64
        .max(max_p * 6.0)
        .max(if to_gc.is_finite() { to_gc * 1.15 } else { 0.0 })
        .max(draft_l.map_or(0.0, |d| d * 1.15));
    b2.min(1e9)
}

/// Beats from now (within `b2`) where two or more spheres chime together, with how many chime;
/// most crowded first, at most 160.
pub fn conjunction_marks(c: &Compiled, beat: f64, b2: f64) -> Vec<(f64, usize)> {
    let mut marks: Vec<(f64, usize)> = Vec::new();
    let mut seen: HashSet<u64> = HashSet::new();
    for p in &c.pairs {
        if p.lcm == f64::INFINITY {
            continue;
        }
        let mut d = p.lcm - (beat % p.lcm);
        let mut m = 0;
        while m < 200 && d <= b2 {
            if seen.insert(d.to_bits()) {
                marks.push((d, 0));
            }
            m += 1;
            d += p.lcm;
        }
    }
    for (d, n) in &mut marks {
        *n = c
            .periods
            .iter()
            .filter(|&&per| (beat + *d) % per == 0.0)
            .count();
    }
    marks.sort_by_key(|m| std::cmp::Reverse(m.1));
    marks.truncate(160);
    marks
}

pub struct EphemerisRenderer {
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
}

fn px(n: f64, dpr: f64, font: &str) -> String {
    format!("{}px {font}", js_number_to_string(n * dpr))
}

impl EphemerisRenderer {
    pub fn new(canvas: HtmlCanvasElement) -> Option<EphemerisRenderer> {
        let ctx = context_2d(&canvas)?;
        Some(EphemerisRenderer { canvas, ctx })
    }

    /// Draws the strip; returns its horizon in beats.
    pub fn draw(&self, s: &GameState, hall: usize, draft_l: Option<f64>, ghost_label: &str) -> f64 {
        let (w, h, dpr) = fit_canvas(&self.canvas);
        let ctx = &self.ctx;
        ctx.clear_rect(0.0, 0.0, w, h);
        let lv = live(s);
        let hl = lv.halls.iter().find(|x| x.hall == hall);
        let (left, right, top, bottom) = (34.0 * dpr, w - 8.0 * dpr, 16.0 * dpr, h - 6.0 * dpr);
        ctx.set_font(&px(11.0, dpr, FONT_UI));
        ctx.set_fill_style_str(c::DIM);
        ctx.set_text_baseline("top");
        let Some(hl) = hl else {
            let _ = ctx.fill_text("Mount a sphere to see its chimes.", left, top);
            return 0.0;
        };
        let cmp = &hl.c;
        let (order, _) = orbit_layout(&cmp.periods, 1.0);
        let beat = s.beat;
        let l = cmp.full_l;
        let to_gc = if l == f64::INFINITY {
            f64::INFINITY
        } else {
            l - (beat % l)
        };
        // JS truthiness: a draft cycle of 0 counts as none.
        let draft_l = draft_l.filter(|&d| d != 0.0 && !d.is_nan());
        let b2 = horizon(cmp, beat, draft_l);
        let k = 4f64.max(b2 / 50.0);
        let x = |d: f64| left + ((right - left) * (d.max(0.0) / k).ln_1p()) / (b2 / k).ln_1p();
        let n = cmp.n as f64;
        let row_h = (14.0 * dpr).min((bottom - top) / n.max(1.0));

        // Comet windows.
        let t = tempo(s);
        if comets_on(s) && t > 0.0 {
            for cw in upcoming_comets(s, 2) {
                let (d0, d1) = ((cw.start - s.clock) * t, (cw.end - s.clock) * t);
                if d1 < 0.0 {
                    continue;
                }
                if d0 > b2 {
                    ctx.set_fill_style_str(c::LIGHT);
                    ctx.set_text_align("right");
                    let _ = ctx.fill_text(
                        &format!("☄ in {} →", fmt_time(cw.start - s.clock)),
                        right,
                        2.0 * dpr,
                    );
                    ctx.set_text_align("left");
                    break;
                }
                let xa = x(d0.max(0.0));
                let xb = (xa + 2.0 * dpr).max(x(b2.min(d1)));
                ctx.set_fill_style_str("rgba(255,241,194,0.10)");
                ctx.fill_rect(xa, top, xb - xa, bottom - top);
                ctx.set_fill_style_str(c::LIGHT);
                let _ = ctx.fill_text("☄ comet", xa + 2.0 * dpr, 2.0 * dpr);
            }
        }

        // Conjunctions: beats where two or more spheres chime together.
        for (d, cnt) in conjunction_marks(cmp, beat, b2) {
            let xx = x(d);
            let gc = cnt == cmp.n && cmp.n > 1;
            if gc {
                ctx.set_stroke_style_str(c::BRASS_HI);
            } else {
                ctx.set_stroke_style_str(&format!(
                    "rgba(227,194,126,{})",
                    js_number_to_string(0.15 + 0.5 * (cnt as f64 / n))
                ));
            }
            ctx.set_line_width(if gc { 2.0 } else { 1.0 } * dpr);
            ctx.begin_path();
            ctx.move_to(xx, top);
            ctx.line_to(xx, top + row_h * n);
            ctx.stroke();
        }

        // Rows of chimes.
        for (row, &i) in order.iter().enumerate() {
            let p = cmp.periods[i];
            let sphere = &SPHERES[hl.idx[i]];
            let y = top + row as f64 * row_h + row_h / 2.0;
            ctx.set_fill_style_str(sphere.color);
            ctx.set_font(&px(10.0, dpr, FONT_GLYPH));
            ctx.set_text_baseline("middle");
            let _ = ctx.fill_text(sphere.glyph, 4.0 * dpr, y);
            ctx.set_fill_style_str(c::DIM);
            ctx.set_font(&px(9.0, dpr, FONT_UI));
            let _ = ctx.fill_text(&js_number_to_string(p), 14.0 * dpr, y);
            let mut d = p - (beat % p);
            let mut last_x = -1.0;
            ctx.set_fill_style_str(sphere.color);
            let mut m = 0;
            while m < 400 && d <= b2 {
                let xx = x(d);
                if xx - last_x < 1.5 * dpr {
                    ctx.fill_rect(last_x, y - dpr, 1f64.max(x(b2) - last_x), 2.0 * dpr);
                    break;
                }
                last_x = xx;
                ctx.begin_path();
                let _ = ctx.arc(xx, y, 2.2 * dpr, 0.0, PI * 2.0);
                ctx.fill();
                m += 1;
                d += p;
            }
        }

        // Labels: next Grand Conjunction and the draft's ghost.
        ctx.set_text_baseline("top");
        ctx.set_font(&px(11.0, dpr, FONT_UI));
        if cmp.n > 1 && to_gc.is_finite() && to_gc <= b2 {
            ctx.set_fill_style_str(c::BRASS_HI);
            let xx = x(to_gc);
            let _ = ctx.fill_text(
                "Grand Conjunction",
                (xx + 3.0 * dpr).min(right - 100.0 * dpr),
                2.0 * dpr,
            );
        }
        if let Some(dl) = draft_l.filter(|&d| d <= b2) {
            let xx = x(dl);
            let dash = js_sys::Array::of2(&(3.0 * dpr).into(), &(3.0 * dpr).into());
            let _ = ctx.set_line_dash(&dash);
            ctx.set_stroke_style_str(c::VERDIGRIS);
            ctx.set_line_width(dpr);
            ctx.begin_path();
            ctx.move_to(xx, top);
            ctx.line_to(xx, bottom);
            ctx.stroke();
            let _ = ctx.set_line_dash(&js_sys::Array::new());
            ctx.set_fill_style_str(c::VERDIGRIS);
            ctx.set_text_baseline("bottom");
            let _ = ctx.fill_text(
                ghost_label,
                (xx + 3.0 * dpr).min(right - 110.0 * dpr),
                bottom,
            );
        }
        ctx.set_stroke_style_str(c::BRASS);
        ctx.set_line_width(dpr);
        ctx.begin_path();
        ctx.move_to(left, top - 2.0 * dpr);
        ctx.line_to(left, bottom);
        ctx.stroke();
        b2
    }
}
