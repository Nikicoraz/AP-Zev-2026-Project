use geometry::{Cell, DefaultMap, Direction, Map, Terrain, visible};
use islandtrait::island::{Island, MoorResponse};
use shared::{IslandId, Params, ShipId};
use std::collections::{BTreeMap, BTreeSet};
use views::Rejection;

pub fn validate_move(
    ship: ShipId,
    ship_positions: &BTreeMap<ShipId, Cell>,
    to: Cell,
    map: &DefaultMap,
    wind_dir: Direction,
) -> Result<(), Rejection> {
    const ALL_DIRECTIONS: [Direction; 6] = [
        Direction::West,
        Direction::NorthWest,
        Direction::NorthEast,
        Direction::East,
        Direction::SouthEast,
        Direction::SouthWest,
    ];

    // If the position of the ship is unavailable, nothing can be done
    let Some(from) = ship_positions.get(&ship) else {
        panic!("Move Action for a non-existing");
    };

    // Check whether the target cell is a neighbour of the current ship's position
    if !from.neighbours().contains(&to) {
        return Err(Rejection::NotANeighbour);
    }

    // Check whether the target lies inside the archipelago bounds
    if !map.contains(to) {
        return Err(Rejection::OutsideArchipelago);
    }

    // Check whether the target cell is water (that is Clear or Rock)
    if !map.water_cells().any(|cell| cell == to) {
        return Err(Rejection::CellIsLand);
    }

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
        if let Some(pos) = ship_positions.get(key)
            && *pos == to
        {
            return Err(Rejection::CellOccupied);
        }
    }

    Ok(())
}

pub fn validate_moor(
    ship: ShipId,
    ship_positions: &BTreeMap<ShipId, Cell>,
    island: IslandId,
    map: &DefaultMap,
    islands: &BTreeMap<IslandId, Box<dyn Island>>,
) -> Result<(), Rejection> {
    // If the position of the ship is unavailable, nothing can be done
    let Some(ship_position) = ship_positions.get(&ship) else {
        panic!("Move Action for a non-existing ship");
    };

    // Check if the ship is adjacent to an island cell having the same IslandId.
    let is_adjacent_to_target_island =
        ship_position
            .neighbours()
            .iter()
            .any(|neighbour| match map.terrain(*neighbour) {
                Some(Terrain::Island(island_id)) => island_id == island,
                _ => false,
            });

    if !is_adjacent_to_target_island {
        // ISSUE: Missing Rejection variant for this scenario or if it's not, then it is not clear which one to use.
        return Err(Rejection::NotANeighbour);
    }

    // Check the island's answer to the moor request.
    if let Some(target_island) = islands.get(&island) {
        match target_island.can_moor(ship) {
            MoorResponse::Accepted => Ok(()),
            MoorResponse::Refused => Err(Rejection::IslandRefused),
            MoorResponse::NoBerth => Err(Rejection::NoBerth),
            _ => {
                panic!("Invalid moor response from island");
            }
        }
    } else {
        panic!("IslandId {island:?} is in the archipelago, but not in the chart");
    }
}

pub fn validate_ask_clue(ship: ShipId, islands: &BTreeMap<IslandId, Box<dyn Island>>) -> Result<(), Rejection> {
    if islands.iter().any(|(_, island)| island.is_moored(ship)) {
        Ok(())
    } else {
        Err(Rejection::NotMoored)
    }
}

pub fn validate_propose_alliance(
    ship: ShipId,
    alliances: &BTreeMap<ShipId, ShipId>,
    to: ShipId,
    sunken_ships: &BTreeSet<ShipId>,
) -> Result<(), Rejection> {
    if let Some(ally) = alliances.get(&ship) {
        return Err(Rejection::AlreadyAllied { with: *ally });
    }

    if sunken_ships.contains(&to) {
        return Err(Rejection::TargetHasSunk);
    }

    Ok(())
}

pub fn validate_accept_alliance(
    ship: ShipId,
    alliances: &BTreeMap<ShipId, ShipId>,
    proposals: &BTreeMap<ShipId, ShipId>,
    proposer: ShipId,
) -> Result<(), Rejection> {
    if let Some(ally) = alliances.get(&ship) {
        return Err(Rejection::AlreadyAllied { with: *ally });
    }

    if let Some(target) = proposals.get(&proposer)
        && *target == ship
    {
        return Ok(());
    }

    Err(Rejection::NoSuchProposal)
}

pub fn validate_break_alliance(ship: ShipId, alliances: &BTreeMap<ShipId, ShipId>) -> Result<(), Rejection> {
    if alliances.get(&ship).is_some() {
        Ok(())
    } else {
        Err(Rejection::NotAllied)
    }
}

pub fn validate_bombard(
    ship: ShipId,
    ship_positions: &BTreeMap<ShipId, Cell>,
    target: ShipId,
    sunken_ships: &BTreeSet<ShipId>,
    map: &DefaultMap,
    params: &Params,
) -> Result<(), Rejection> {
    if sunken_ships.contains(&target) {
        return Err(Rejection::TargetHasSunk);
    }

    let Some(&shooter_cell) = ship_positions.get(&ship) else {
        panic!("Bombard Action with a non-existing shooter ship");
    };

    let Some(&target_cell) = ship_positions.get(&target) else {
        panic!("Bombard Action with a non-existing target ship");
    };

    if !visible(map, shooter_cell, target_cell, params.vision_range) {
        return Err(Rejection::NotVisible);
    }

    if shooter_cell.distance(target_cell) > params.bombard_range {
        return Err(Rejection::OutOfRange);
    }

    Ok(())
}
