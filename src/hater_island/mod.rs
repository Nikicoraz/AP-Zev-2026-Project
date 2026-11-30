//! A hater island.
//!
//! This island hates two random ships chosen during initialization for no apparent reason.
//! To balance this out, the island also picks a ship that it will favor.
//!
//! ### Contributors
//! @Nikicoraz

use clues::Clue;
use islandtrait::island::{Island, IslandInit, IslandResponse, MoorResponse, RepairHullResponse};
use rand::prelude::SliceRandom;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use shared::{Params, Round, ShipId};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};

const HATED_SHIPS: usize = 2;
const BERTH_NUMBER: usize = 3;

/// A struct that changes depending on if the ship is loved, hated or neutral
struct IslandParams {
    pub clue_wait: u32,
    pub repair_delay: u32,
    // pub ask_delay: u32,
    pub requests_for_full_clue: u32,
    pub hull_points_on_repair: u32,
}

// The three instantiations of the params
impl IslandParams {
    /// Neutral ship
    fn default() -> IslandParams {
        IslandParams {
            clue_wait: 2,
            repair_delay: 4,
            // ask_delay: 5,
            requests_for_full_clue: 5,
            hull_points_on_repair: 3,
        }
    }

    /// Hated ship
    fn hated() -> IslandParams {
        let mut init = Self::default();
        init.repair_delay *= 2;
        // init.ask_delay *= 2;
        init.clue_wait *= 2;
        init.requests_for_full_clue *= 2;
        init.hull_points_on_repair = 2;

        init
    }

    /// Loved ship
    fn loved() -> IslandParams {
        IslandParams {
            clue_wait: 0,
            repair_delay: 0,
            // ask_delay: 0,
            requests_for_full_clue: 0,
            hull_points_on_repair: 3,
        }
    }
}

/// A struct to keep track of all the waiting of a Ship
#[derive(Default)]
struct Waiting {
    pub clue: u32,
    pub repair: u32,
    // pub ask: u32,
}

/// The Hater island
///
/// The ships that get designated as hated have a chance to be rejected for all actions, while
/// the loved ship always succeeds
///
/// Creation of the island is managed by [`Island::new()`] of the [`Island`] trait
pub struct HaterIsland {
    current_round: Round,
    clue: Clue,
    params: Params,
    history: BTreeMap<ShipId, Vec<Round>>, // This is to match the signature of the ask_history function
    currently_moored: Vec<ShipId>,
    clues_given: BTreeMap<ShipId, u32>,
    wait_queues: BTreeMap<ShipId, Waiting>, // u32 to match the remaining_wait function signature
    hated: HashSet<ShipId>,
    loved: HashSet<ShipId>,
    rng: RefCell<StdRng>,
}

impl HaterIsland {
    // A helper function to log when a ship moors
    fn log_ship_mooring(&mut self, ship_id: ShipId) {
        match self.history.get_mut(&ship_id) {
            Some(registry) => {
                registry.push(self.current_round);
            }
            None => {
                self.history.insert(ship_id, vec![self.current_round]);
            }
        }
    }

    // Get the island parameters by identifying the ship type
    fn get_island_params(&self, ship_id: ShipId) -> IslandParams {
        if self.hated.contains(&ship_id) {
            IslandParams::hated()
        } else if self.loved.contains(&ship_id) {
            IslandParams::loved()
        } else {
            IslandParams::default()
        }
    }

    // Gets the wait ship of a queue or creates it if it doesn't exist
    fn get_ship_wait_queue(&mut self, ship_id: ShipId) -> &mut Waiting {
        self.wait_queues.entry(ship_id).or_default()
    }
}

impl Island for HaterIsland {
    fn new(init: IslandInit) -> Self
    where
        Self: Sized,
    {
        let mut rng = StdRng::seed_from_u64(init.seed);

        let mut hated = HashSet::new();
        let mut loved = HashSet::new();

        // Copied by the `Copy` trait
        let mut samples: [ShipId; 6] = ShipId::ALL;

        // Shuffle the `ShipId`s and pick the first `HATED_SHIPS` as hated ships and the following as the loved one
        samples.shuffle(&mut rng);

        let mut i = 0;
        while hated.len() < HATED_SHIPS {
            hated.insert(samples[i]);
            i += 1;
        }

        loved.insert(samples[i]);

        HaterIsland {
            current_round: 1,
            clue: init.clue,
            params: init.params,
            history: BTreeMap::new(),
            currently_moored: Vec::new(),
            clues_given: BTreeMap::new(),
            rng: RefCell::new(rng),
            hated,
            loved,
            wait_queues: BTreeMap::new(),
        }
    }

