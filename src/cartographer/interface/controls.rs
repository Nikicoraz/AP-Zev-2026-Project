use macroquad::prelude::{
    Color, MouseButton, Rect, Vec2, WHITE, draw_rectangle, draw_rectangle_lines, draw_text, is_mouse_button_pressed,
    measure_text, mouse_position,
};

const FONT_SIZE: u16 = 22;
const IDLE: Color = Color::new(0.12, 0.25, 0.40, 0.95);
const HOVER: Color = Color::new(0.20, 0.40, 0.60, 0.95);

// Draws the button and returns true on the frame it is clicked.
pub fn button(rect: Rect, label: &str) -> bool {
    let hovered = rect.contains(Vec2::from(mouse_position()));
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, if hovered { HOVER } else { IDLE });
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, WHITE);

    let text = measure_text(label, None, FONT_SIZE, 1.0);
    draw_text(
        label,
        rect.x + (rect.w - text.width) / 2.0,
        rect.y + f32::midpoint(rect.h, text.height),
        f32::from(FONT_SIZE),
        WHITE,
    );

    hovered && is_mouse_button_pressed(MouseButton::Left)
}
