use macroquad::prelude::{Color, clear_background};
const BG: Color = Color::new(0.94, 0.78, 0.47, 1.0);

pub fn clear() {
    clear_background(BG);
}