    /// See [`Island::moor`] for general behavior.
    ///
    /// # Panics
    ///
    /// Panics if a ship tries to moor when all berths all occupied. The number of berths is defined by [`BERTH_NUMBER`].
    fn moor(&mut self, ship: ShipId) {
        if self.currently_moored.len() < BERTH_NUMBER {
            self.currently_moored.push(ship);
            self.log_ship_mooring(ship);
        } else {
            panic!("All berths are occupied in hater island!");
        }
    }

    fn can_moor(&self, ship: ShipId) -> MoorResponse {
        if self.hated.contains(&ship) && (self.rng.borrow_mut().next_u64() % 100 < 25) {
            return MoorResponse::Refused;
        }

        if self.currently_moored.len() < BERTH_NUMBER {
            MoorResponse::Accepted
        } else {
            MoorResponse::NoBerth
        }
    }

    fn is_moored(&self, ship: ShipId) -> bool {
        self.currently_moored.contains(&ship)
    }

    fn leave_berth(&mut self, ship: ShipId) {
        self.currently_moored.retain(|&x| x != ship);
    }

    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {
        if !self.is_moored(ship) {
            return IslandResponse::Refused;
        }

        let i_params = self.get_island_params(ship);
        let given_clues = *self.clues_given.get(&ship).unwrap_or(&0);

        if given_clues >= i_params.requests_for_full_clue && given_clues != 0 {
            return IslandResponse::NothingMore;
        }

        if self.get_ship_wait_queue(ship).clue > self.current_round {
            return IslandResponse::Wait(self.get_ship_wait_queue(ship).clue - self.current_round);
        }

        // For reference: https://xkcd.com/221/
        if self.current_round.is_multiple_of(7) && self.hated.contains(&ship) {
            return IslandResponse::Refused;
        }

        // If a weakened clue is not valid, the weakening can be reduced until it is
        let mut deviation = 0;
        let mut ret = Err(String::new());
        while ret.is_err() {
            ret = self.clue.weaken(
                self.params.archipelago_radius,
                // If a generated clue has an error we add some deviation to try to correct it
                (i_params.requests_for_full_clue - given_clues).saturating_sub(deviation),
            );
            self.clues_given.insert(ship, given_clues + 1);

            deviation += 1;
        }

        self.get_ship_wait_queue(ship).clue = self.current_round + i_params.clue_wait;
        IslandResponse::Respond(ret.unwrap())
    }

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {
        self.wait_queues.get(&ship).map(|x| self.current_round - x.clue)
    }

    fn has_more_to_offer(&self, ship: ShipId) -> bool {
        (i64::from(self.get_island_params(ship).requests_for_full_clue)
            - i64::from(*self.clues_given.get(&ship).unwrap_or(&0)))
            <= 0
    }

    fn round_advance(&mut self, round: Round) {
        self.current_round = round;
    }

    fn repair_hull(&mut self, ship: ShipId) -> Option<RepairHullResponse> {
        if !self.is_moored(ship) {
            return None;
        }

        if self.hated.contains(&ship) && self.rng.borrow_mut().next_u64() % 100 < 50 {
            return Some(RepairHullResponse::Refused);
        }

        let i_params = self.get_island_params(ship);
        if self.get_ship_wait_queue(ship).repair <= self.current_round {
            self.get_ship_wait_queue(ship).repair = self.current_round + i_params.repair_delay;
            Some(RepairHullResponse::Accepted(i_params.hull_points_on_repair))
        } else {
            Some(RepairHullResponse::Wait(
                self.current_round - self.get_ship_wait_queue(ship).repair,
            ))
        }
    }

    fn ask_history(&self, ship: ShipId) -> Option<BTreeMap<ShipId, Vec<Round>>> {
        if !self.is_moored(ship) {
            return None;
        }

        if self.hated.contains(&ship) && self.rng.borrow_mut().next_u64() % 100 < 50 {
            return None;
        }

        Some(self.history.clone())
    }
}

