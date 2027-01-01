mod scored_cell;

use crate::routing::scored_cell::ScoredCell;
use geometry::{Cell, Map};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

fn heuristic(from: Cell, to: Cell) -> usize {
    from.distance(to) as usize
}

fn calculate_return_vec(cell: ScoredCell) -> Vec<Cell> {
    let mut ret = VecDeque::new();
    ret.push_front(cell.inner);

    let mut cell = Box::new(cell);

    while let Some(prev) = cell.from {
        ret.push_front(prev.inner);
        cell = prev;
    }

    ret.into()
}

/// Find the shortest path from a [`Cell`] to another using A*.
///
/// The path only considers [`Terrain::Clear`] cells
///
/// ### Returns
/// If a path is found returns a [`Vec<Cell>`], otherwise an [`Err`]
pub(crate) fn pathfind(from: Cell, to: Cell, map: &impl Map) -> Result<Vec<Cell>, ()> {
    // Reverse to make the binary heap a min heap
    let mut priority_queue: BinaryHeap<Reverse<ScoredCell>> = BinaryHeap::new();

    // The g_score is the distance from the start cell
    let mut g_score = BTreeMap::new();

    priority_queue.push(Reverse(ScoredCell {
        inner: from,
        value: heuristic(from, to),
        from: None,
    }));
    g_score.insert(from, 0);

    while let Some(Reverse(current)) = priority_queue.pop() {
        if current.inner == to {
            return Ok(calculate_return_vec(current));
        }

        for neighbor in current.inner.neighbours() {
            if map.is_water(neighbor) {
                // Check if we haven't visited the node yet, like Dijkstra
                let temp_g_score = g_score.get(&current.inner).unwrap_or(&0) + 1;
                if g_score.get(&neighbor).is_none_or(|score| temp_g_score < *score) {
                    g_score.insert(neighbor, temp_g_score);
                    priority_queue.push(Reverse(ScoredCell {
                        inner: neighbor,
                        value: temp_g_score + heuristic(neighbor, to),
                        from: Some(Box::new(current.clone())),
                    }));
                }
            }
        }
    }

    // Did not find a path
    Err(())
}

#[cfg(test)]
mod tests {
    use crate::routing::pathfind;
    use geometry::{Cell, DefaultMap, Terrain};

    #[test]
    fn straight_line_test() {
        let map = DefaultMap::try_new(5, Cell { q: 0, r: 0 }.disc(5).map(|x| (x, Terrain::Clear))).unwrap();

        assert_eq!(
            pathfind(Cell { q: 0, r: 0 }, Cell { q: 3, r: 1 }, &map),
            Ok(vec![
                Cell { q: 0, r: 0 },
                Cell { q: 1, r: 0 },
                Cell { q: 2, r: 0 },
                Cell { q: 3, r: 0 },
                Cell { q: 3, r: 1 }
            ])
        );
    }

    #[test]
    fn cell_out_of_map() {
        let map = DefaultMap::try_new(5, Cell { q: 0, r: 0 }.disc(5).map(|x| (x, Terrain::Clear))).unwrap();

        assert_eq!(pathfind(Cell { q: 100, r: 20 }, Cell { q: 0, r: 0 }, &map), Err(()));
    }

    #[test]
    fn avoid_obstacle_test() {
        // Create a test map and make a wall on the r=2 coordinate, except for one hole
        let map = DefaultMap::try_new(
            5,
            Cell { q: 0, r: 0 }.disc(5).map(|x| {
                (
                    x,
                    if x.r == 2 && x.q != 0 {
                        Terrain::Cliff
                    } else {
                        Terrain::Clear
                    },
                )
            }),
        )
        .unwrap();

        assert_eq!(
            pathfind(Cell { q: -3, r: 3 }, Cell { q: 2, r: 1 }, &map),
            Ok(vec![
                Cell { q: -3, r: 3 },
                Cell { q: -2, r: 3 },
                Cell { q: -1, r: 3 },
                Cell { q: 0, r: 2 },
                Cell { q: 1, r: 1 },
                Cell { q: 2, r: 1 }
            ])
        );
    }
}
