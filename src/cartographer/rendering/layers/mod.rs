pub mod background;
pub mod coastlines;
pub mod terrain;
pub mod water;

use geometry::DefaultMap;
use macroquad::prelude::Vec2;

use super::geometry::Layout;

pub struct Frame<'a> {
    pub layout: Layout,
    pub screen: Vec2,
    pub map: &'a DefaultMap,
    pub grid: bool,
}
