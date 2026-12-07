//! The orrery: sky, limb, rosette, orbits, spheres, flashes and comets (src/render/orrery.ts).

use super::rosette::{RosetteSpec, draw_rosette, orbit_layout};
use super::theme::{FONT_GLYPH, c, fit_canvas};
use brass_engine::content::halls::HALLS;
use brass_engine::content::spheres::SPHERES;
use brass_engine::derived::{comet_window_sec, comets_on, tempo};
use brass_engine::live::live;
use brass_engine::state::GameState;
use std::f64::consts::PI;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

const TAU: f64 = PI * 2.0;

/// Where the orrery was last drawn (device pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub radii: Vec<f64>,
    pub order: Vec<usize>,
}

/// A 2D context of a canvas (None outside a browser or if the canvas refuses one).
pub fn context_2d(cv: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    cv.get_context("2d")
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
}

fn circle(ctx: &CanvasRenderingContext2d, x: f64, y: f64, r: f64) {
    ctx.begin_path();
    let _ = ctx.arc(x, y, r, 0.0, TAU);
}

/// `rgba(255,241,194,a)`: the warm light of flashes and glows.
fn glow(a: f64) -> String {
    format!(
        "rgba(255,241,194,{})",
        brass_engine::decimal::js_number_to_string(a)
    )
}

pub struct OrreryRenderer {
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    rosette: HtmlCanvasElement,
    rosette_key: String,
    syzygy_at: f64,
    pub layout: Option<Layout>,
}

impl OrreryRenderer {
    pub fn new(canvas: HtmlCanvasElement) -> Option<OrreryRenderer> {
        let ctx = context_2d(&canvas)?;
        let rosette = crate::browser::document()
            .create_element("canvas")
            .ok()?
            .dyn_into::<HtmlCanvasElement>()
            .ok()?;
        Some(OrreryRenderer {
            canvas,
            ctx,
            rosette,
            rosette_key: String::new(),
            syzygy_at: -1.0,
            layout: None,
        })
    }

    pub fn syzygy(&mut self, now: f64) {
        self.syzygy_at = now;
    }