#[cfg(test)]
mod tests {
    // Test ideas:
    // [x] Determinism maintainment test
    // [x] Mooring test
    // [x] history test
    // [x] repairing test
    // [x] clue weakening and full clue test

    use super::*;
    use geometry::Cell;

    const HATED_1: ShipId = ShipId(4);
    const HATED_2: ShipId = ShipId(0);
    const LOVED: ShipId = ShipId(3);

    fn dummy_island_init() -> IslandInit {
        let clue = Clue::Within {
            centre: Cell { q: 1, r: 3 },
            radius: 2,
        };

        IslandInit {
            clue,
            // The seed is the same, so for all tests the hated ships will always be the same
            seed: 42,
            params: Params::default(),
        }
    }

    // Rng is only used to calculate hated and loved ships, can_moor, repair and ask_history
    #[test]
    fn determinism_test() {
        let mut island = HaterIsland::new(dummy_island_init());

        // These are the hated ships
        assert!(island.hated.contains(&HATED_1));
        assert!(island.hated.contains(&HATED_2));

        // Loved ship
        assert!(island.loved.contains(&LOVED));

        // Can moor
        assert_eq!(island.can_moor(HATED_1), MoorResponse::Accepted);
        assert_eq!(island.can_moor(HATED_1), MoorResponse::Accepted);
        assert_eq!(island.can_moor(HATED_1), MoorResponse::Accepted);
        assert_eq!(island.can_moor(HATED_1), MoorResponse::Refused);

        assert_eq!(island.can_moor(HATED_2), MoorResponse::Accepted);
        assert_eq!(island.can_moor(HATED_2), MoorResponse::Accepted);
        assert_eq!(island.can_moor(HATED_2), MoorResponse::Accepted);
        assert_eq!(island.can_moor(HATED_2), MoorResponse::Refused);

        island.moor(HATED_1);
        // Repair hull
        assert_eq!(island.repair_hull(HATED_1), Some(RepairHullResponse::Refused));
        assert_eq!(island.repair_hull(HATED_1), Some(RepairHullResponse::Refused));
        assert_eq!(island.repair_hull(HATED_1), Some(RepairHullResponse::Accepted(2)));

        // Ask history
        let mut history = BTreeMap::new();
        history.insert(HATED_1, vec![1]);
        assert_eq!(island.ask_history(HATED_1), None);
        assert_eq!(island.ask_history(HATED_1), None);
        assert_eq!(island.ask_history(HATED_1), None);
        assert_eq!(island.ask_history(HATED_1), Some(history));
    }

    #[test]
    fn mooring_test() {
        let mut island = HaterIsland::new(dummy_island_init());

        // This ship has no trouble mooring
        assert!(!island.is_moored(ShipId(2)));
        assert_eq!(island.can_moor(ShipId(2)), MoorResponse::Accepted);
        island.moor(ShipId(2));
        assert!(island.is_moored(ShipId(2)));

        // This is a hated ship
        assert!(!island.is_moored(ShipId(4)));
        assert_eq!(island.can_moor(ShipId(4)), MoorResponse::Accepted);
        assert_eq!(island.can_moor(ShipId(4)), MoorResponse::Accepted);
        assert_eq!(island.can_moor(ShipId(4)), MoorResponse::Accepted);
        assert_eq!(island.can_moor(ShipId(4)), MoorResponse::Refused);
        assert_eq!(island.can_moor(ShipId(4)), MoorResponse::Accepted);
        island.moor(ShipId(4));
        assert!(island.is_moored(ShipId(4)));

        // Add another ship to fill the berth
        assert!(!island.is_moored(ShipId(1)));
        assert_eq!(island.can_moor(ShipId(1)), MoorResponse::Accepted);
        island.moor(ShipId(1));
        assert!(island.is_moored(ShipId(1)));

        // There is no more space
        assert!(!island.is_moored(ShipId(3)));
        assert_eq!(island.can_moor(ShipId(3)), MoorResponse::NoBerth);

        island.leave_berth(ShipId(4));
        assert!(!island.is_moored(ShipId(4)));
        assert_eq!(island.can_moor(ShipId(3)), MoorResponse::Accepted);
        island.moor(ShipId(3));
        assert!(island.is_moored(ShipId(3)));
    }

