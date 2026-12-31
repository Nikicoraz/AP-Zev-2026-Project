use geometry::{Cell, DefaultMap, Direction, Map, Terrain};
use macroquad::prelude::{BLACK, Color, draw_line};

use super::Frame;

const DIRECTIONS: [Direction; 6] = [
    Direction::East,
    Direction::NorthEast,
    Direction::NorthWest,
    Direction::West,
    Direction::SouthWest,
    Direction::SouthEast,
];

const SEA_EDGE: Color = Color::new(0.35, 0.2, 0.05, 1.0);

struct Edge {
    cell: Cell,
    side: usize,
}

pub struct Coastlines {
    land: Vec<Edge>,
    sea_edge: Vec<Edge>,
}

impl Coastlines {
    /// The terrain never changes, so this runs once at start-up.
    pub fn new(map: &DefaultMap) -> Self {
        let origin = Cell { q: 0, r: 0 };
        let is_land = |c: Cell| matches!(map.terrain(c), Some(Terrain::Island(_) | Terrain::Cliff));

        let mut land = Vec::new();
        for cell in origin.disc(map.radius()).filter(|&c| is_land(c)) {
            for (side, d) in DIRECTIONS.iter().enumerate() {
                if !is_land(cell.neighbour(*d)) {
                    land.push(Edge { cell, side });
                }
            }
        }

        let mut sea_edge = Vec::new();
        for cell in origin.ring(map.radius()) {
            for (side, d) in DIRECTIONS.iter().enumerate() {
                if !map.contains(cell.neighbour(*d)) {
                    sea_edge.push(Edge { cell, side });
                }
            }
        }
        Self { land, sea_edge }
    }

    pub fn draw(&self, frame: &Frame<'_>) {
        let thin = (frame.layout.size * 0.12).clamp(1.0, 4.0);
        for edge in &self.land {
            draw_edge(frame, edge, thin, BLACK);
        }
        for edge in &self.sea_edge {
            draw_edge(frame, edge, thin * 1.5, SEA_EDGE);
        }
    }
}

fn draw_edge(frame: &Frame<'_>, edge: &Edge, thickness: f32, color: Color) {
    let at = frame.layout.cell_to_pixel(edge.cell);
    let margin = frame.layout.size * 2.0;
    if at.x < -margin || at.y < -margin || at.x > frame.screen.x + margin || at.y > frame.screen.y + margin {
        return;
    }
    let (a, b) = frame.layout.edge(at, edge.side);
    draw_line(a.x, a.y, b.x, b.y, thickness, color);
}
