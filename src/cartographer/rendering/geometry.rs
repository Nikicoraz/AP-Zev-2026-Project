use conv::ApproxFrom;
use geometry::Cell;
use macroquad::prelude::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_3, FRAC_PI_6};

pub const SQRT_3: f32 = 1.732_050_8;

#[derive(Clone, Copy)]
pub struct Layout {
    pub origin: Vec2,
    pub size: f32,
}

impl Layout {
    // pub fn half_width(self) -> f32 {
    //     SQRT_3 / 2.0 * self.size
    // }

    pub fn cell_to_pixel(self, cell: Cell) -> Vec2 {
        let (q, r) = (f32::approx_from(cell.q).unwrap(), f32::approx_from(cell.r).unwrap());
        self.origin + vec2(SQRT_3 * self.size * (q + r / 2.0), 1.5 * self.size * r)
    }

    // pub fn pixel_to_cell(self, point: Vec2) -> Cell {
    //     let p = (point - self.origin) / self.size;
    //     let qf = SQRT_3 / 3.0 * p.x - p.y / 3.0;
    //     let rf = 2.0 / 3.0 * p.y;
    //     let sf = -qf - rf;
    //
    //     let (mut q, mut r, s) = (qf.round(), rf.round(), sf.round());
    //     let (dq, dr, ds) = ((q - qf).abs(), (r - rf).abs(), (s - sf).abs());
    //     if dq > dr && dq > ds {
    //         q = -r - s;
    //     } else if dr > ds {
    //         r = -q - s;
    //     }
    //
    //     Cell {
    //         q: q.approx_as::<i32>().unwrap(),
    //         r: r.approx_as::<i32>().unwrap(),
    //     }
    // }

    // The two corners of the edge shared with the neighbor in direction side
    pub fn edge(self, centre: Vec2, side: usize) -> (Vec2, Vec2) {
        let angle = -f32::approx_from(side).unwrap() * FRAC_PI_3;
        (
            centre + Vec2::from_angle(angle - FRAC_PI_6) * self.size,
            centre + Vec2::from_angle(angle + FRAC_PI_6) * self.size,
        )
    }
}