    pub fn draw(&mut self, s: &GameState, hall: usize, now: f64, reduced: bool) {
        let (w, h, dpr) = fit_canvas(&self.canvas);
        let ctx = &self.ctx;
        let _ = ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        ctx.clear_rect(0.0, 0.0, w, h);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let r_big = w.min(h) * 0.46;

        // Sky.
        if let Ok(g) = ctx.create_radial_gradient(cx, cy, r_big * 0.1, cx, cy, w.max(h) * 0.75) {
            let _ = g.add_color_stop(0.0, "#16223c");
            let _ = g.add_color_stop(1.0, c::NIGHT);
            ctx.set_fill_style_canvas_gradient(&g);
            ctx.fill_rect(0.0, 0.0, w, h);
        }
        for (k, st) in s.stars.iter().enumerate() {
            let tw = if reduced {
                0.8
            } else {
                0.55 + 0.45 * (now / 900.0 + k as f64 * 1.7).sin()
            };
            ctx.set_global_alpha(st.mag.min(1.0) * tw);
            ctx.set_fill_style_str(c::LIGHT);
            circle(ctx, st.x * w, st.y * h, (0.6 + st.mag * 0.9) * dpr);
            ctx.fill();
        }
        ctx.set_global_alpha(1.0);

        // Limb with engraved ticks.
        ctx.set_stroke_style_str(c::BRASS_DIM);
        ctx.set_line_width(dpr);
        circle(ctx, cx, cy, r_big * 1.02);
        ctx.stroke();
        for k in 0..72 {
            let a = (k as f64 / 72.0) * TAU;
            let len = if k % 6 == 0 { 10.0 } else { 4.0 };
            ctx.begin_path();
            ctx.move_to(cx + a.cos() * r_big * 1.02, cy + a.sin() * r_big * 1.02);
            ctx.line_to(
                cx + a.cos() * (r_big * 1.02 + len * dpr),
                cy + a.sin() * (r_big * 1.02 + len * dpr),
            );
            ctx.stroke();
        }

        let lv = live(s);
        let Some(hl) = lv.halls.iter().find(|x| x.hall == hall) else {
            self.layout = None;
            self.draw_sun(cx, cy, r_big, dpr, HALLS[hall].tint);
            return;
        };
        let t = tempo(s);
        let tint = HALLS[hall].tint;
        let cmp = &hl.c;
        let (order, radii) = orbit_layout(&cmp.periods, r_big);

        // Rosette (cached per tuning and size).
        let key = format!(
            "{hall}|{}|{}|{w}x{h}",
            cmp.periods
                .iter()
                .map(|p| brass_engine::decimal::js_number_to_string(*p))
                .collect::<Vec<_>>()
                .join(","),
            cmp.pairs
                .iter()
                .map(|p| format!("{}-{}", p.i, p.j))
                .collect::<Vec<_>>()
                .join(",")
        );
        if key != self.rosette_key {
            self.rosette_key = key;
            self.rosette.set_width(w as u32);
            self.rosette.set_height(h as u32);
            if let Some(rc) = context_2d(&self.rosette) {
                rc.clear_rect(0.0, 0.0, w, h);
                let spec = RosetteSpec {
                    periods: &cmp.periods,
                    radii: &radii,
                    pairs: cmp.pairs.iter().map(|p| (p.i, p.j)).collect(),
                };
                draw_rosette(&rc, cx, cy, &spec, tint, 0.09, dpr * 0.8);
            }
        }
        let _ = ctx.draw_image_with_html_canvas_element(&self.rosette, 0.0, 0.0);

        // Orbits and Index.
        ctx.set_stroke_style_str(c::BRASS_DIM);
        ctx.set_line_width(dpr);
        for &r in &radii {
            circle(ctx, cx, cy, r);
            ctx.stroke();
        }
        ctx.set_stroke_style_str(c::BRASS);
        ctx.set_line_width(1.5 * dpr);
        ctx.begin_path();
        ctx.move_to(cx, cy);
        ctx.line_to(cx, cy - r_big * 1.06);
        ctx.stroke();

        // Grand Conjunction glow (stateless: time since the last one), at most ~3 per second.
        let l = cmp.full_l;
        let frac = s.beat_frac;
        if !reduced && t > 0.0 && l != f64::INFINITY && l / t >= 0.34 && s.beat > 0.0 {
            let since = ((s.beat % l) + frac) / t;
            if since < 0.7 {
                let a = 1.0 - since / 0.7;
                if let Ok(gg) = ctx.create_radial_gradient(
                    cx,
                    cy - r_big * 0.5,
                    0.0,
                    cx,
                    cy - r_big * 0.5,
                    r_big * 1.1,
                ) {
                    let _ = gg.add_color_stop(0.0, &glow(0.35 * a));
                    let _ = gg.add_color_stop(1.0, "rgba(255,241,194,0)");
                    ctx.set_fill_style_canvas_gradient(&gg);
                    ctx.fill_rect(0.0, 0.0, w, h);
                }
            }
        }
        if !reduced && now - self.syzygy_at < 1200.0 {
            let a = 1.0 - (now - self.syzygy_at) / 1200.0;
            ctx.set_stroke_style_str(&glow(0.6 * a));
            ctx.set_line_width(3.0 * dpr);
            circle(ctx, cx, cy, r_big * (1.02 + 0.08 * (1.0 - a)));
            ctx.stroke();
        }

        self.draw_sun(cx, cy, r_big, dpr, tint);

        // Spheres.
        for i in 0..cmp.n {
            let p = cmp.periods[i];
            let sphere = &SPHERES[hl.idx[i]];
            let r = radii[i];
            let rate = t / p;
            let size = (3.4 + hl.idx[i] as f64 * 0.55) * dpr;
            if rate > 8.0 {
                ctx.set_stroke_style_str(sphere.color);
                ctx.set_global_alpha(0.5);
                ctx.set_line_width(size * 0.9);
                circle(ctx, cx, cy, r);
                ctx.stroke();
                ctx.set_global_alpha(1.0);
                continue;
            }
            let phase = ((s.beat % p) + frac) / p;
            let a = -PI / 2.0 + phase * TAU;
            let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
            // Never more than 3 flashes a second per sphere.
            if t > 0.0 && rate <= 3.0 && !reduced {
                let since = ((s.beat % p) + frac) / t;
                if since < 0.3 && s.beat >= p {
                    ctx.set_fill_style_str(&glow(0.5 * (1.0 - since / 0.3)));
                    circle(ctx, x, y, size * 2.6);
                    ctx.fill();
                }
            }
            ctx.set_fill_style_str(sphere.color);
            ctx.set_stroke_style_str(c::BRASS_HI);
            ctx.set_line_width(dpr);
            circle(ctx, x, y, size);
            ctx.fill();
            ctx.stroke();
            ctx.set_fill_style_str(c::TEXT);
            ctx.set_font(&format!(
                "{}px {FONT_GLYPH}",
                brass_engine::decimal::js_number_to_string(11.0 * dpr)
            ));
            ctx.set_text_align("center");
            ctx.set_text_baseline("middle");
            let _ = ctx.fill_text(
                sphere.glyph,
                x + size * 2.1 * (a + 0.6).cos(),
                y + size * 2.1 * (a + 0.6).sin(),
            );
        }
        self.layout = Some(Layout {
            cx,
            cy,
            r: r_big,
            radii,
            order,
        });

        // Comet.
        if comets_on(s) && s.comet_at >= 0.0 {
            let wsec = comet_window_sec(s);
            let lead = 4.0;
            let into = s.clock - (s.comet_at - lead);
            let span = wsec + lead * 2.0;
            if into > 0.0 && into < span {
                let u = into / span;
                let hx = cx + r_big * (1.25 - 2.5 * u);
                let hy = cy - r_big * (1.05 + 0.25 * (u * PI).sin());
                let tx = hx + r_big * 0.35;
                let ty = hy - r_big * 0.06;
                let tail = ctx.create_linear_gradient(hx, hy, tx, ty);
                let _ = tail.add_color_stop(0.0, "rgba(255,241,194,0.9)");
                let _ = tail.add_color_stop(1.0, "rgba(255,241,194,0)");
                ctx.set_stroke_style_canvas_gradient(&tail);
                ctx.set_line_width(2.5 * dpr);
                ctx.begin_path();
                ctx.move_to(hx, hy);
                ctx.line_to(tx, ty);
                ctx.stroke();
                ctx.set_fill_style_str(c::LIGHT);
                circle(ctx, hx, hy, 3.0 * dpr);
                ctx.fill();
            }
        }
    }

