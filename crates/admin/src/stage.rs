//! Draws a game state's orrery on the replay canvas.

use brass_engine::state::GameState;

#[derive(Default)]
pub struct Stage {}

impl Stage {
    pub fn draw(
        &mut self,
        _canvas: &web_sys::HtmlCanvasElement,
        _s: &GameState,
        _hall: usize,
        _now: f64,
        _reduced: bool,
    ) {
    }
}
