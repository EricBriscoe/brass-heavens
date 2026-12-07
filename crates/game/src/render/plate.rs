//! Engrave the current tuning of a Hall as a printable plate (src/render/plate.ts).

use super::orrery::context_2d;
use super::rosette::{RosetteSpec, draw_rosette, orbit_layout};
use super::theme::{FONT_DISPLAY, c};
use brass_engine::content::halls::HALLS;
use brass_engine::decimal::js_number_to_string;
use brass_engine::live::live;
use brass_engine::resonance::res_by_key;
use brass_engine::state::GameState;
use std::f64::consts::PI;
use wasm_bindgen::JsCast;
use web_sys::HtmlCanvasElement;

/// The line of resonance names under the plate: the first eight, then how many more.
pub fn plate_names(keys: &[&str]) -> String {
    let names: Vec<String> = keys
        .iter()
        .map(|k| res_by_key(k).map_or_else(|| k.to_string(), |r| r.name.clone()))
        .collect();
    let mut out = names.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > 8 {
        out.push_str(&format!(", and {} more", names.len() - 8));
    }
    out
}

/// Draws the plate on a fresh 1600×1600 canvas (turn it into a PNG with `toBlob`).
pub fn engrave_plate(s: &GameState, hall: usize) -> Option<HtmlCanvasElement> {
    let size = 1600.0;
    let cv = crate::browser::document()
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?;
    cv.set_width(size as u32);
    cv.set_height(size as u32);
    let ctx = context_2d(&cv)?;
    ctx.set_fill_style_str(c::PAPER);
    ctx.fill_rect(0.0, 0.0, size, size);
    ctx.set_stroke_style_str(c::INK);
    ctx.set_line_width(3.0);
    ctx.stroke_rect(40.0, 40.0, size - 80.0, size - 80.0);
    ctx.set_line_width(1.0);
    ctx.stroke_rect(52.0, 52.0, size - 104.0, size - 104.0);
    let lv = live(s);
    let (cx, cy, r) = (size / 2.0, size / 2.0 - 30.0, size * 0.36);
    if let Some(hl) = lv.halls.iter().find(|x| x.hall == hall) {
        let cmp = &hl.c;
        let (order, radii) = orbit_layout(&cmp.periods, r);
        let spec = RosetteSpec {
            periods: &cmp.periods,
            radii: &radii,
            pairs: cmp.pairs.iter().map(|p| (p.i, p.j)).collect(),
        };
        draw_rosette(&ctx, cx, cy, &spec, c::INK, 0.18, 1.1);
        ctx.set_global_alpha(0.7);
        for &rr in &radii {
            ctx.begin_path();
            let _ = ctx.arc(cx, cy, rr, 0.0, PI * 2.0);
            ctx.stroke();
        }
        ctx.set_global_alpha(1.0);
        ctx.set_fill_style_str(c::INK);
        ctx.set_text_align("center");
        ctx.set_font(&format!("64px {FONT_DISPLAY}"));
        let _ = ctx.fill_text(
            &format!(
                "Night {}, {}",
                js_number_to_string(s.night),
                HALLS[hall].name
            ),
            size / 2.0,
            size - 210.0,
        );
        ctx.set_font(&format!("38px {FONT_DISPLAY}"));
        let sorted: Vec<String> = order
            .iter()
            .map(|&i| js_number_to_string(cmp.periods[i]))
            .collect();
        let _ = ctx.fill_text(
            &format!("Periods {}", sorted.join(", ")),
            size / 2.0,
            size - 150.0,
        );
        ctx.set_font(&format!("italic 30px {FONT_DISPLAY}"));
        let _ = ctx.fill_text(&plate_names(&cmp.full_res_keys), size / 2.0, size - 100.0);
    }
    Some(cv)
}
