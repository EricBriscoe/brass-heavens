//! The figures resonances draw (src/render/rosette.ts).

use crate::format::js_to_fixed;
use std::f64::consts::PI;
use std::fmt::Write;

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