    fn draw_sun(&self, cx: f64, cy: f64, r: f64, dpr: f64, tint: &str) {
        let ctx = &self.ctx;
        ctx.set_fill_style_str(tint);
        circle(ctx, cx, cy, r * 0.06);
        ctx.fill();
        ctx.set_stroke_style_str(tint);
        ctx.set_line_width(dpr);
        for k in 0..16 {
            let a = (k as f64 / 16.0) * TAU;
            let r0 = r * 0.08;
            let r1 = r * if k % 2 == 1 { 0.11 } else { 0.14 };
            ctx.begin_path();
            ctx.move_to(cx + a.cos() * r0, cy + a.sin() * r0);
            ctx.line_to(cx + a.cos() * r1, cy + a.sin() * r1);
            ctx.stroke();
        }
    }

    /// Nearest star to a canvas point (CSS px), for tooltips.
    pub fn star_at(&self, s: &GameState, x: f64, y: f64) -> Option<usize> {
        let r = self.canvas.get_bounding_client_rect();
        nearest_star(s, r.width(), r.height(), x, y)
    }
}

/// The star within 8 px of (x, y) in a box of w×h CSS px, nearest first.
pub fn nearest_star(s: &GameState, w: f64, h: f64, x: f64, y: f64) -> Option<usize> {
    let mut best = None;
    let mut bd = 64.0;
    for (k, st) in s.stars.iter().enumerate() {
        let d = (st.x * w - x).powi(2) + (st.y * h - y).powi(2);
        if d < bd {
            bd = d;
            best = Some(k);
        }
    }
    best
}
