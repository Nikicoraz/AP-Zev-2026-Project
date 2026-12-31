use super::Frame;
use crate::cartographer::rendering::geometry::Layout;
use conv::ApproxFrom;
use geometry::{Cell, Direction, Map};
use macroquad::prelude::{
    Material, MaterialParams, ShaderSource, UniformDesc, UniformType, Vec2, WHITE, draw_rectangle, get_frame_time,
    get_time, gl_use_default_material, gl_use_material, load_material,
};
use shared::{Round, Seed};
use wind::wind_at;

const SPEED: f32 = 1.0;
// TODO make this depend on the round delay time
const TRANSITION: f32 = 1.0;

pub struct Water {
    material: Material,
    weather_seed: Seed,
    from: Vec2,
    to: Vec2,
    progress: f32,
    fading: bool,
    travel: f32,
}
// OpenGL magic. DO NOT TOUCH
impl Water {
    // Returns None if the shader fails to compile.
    pub fn new(weather_seed: Seed, round: Round) -> Option<Self> {
        let material = match load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment: FRAGMENT,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("Origin", UniformType::Float2),
                    UniformDesc::new("Size", UniformType::Float1),
                    UniformDesc::new("Radius", UniformType::Float1),
                    UniformDesc::new("WindA", UniformType::Float2),
                    UniformDesc::new("WindB", UniformType::Float2),
                    UniformDesc::new("Blend", UniformType::Float1),
                    UniformDesc::new("Travel", UniformType::Float1),
                    UniformDesc::new("Time", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(material) => material,
            Err(error) => {
                println!("Water shader failed to compile: {error}");
                return None;
            }
        };

        let wind = wind_vector(wind_at(weather_seed, round));

        Some(Self {
            material,
            weather_seed,
            from: wind,
            to: wind,
            progress: 0.0,
            fading: false,
            travel: 0.0,
        })
    }

    fn blend(&self) -> f32 {
        if self.fading {
            let p = self.progress.clamp(0.0, 1.0);
            p * p * (3.0 - 2.0 * p)
        } else {
            0.0
        }
    }

    pub fn update(&mut self, round: Round) {
        let dt = get_frame_time();
        let target = wind_vector(wind_at(self.weather_seed, round));

        if (target - self.to).length_squared() > 1e-4 {
            if self.fading && self.progress >= 0.5 {
                self.from = self.to;
            }

            self.to = target;
            self.progress = 0.0;
            self.fading = true;
        }

        if self.fading {
            self.progress += dt / TRANSITION;

            if self.progress >= 1.0 {
                self.from = self.to;
                self.progress = 0.0;
                self.fading = false;
            }
        }

        self.travel += SPEED * dt;
    }

    pub fn draw(&self, frame: &Frame<'_>) {
        let m = &self.material;

        m.set_uniform("Origin", frame.layout.origin);
        m.set_uniform("Size", frame.layout.size);
        m.set_uniform("Radius", f32::approx_from(frame.map.radius()).unwrap());
        m.set_uniform("WindA", self.from);
        m.set_uniform("WindB", self.to);
        m.set_uniform("Blend", self.blend());
        m.set_uniform("Travel", self.travel);
        m.set_uniform("Time", f32::approx_from(get_time()).unwrap());

        gl_use_material(m);
        draw_rectangle(0.0, 0.0, frame.screen.x, frame.screen.y, WHITE);
        gl_use_default_material();
    }
}

fn wind_vector(d: Direction) -> Vec2 {
    let unit = Layout {
        origin: Vec2::ZERO,
        size: 1.0,
    };
    let (dq, dr) = d.offset();
    (unit.cell_to_pixel(Cell { q: dq, r: dr }) - unit.cell_to_pixel(Cell { q: 0, r: 0 })).normalize_or_zero()
}

const VERTEX: &str = include_str!("shaders/water.vert");
const FRAGMENT: &str = include_str!("shaders/water.frag");
