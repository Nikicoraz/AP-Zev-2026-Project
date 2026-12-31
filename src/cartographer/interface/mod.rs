pub mod controls;

use crate::cartographer::application::{AppState, UiAction};
use conv::ApproxFrom;
use macroquad::prelude::{
    Color, KeyCode, Rect, Vec2, WHITE, draw_line, draw_rectangle, draw_text, draw_triangle, is_key_pressed,
    screen_width, vec2,
};

const PANEL_W: f32 = 260.0;
const PANEL_H: f32 = 210.0;
const MARGIN: f32 = 12.0;
const PANEL_BG: Color = Color::new(0.05, 0.10, 0.18, 0.80);

pub fn draw(state: &AppState) -> Vec<UiAction> {
    let mut actions = Vec::new();

    let x = screen_width() - PANEL_W - MARGIN;
    let y = MARGIN;
    draw_rectangle(x, y, PANEL_W, PANEL_H, PANEL_BG);

    let cap = state.world.params.round_cap;
    draw_text(
        format!("Round {} / {cap}", state.round()),
        x + 14.0,
        y + 30.0,
        26.0,
        WHITE,
    );

    let wind = state.wind();
    draw_text(
        format!("Wind blows towards {}", name(wind.offset())),
        x + 14.0,
        y + 58.0,
        20.0,
        WHITE,
    );
    draw_text(
        format!("Shut course: {}", name(opposite(wind.offset()))),
        x + 14.0,
        y + 80.0,
        18.0,
        WHITE,
    );
    draw_arrow(
        vec2(x + PANEL_W / 2.0, y + 118.0),
        screen_direction(wind.offset()),
        28.0,
    );

    let clicked = controls::button(
        Rect::new(x + 14.0, y + PANEL_H - 46.0, PANEL_W - 28.0, 34.0),
        "Next round (Space)",
    );
    if clicked || is_key_pressed(KeyCode::Space) {
        actions.push(UiAction::NextRound);
    }
    actions
}

fn opposite((dq, dr): (i32, i32)) -> (i32, i32) {
    (-dq, -dr)
}

fn screen_direction((dq, dr): (i32, i32)) -> Vec2 {
    let (q, r) = (f32::approx_from(dq).unwrap(), f32::approx_from(dr).unwrap());
    vec2(3.0_f32.sqrt() * (q + r / 2.0), 1.5 * r).normalize_or_zero()
}

fn name(offset: (i32, i32)) -> &'static str {
    match offset {
        (1, 0) => "East",
        (1, -1) => "North-east",
        (0, -1) => "North-west",
        (-1, 0) => "West",
        (-1, 1) => "South-west",
        (0, 1) => "South-east",
        _ => "?",
    }
}

fn draw_arrow(centre: Vec2, dir: Vec2, half: f32) {
    let tip = centre + dir * half;
    let tail = centre - dir * half;
    let side = vec2(-dir.y, dir.x);
    draw_line(tail.x, tail.y, tip.x, tip.y, 4.0, WHITE);
    draw_triangle(tip + dir * 10.0, tip + side * 8.0, tip - side * 8.0, WHITE);
}
