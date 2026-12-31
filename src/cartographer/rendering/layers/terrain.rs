use geometry::{Cell, Map, Terrain};
use macroquad::prelude::{BLANK, Color, draw_hexagon};

use super::Frame;

const FLAT_WATER: Color = Color::new(0.16, 0.42, 0.68, 1.0);
const ROCK: Color = Color::new(0.10, 0.10, 0.12, 1.0);
const ISLAND: Color = Color::new(0.93, 0.80, 0.25, 1.0);
const CLIFF: Color = Color::new(0.50, 0.50, 0.52, 1.0);
const GRID: Color = Color::new(0.0, 0.0, 0.0, 0.25);

pub fn draw(frame: &Frame<'_>, flat_water: bool) {
    let size = frame.layout.size;

    let center = Cell { q: 0, r: 0 };
    for cell in center.disc(frame.map.radius()) {
        let Some(terrain) = frame.map.terrain(cell) else {
            continue;
        };
        let at = frame.layout.cell_to_pixel(cell);

        match terrain {
            Terrain::Clear | Terrain::Rock => {
                if flat_water {
                    draw_hexagon(at.x, at.y, size, 0.0, true, BLANK, FLAT_WATER);
                }
                if frame.grid {
                    draw_hexagon(at.x, at.y, size, 1.0, true, GRID, BLANK);
                }
                if terrain == Terrain::Rock {
                    draw_hexagon(at.x, at.y, size * 0.55, 0.0, true, BLANK, ROCK);
                }
            }
            Terrain::Island(_) => draw_hexagon(at.x, at.y, size, 0.0, true, BLANK, ISLAND),
            Terrain::Cliff => draw_hexagon(at.x, at.y, size, 0.0, true, BLANK, CLIFF),
        }
    }
}
