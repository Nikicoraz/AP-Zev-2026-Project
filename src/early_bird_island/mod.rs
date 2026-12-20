//! An Early Bird Island
//!
//! This island gives a full-strength clue to ships that arrived earlier than others.
//! A ship's wait is `BASE_WAIT` plus its position in the berth queue, so later
//! arrivals must moor longer to get a clue than those who arrived before them.

use islandtrait::{
    island::{
        HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse, RepairHullResponse,
    },
    types::{Clue, Round, ShipId},
};
use shared::{Params, Seed};
use std::collections::BTreeMap;

/// Minimum number of rounds a ship must stay moored before it can get a clue.
#[allow(dead_code)]
const BASE_WAIT: u32 = 5;
/// Maximum number of ships that can be moored at once.
#[allow(dead_code)]
const BERTH_CAPACITY: usize = 6;

#[allow(dead_code)]
pub struct EarlyBirdIsland {
    current_round: Round,
    clue: Clue,
    /// Every round in which each ship has moored here.
    record: BTreeMap<ShipId, Vec<Round>>,
    #[allow(dead_code)]
    params: Params,
    #[allow(dead_code)]
    seed: Seed,
    berth: usize,
    /// Moored ships, ordered by arrival (earliest first).
    moored: Vec<ShipId>,
}

impl EarlyBirdIsland {
    /// Rounds still to wait for `ship` (0 means ready), or `None` if it is not moored
    /// or has no mooring record.
    #[allow(dead_code)]
    fn wait_for(&self, ship: ShipId) -> Option<u32> {
        let index = self.moored.iter().position(|&x| x == ship)?;
        let &last_round = self.record.get(&ship)?.last()?;

        let elapsed = self.current_round.saturating_sub(last_round);
        // let required = BASE_WAIT + index as u32;
        let required = BASE_WAIT.saturating_add(u32::try_from(index).unwrap_or_default());
        // let required = BASE_WAIT.saturating_add(u32::try_from(index));
        Some(required.saturating_sub(elapsed))
    }
}

impl Island for EarlyBirdIsland {
    fn new(init: IslandInit) -> Self
    where
        Self: Sized,
    {
        Self {
            current_round: 1,
            clue: init.clue,
            record: BTreeMap::new(),
            params: init.params,
            seed: init.seed,
            berth: BERTH_CAPACITY,
            moored: Vec::new(),
        }
    }

    fn moor(&mut self, ship: ShipId) {
        if self.moored.contains(&ship) {
            // Already moored: keep the original arrival order and record.
            return;
        }
        self.moored.push(ship);
        self.record.entry(ship).or_default().push(self.current_round);
    }

    fn can_moor(&self, _ship: ShipId) -> MoorResponse {
        if self.moored.len() >= self.berth {
            MoorResponse::NoBerth
        } else {
            MoorResponse::Accepted
        }
    }

    fn is_moored(&self, ship: ShipId) -> bool {
        self.moored.contains(&ship)
    }

    fn leave_berth(&mut self, ship: ShipId) {
        self.moored.retain(|&x| x != ship);
    }

    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {
        match self.wait_for(ship) {
            None => IslandResponse::Refused,
            Some(0) => IslandResponse::Respond(self.clue),
            Some(wait) => IslandResponse::Wait(wait),
        }
    }

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {
        self.wait_for(ship)
    }

    fn has_more_to_offer(&self, _ship: ShipId) -> bool {
        false
    }

    fn round_advance(&mut self, round: Round) {
        self.current_round = round;
    }

    fn repair_hull(&mut self, _ship: ShipId) -> RepairHullResponse {
        OptionalServiceResponse::NotImplemented
    }

    fn ask_history(&mut self, requester: ShipId) -> HistoryResponse {
        let mut map = self.record.clone();
        map.remove(&requester);
        OptionalServiceResponse::Accepted(map)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use geometry::Cell;

    fn island() -> EarlyBirdIsland {
        EarlyBirdIsland::new(IslandInit {
            clue: Clue::Within {
                centre: Cell { q: 0, r: 0 },
                radius: 3,
            },
            seed: 1,
            params: Params::default(),
        })
    }

    fn moor_all(island: &mut EarlyBirdIsland, count: u32) {
        for i in 1..=count {
            island.moor(ShipId(i.try_into().unwrap_or_default()));
        }
    }

    #[test]
    fn earlier_arrivals_wait_less() {
        let mut island = island();
        moor_all(&mut island, 6);
        island.round_advance(6); // 5 rounds elapsed since mooring at round 1

        // Ship 1 (index 0) needs 5 rounds: ready.
        assert!(matches!(island.ask_clue(ShipId(1)), IslandResponse::Respond(_)));
        // Ship 2 (index 1) needs 6 rounds: 1 more.
        assert!(matches!(island.ask_clue(ShipId(2)), IslandResponse::Wait(1)));
        // Ship 6 (index 5) needs 10 rounds: 5 more.
        assert!(matches!(island.ask_clue(ShipId(6)), IslandResponse::Wait(5)));
        assert_eq!(island.remaining_wait(ShipId(6)), Some(5));
        assert_eq!(island.remaining_wait(ShipId(1)), Some(0));
    }

    #[test]
    fn everyone_is_served_eventually_and_wait_never_underflows() {
        let mut island = island();
        moor_all(&mut island, 6);
        island.round_advance(100);

        for i in 1..=6 {
            assert!(matches!(
                island.ask_clue(ShipId(i.try_into().unwrap_or_default())),
                IslandResponse::Respond(_)
            ));
            assert_eq!(island.remaining_wait(ShipId(i.try_into().unwrap_or_default())), Some(0));
        }
    }

    #[test]
    fn unmoored_ship_is_refused() {
        let mut island = island();
        assert!(matches!(island.ask_clue(ShipId(1)), IslandResponse::Refused));
        assert_eq!(island.remaining_wait(ShipId(1)), None);
    }

    #[test]
    fn berth_capacity_and_leaving() {
        let mut island = island();
        moor_all(&mut island, 6);
        assert!(matches!(island.can_moor(ShipId(7)), MoorResponse::NoBerth));

        island.leave_berth(ShipId(3));
        assert!(!island.is_moored(ShipId(3)));
        assert!(matches!(island.can_moor(ShipId(7)), MoorResponse::Accepted));
    }

    #[test]
    fn double_moor_is_ignored() {
        let mut island = island();
        island.moor(ShipId(1));
        island.moor(ShipId(1));
        assert_eq!(island.moored.len(), 1);
        assert_eq!(island.record[&ShipId(1)].len(), 1);
    }

    #[test]
    fn history_excludes_requester() {
        let mut island = island();
        island.moor(ShipId(1));
        island.moor(ShipId(2));

        let OptionalServiceResponse::Accepted(map) = island.ask_history(ShipId(1)) else {
            panic!("history should be accepted");
        };
        assert!(!map.contains_key(&ShipId(1)));
        assert_eq!(map.get(&ShipId(2)), Some(&vec![1]));
    }
}
