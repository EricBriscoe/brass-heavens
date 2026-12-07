//! Canvas colors and fonts (src/render/theme.ts).

pub mod c {
    pub const NIGHT: &str = "#0e1628";
    pub const NIGHT2: &str = "#141f36";
    pub const BRASS: &str = "#c9a45c";
    pub const BRASS_HI: &str = "#e3c27e";
    pub const BRASS_DIM: &str = "rgba(201,164,92,0.32)";
    pub const LIGHT: &str = "#fff1c2";
    pub const VERDIGRIS: &str = "#6fae9c";
    pub const PAPER: &str = "#ebe1c8";
    pub const INK: &str = "#2b2318";
    pub const TEXT: &str = "#d9d0bb";
    pub const DIM: &str = "#8f8a7c";
}

pub const FONT_DISPLAY: &str = "'IM Fell English', Georgia, serif";
pub const FONT_UI: &str = "'Alegreya Sans', 'Segoe UI', system-ui, sans-serif";
pub const FONT_GLYPH: &str =
    "'Apple Symbols', 'Segoe UI Symbol', 'Noto Sans Symbols 2', 'Noto Sans Symbols', serif";

/// Sizes the canvas's backing store to its box at the screen's pixel ratio (at most 2).
pub fn fit_canvas(c: &web_sys::HtmlCanvasElement) -> (f64, f64, f64) {
    let dpr = web_sys::window().map_or(0.0, |w| w.device_pixel_ratio());
    let dpr = if dpr > 0.0 { dpr.min(2.0) } else { 1.0 };
    let r = c.get_bounding_client_rect();
    let w = brass_engine::decimal::js_round(r.width() * dpr).max(1.0);
    let h = brass_engine::decimal::js_round(r.height() * dpr).max(1.0);
    if c.width() as f64 != w || c.height() as f64 != h {
        c.set_width(w as u32);
        c.set_height(h as u32);
    }
    (w, h, dpr)
}
