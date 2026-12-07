//! Small derived values the panels share (src/app/ui.ts).
// `!(x > 0.0)` is deliberate: it is also true for NaN, as in the TypeScript.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::format::fmt_time;
use brass_engine::decimal::Decimal;
use brass_engine::derived::tempo;
use brass_engine::live::live;
use brass_engine::math::log_add;
use brass_engine::state::{GameState, ReducedMotion};
use brass_engine::tuning::avg_per_beat;

/// Average Lumen per second (log10) from every Hall's live tuning.
pub fn rate_log(s: &GameState) -> f64 {
    let t = tempo(s);
    if !(t > 0.0) {
        return f64::NEG_INFINITY;
    }
    let mut r = f64::NEG_INFINITY;
    for h in &live(s).halls {
        r = log_add(r, avg_per_beat(&h.c));
    }
    if s.vigil.as_deref() == Some("comet") {
        return f64::NEG_INFINITY;
    }
    r + brass_engine::jsmath::log10(t)
}

/// "in 1:32" until a cost is affordable, or "" if affordable or unknown.
pub fn eta(s: &GameState, cost: Decimal, r_log: f64) -> String {
    if s.lumen.gte(cost) || r_log == f64::NEG_INFINITY {
        return String::new();
    }
    let need = cost - s.lumen;
    let sec = need.log10() - r_log;
    let t = brass_engine::decimal::js_pow(10.0, sec);
    if t > 365.0 * 86400.0 {
        "a long way off".into()
    } else {
        format!("in {}", fmt_time(t))
    }
}

pub fn reduced_motion(s: &GameState) -> bool {
    match s.settings.reduced_motion {
        ReducedMotion::On => true,
        ReducedMotion::Off => false,
        ReducedMotion::System => crate::browser::media("(prefers-reduced-motion: reduce)"),
    }
}

pub fn seconds(beats: f64, t: f64) -> String {
    if !(t > 0.0) {
        return String::new();
    }
    fmt_time(beats / t)
}

/// Text size and the reduced-motion class on the root element.
pub fn apply_settings_dom(s: &GameState) {
    let Some(root) = crate::browser::document().document_element() else {
        return;
    };
    if let Some(el) = wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&root) {
        let _ = el.style().set_property(
            "--scale",
            &brass_engine::decimal::js_number_to_string(s.settings.text_scale),
        );
    }
    let _ = root.class_list().toggle_with_force(
        "reduce-motion",
        s.settings.reduced_motion == ReducedMotion::On,
    );
}
