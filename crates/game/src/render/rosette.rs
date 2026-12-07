//! The figures resonances draw (src/render/rosette.ts).

use crate::format::js_to_fixed;
use brass_engine::math::lcm_safe;
use std::f64::consts::PI;
use std::fmt::Write;

/// Periods, orbit radii and resonant pairs (indices into both) of one tuning.
pub struct RosetteSpec<'a> {
    pub periods: &'a [f64],
    pub radii: &'a [f64],
    pub pairs: Vec<(usize, usize)>,
}

/// Sphere order by period (stable, ascending) and each sphere's orbit radius for an orrery of radius `r`.
pub fn orbit_layout(periods: &[f64], r: f64) -> (Vec<usize>, Vec<f64>) {
    let n = periods.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| periods[a].total_cmp(&periods[b]));
    let mut radii = vec![0.0; n];
    for (k, &i) in order.iter().enumerate() {
        radii[i] = r * (0.26 + (0.72 * (k as f64 + 0.5)) / n as f64);
    }
    (order, radii)
}

/// The segments of the "planetary dance" for one pair: (x0, y0, x1, y1) at evenly spaced moments
/// over the pair's shared cycle. Empty when the cycle is too long to draw.
pub fn pair_segments(pi: f64, pj: f64, ri: f64, rj: f64, cx: f64, cy: f64) -> Vec<[f64; 4]> {
    let l = lcm_safe(pi, pj);
    if l == f64::INFINITY || l > 1e6 {
        return Vec::new();
    }
    let k_max = l.min(720.0);
    let mut out = Vec::with_capacity(k_max as usize);
    let mut k = 0.0;
    while k < k_max {
        let t = (k * l) / k_max;
        let ai = -PI / 2.0 + (2.0 * PI * t) / pi;
        let aj = -PI / 2.0 + (2.0 * PI * t) / pj;
        out.push([
            cx + ri * ai.cos(),
            cy + ri * ai.sin(),
            cx + rj * aj.cos(),
            cy + rj * aj.sin(),
        ]);
        k += 1.0;
    }
    out
}

/// The "planetary dance": for each resonant pair, lines drawn between the two spheres at evenly
/// spaced moments over one shared cycle. Each tuning draws its own figure.
#[allow(clippy::too_many_arguments)]
pub fn draw_rosette(
    ctx: &web_sys::CanvasRenderingContext2d,
    cx: f64,
    cy: f64,
    spec: &RosetteSpec,
    color: &str,
    alpha: f64,
    line_width: f64,
) {
    ctx.save();
    ctx.set_stroke_style_str(color);
    ctx.set_line_width(line_width);
    ctx.set_global_alpha(alpha);
    for &(i, j) in &spec.pairs {
        let segs = pair_segments(
            spec.periods[i],
            spec.periods[j],
            spec.radii[i],
            spec.radii[j],
            cx,
            cy,
        );
        if segs.is_empty() {
            continue;
        }
        ctx.begin_path();
        for [x0, y0, x1, y1] in segs {
            ctx.move_to(x0, y0);
            ctx.line_to(x1, y1);
        }
        ctx.stroke();
    }
    ctx.restore();
}

/// A small SVG path of the figure a single ratio a:b makes, for the Codex.
pub fn ratio_path(a: f64, b: f64, size: f64) -> String {
    let (r1, r2, c) = (size * 0.46, size * 0.24, size / 2.0);
    let l = a * b;
    let k_max = (l * 6.0).min(96.0);
    let mut d = String::new();
    let mut k = 0.0;
    while k < k_max {
        let t = (k * l) / k_max;
        let a1 = -PI / 2.0 + (2.0 * PI * t) / b;
        let a2 = -PI / 2.0 + (2.0 * PI * t) / a;
        let _ = write!(
            d,
            "M{} {}L{} {}",
            js_to_fixed(c + r1 * a1.cos(), 1),
            js_to_fixed(c + r1 * a1.sin(), 1),
            js_to_fixed(c + r2 * a2.cos(), 1),
            js_to_fixed(c + r2 * a2.sin(), 1)
        );
        k += 1.0;
    }
    d
}
