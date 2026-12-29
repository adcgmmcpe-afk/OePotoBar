//! The waiting animation: eight dots that light up in turn.

use super::{
    motion::mix,
    paint::{Bounds, Canvas},
    plate,
};
use ui_engine::engine::screen::PaintError;

const DOTS: usize = 8;
/// Seconds one turn takes.
const TURN: f64 = 1.0;

impl Canvas<'_> {
    /// Draws the animation at the menu clock's time, centred in `bounds`.
    pub(super) fn loading_sprite(&mut self, bounds: Bounds) -> Result<bool, PaintError> {
        let side = (bounds[2] - bounds[0]).min(bounds[3] - bounds[1]);
        let centre = [(bounds[0] + bounds[2]) * 0.5, (bounds[1] + bounds[3]) * 0.5];
        let head = (self.seconds.max(0.0) / TURN).fract() as f32;
        let half = side * 0.075;
        for dot in 0..DOTS {
            let turn = dot as f32 / DOTS as f32;
            let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
            let at = [centre[0] + cos * side * 0.36, centre[1] + sin * side * 0.36];
            // Stepped, so the cached shapes are few.
            let age = ((head - turn).rem_euclid(1.0) * DOTS as f32).floor() / DOTS as f32;
            let faint = [255, 255, 255, 36];
            self.rounded(
                [at[0] - half, at[1] - half, at[0] + half, at[1] + half],
                half,
                mix(plate::BLUE, faint, age),
                [0; 4],
                1.0,
            )?;
        }
        Ok(true)
    }
}
