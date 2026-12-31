use super::camera::Camera;
use super::layers::water::Water;

use super::layers::{self, Frame, coastlines::Coastlines};
use crate::cartographer::application::{AppState, World};
use geometry::Map;
use macroquad::prelude::{
    KeyCode, MouseButton, Vec2, is_key_pressed, is_mouse_button_down, mouse_position, mouse_wheel, screen_height,
    screen_width, vec2,
};

pub struct Renderer {
    camera: Camera,
    coastlines: Coastlines,
    water: Option<Water>,
    last_mouse: Option<Vec2>,
}

fn screen_size() -> Vec2 {
    vec2(screen_width(), screen_height())
}

impl Renderer {
    pub fn new(world: &World) -> Self {
        Self {
            camera: Camera::fitted(world.map.radius(), screen_size()),
            coastlines: Coastlines::new(&world.map),
            water: Water::new(world.weather_seed, 1),
            last_mouse: None,
        }
    }

    pub fn update_camera(&mut self) {
        let screen = screen_size();
        let mouse = Vec2::from(mouse_position());

        let (_, wheel) = mouse_wheel();
        if wheel != 0.0 {
            let zoom = 1.2_f32;
            //println!("zoom: {}", wheel);
            self.camera.zoom_at(mouse, zoom.powf(wheel), screen);
        }

        if is_mouse_button_down(MouseButton::Left) {
            if let Some(last) = self.last_mouse {
                self.camera.pan(mouse - last);
            }
            self.last_mouse = Some(mouse);
        } else {
            self.last_mouse = None;
        }
    }

    pub fn draw(&mut self, state: &AppState) {
        let screen = screen_size();
        let map = &state.world.map;

        if is_key_pressed(KeyCode::Space) {
            self.camera = Camera::fitted(map.radius(), screen);
        }
        let layout = self.camera.layout(screen);

        layers::background::clear();

        let frame = Frame {
            layout,
            screen,
            map,
            grid: state.layers.grid,
        };

        if state.layers.terrain {
            if let Some(water) = &mut self.water {
                water.update(state.round());
                water.draw(&frame);
            }
            layers::terrain::draw(&frame, self.water.is_none());
        }
        if state.layers.coastlines {
            self.coastlines.draw(&frame);
        }

        // TODO
        // ships
        // inspector for ships (clues and such)
        // trajectories layer
    }
}