    // history is written by the winners :(
    #[test]
    fn ask_history_test() {
        let ship_1 = ShipId(1);
        let ship_2 = ShipId(2);
        let ship_3 = ShipId(3);

        let mut island = HaterIsland::new(dummy_island_init());

        assert_eq!(island.can_moor(ship_1), MoorResponse::Accepted);
        island.moor(ship_1);

        assert_eq!(island.can_moor(ship_2), MoorResponse::Accepted);
        island.moor(ship_2);

        island.round_advance(2);

        assert_eq!(island.can_moor(ship_3), MoorResponse::Accepted);
        island.moor(ship_3);

        island.leave_berth(ship_2);
        assert!(!island.currently_moored.contains(&ship_2));

        island.round_advance(3);
        assert_eq!(island.can_moor(ship_2), MoorResponse::Accepted);
        island.moor(ship_2);

        let history = island.ask_history(ship_1);
        assert!(history.is_some());

        let history = history.expect("Checked in the assert");

        assert_eq!(history.get(&ship_1).unwrap()[0], 1);

        // First and second moor of the second ship
        assert_eq!(history.get(&ship_2).unwrap()[0], 1);
        assert_eq!(history.get(&ship_2).unwrap()[1], 3);

        assert_eq!(history.get(&ship_3).unwrap()[0], 2);
    }

    #[test]
    fn repair_test() {
        let mut island = HaterIsland::new(dummy_island_init());

        let ship_1 = ShipId(1);

        assert_eq!(island.can_moor(ship_1), MoorResponse::Accepted);
        island.moor(ship_1);

        assert_eq!(island.can_moor(HATED_1), MoorResponse::Accepted);
        island.moor(HATED_1);

        assert_eq!(island.can_moor(LOVED), MoorResponse::Accepted);
        island.moor(LOVED);

        assert_eq!(
            island.repair_hull(ship_1),
            Some(RepairHullResponse::Accepted(
                island.get_island_params(ship_1).hull_points_on_repair
            ))
        );

        assert_eq!(
            island.repair_hull(LOVED),
            Some(RepairHullResponse::Accepted(
                island.get_island_params(LOVED).hull_points_on_repair
            ))
        );

        // Island will sometimes refuse the hated ship
        assert_eq!(
            island.repair_hull(HATED_1),
            Some(RepairHullResponse::Accepted(
                island.get_island_params(HATED_1).hull_points_on_repair
            ))
        );

        assert_eq!(island.repair_hull(HATED_1), Some(RepairHullResponse::Refused));
    }

    #[test]
    fn clues_test() {
        let mut island = HaterIsland::new(dummy_island_init());

        let ship_1 = ShipId(1);

        let full_clue = dummy_island_init().clue;
        let radius = dummy_island_init().params.archipelago_radius;
        let weaken_times = island.get_island_params(ship_1).requests_for_full_clue;

        // The loved ship instantly gets the full clue
        island.moor(LOVED);
        assert_eq!(island.ask_clue(LOVED), IslandResponse::Respond(full_clue));

        // Normal ships
        island.moor(ship_1);
        assert_eq!(
            island.ask_clue(ship_1),
            IslandResponse::Respond(full_clue.weaken(radius, weaken_times).unwrap())
        );

        assert_eq!(island.ask_clue(ship_1), IslandResponse::Wait(2));

        island.round_advance(2);
        assert_eq!(island.ask_clue(ship_1), IslandResponse::Wait(1));

        island.round_advance(3);
        assert_eq!(
            island.ask_clue(ship_1),
            IslandResponse::Respond(full_clue.weaken(radius, weaken_times - 1).unwrap())
        );

        island.round_advance(4);
        assert_eq!(island.ask_clue(ship_1), IslandResponse::Wait(1));

        island.round_advance(5);
        assert_eq!(
            island.ask_clue(ship_1),
            IslandResponse::Respond(full_clue.weaken(radius, weaken_times - 2).unwrap())
        );

        let mut remaining = weaken_times - 3;
        let mut current_round = 5;

        // Exhaust all remaining clues
        while remaining > 0 {
            current_round += island.get_island_params(ship_1).clue_wait;
            island.round_advance(current_round);
            assert_eq!(
                island.ask_clue(ship_1),
                IslandResponse::Respond(full_clue.weaken(radius, remaining).unwrap())
            );

            remaining -= 1;
        }

        assert_eq!(island.ask_clue(ship_1), IslandResponse::NothingMore);
    }
}
