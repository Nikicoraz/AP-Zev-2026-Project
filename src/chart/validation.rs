use geometry::{Cell, DefaultMap, Direction, Map};
use shared::ShipId;
use std::collections::BTreeMap;
use views::Rejection;

pub fn validate_move(
    ship: ShipId,
    ship_positions: &BTreeMap<ShipId, Cell>,
    to: Cell,
    map: &DefaultMap,
    wind_dir: Direction,
) -> Result<(), Rejection> {
    // If the position of the ship is unavailable, nothing can be done
    let from = match ship_positions.get(&ship) {
        Some(cell) => cell,
        None => {
            panic!("Move Action for a non-existing or sunken ship");
        }
    };

    // Check whether the target cell is a neighbour of the current ship's position
    if !from.neighbours().contains(&to) {
        return Err(Rejection::NotANeighbour);
    }

    // Check whether the target cell is water (that is Clear or Rock)
    // the cells iterated over by the result of water_cells are guaranteed to lie inside the map, so
    // there is no need for a second check of the bounds
    if !map.water_cells().any(|cell| cell == to) {
        return Err(Rejection::CellIsLand);
    }

    const ALL_DIRECTIONS: [Direction; 6] = [
        Direction::West,
        Direction::NorthWest,
        Direction::NorthEast,
        Direction::East,
        Direction::SouthEast,
        Direction::SouthWest,
    ];

    // Check whether the course is directly into the wind
    let delta = (to.q - from.q, to.r - from.r);
    let relative_direction = ALL_DIRECTIONS.into_iter().find(|dir| dir.offset() == delta);
    match relative_direction {
        Some(rel_dir) => {
            if rel_dir.relative_angle(wind_dir) == 3 {
                return Err(Rejection::AgainstTheWind);
            }
        }
        None => {
            // This should never happen as the two cells are surely neighbours once the program reaches this code
            panic!("Source cell and target cell do not lie on a cardinal direction");
        }
    }

    // Check if the target Cell is occupied by any other ship
    for key in ship_positions.keys() {
        match ship_positions.get(key) {
            Some(pos) => {
                if *pos == to {
                    return Err(Rejection::CellOccupied);
                }
            }
            None => {}
        }
    }

    Ok(())
}
