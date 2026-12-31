use conv::ApproxFrom;
use macroquad::prelude::Vec2;

use super::geometry::{Layout, SQRT_3};

const MIN_SIZE: f32 = 1.0;
const MAX_SIZE: f32 = 200.0;

// Pan and zoom. 'offset' is where cell (0,0) sits relative to the screen center.
pub struct Camera {
    offset: Vec2,
    size: f32,
}
impl Camera {
    // Zoomed so that the sea fits the screen.
    pub fn fitted(radius: u32, screen: Vec2) -> Self {
        let rings = f32::approx_from(radius).unwrap() + 1.0;
        let by_width = screen.x / (SQRT_3 * (2.0 * rings + 1.0));
        let by_height = screen.y / (3.0 * rings + 2.0);
        Self {
            offset: Vec2::ZERO,
            size: (by_width.min(by_height)).clamp(MIN_SIZE, MAX_SIZE),
        }
    }

    pub fn layout(&self, screen: Vec2) -> Layout {
        Layout {
            origin: screen / 2.0 + self.offset,
            size: self.size,
        }
    }

    pub fn pan(&mut self, delta: Vec2) {
        self.offset += delta;
    }

    // Zoom keeping the point under the cursor fixed.
    pub fn zoom_at(&mut self, cursor: Vec2, factor: f32, screen: Vec2) {
        let new_size = (self.size * factor).clamp(MIN_SIZE, MAX_SIZE);
        let k = new_size / self.size;
        let origin = screen / 2.0 + self.offset;
        let new_origin = cursor - (cursor - origin) * k;
        self.offset = new_origin - screen / 2.0;
        self.size = new_size;
    }
}
