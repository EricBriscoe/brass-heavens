//! Draws a game state's orrery on the replay canvas, with the game's own renderer.

use brass_engine::state::GameState;
use brass_game::render::orrery::OrreryRenderer;

#[derive(Default)]
pub struct Stage {
    r: Option<OrreryRenderer>,
}

impl Stage {
    pub fn draw(
        &mut self,
        canvas: &web_sys::HtmlCanvasElement,
        s: &GameState,
        hall: usize,
        now: f64,
        reduced: bool,
    ) {
        if self.r.is_none() {
            self.r = OrreryRenderer::new(canvas.clone());
        }
        if let Some(r) = &mut self.r {
            r.draw(s, hall, now, reduced);
        }
    }
}
