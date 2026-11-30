//! An Early Bird Island
//!
//! This island provides full strength clue to ships which arrived earlier than others with lower mooring round.
//! Later arrivals will moore more to get a clue than those which arrived earlier.

#![deny(unsafe_code)]
#![deny(clippy::pedantic)]
use islandtrait::{
    island::{
        HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse, RepairHullResponse,
    },
    types::{Clue, Round, ShipId},
};
use shared::{Params, Seed};
use std::collections::BTreeMap;

const BASE_WAIT: usize = 5;

struct EarlyBirdIsland {
    current_round: Round,
    clue: Clue,
    record: BTreeMap<ShipId, Vec<Round>>,
    params: Params,
    seed: Seed,
    berth: usize,
    moored: Vec<ShipId>,
}

impl EarlyBirdIsland {}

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
            berth: 6,
            moored: Vec::new(),
        }
    }

    fn moor(&mut self, ship: ShipId) {
        if self.moored.contains(&ship) {
            panic!("Already moored");
        }
        self.moored.push(ship);
        if self.record.contains_key(&ship) {
            if let Some(a) = self.record.get_mut(&ship) {
                a.push(self.current_round);
            }
        } else {
            self.record.insert(ship, vec![self.current_round]);
        }
    }

    fn can_moor(&self, ship: ShipId) -> MoorResponse {
        if self.berth == self.moored.len() {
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
        if !self.is_moored(ship) {
            return IslandResponse::Refused;
        }

        let Some(index) = self.moored.iter().position(|&x| x == ship) else {
            return IslandResponse::Refused;
        };

        let Some(moored_round) = self.record.get(&ship) else {
            return IslandResponse::Refused;
        };

        let Some(&last_round) = moored_round.last() else {
            return IslandResponse::Refused;
        };

        let elapsed = self.current_round - last_round;
        let required = index + BASE_WAIT;

        if elapsed >= required as u32 {
            IslandResponse::Respond(self.clue)
        } else {
            IslandResponse::Wait(required as u32 - elapsed)
        }
    }

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {
        if !self.is_moored(ship) {
            return None;
        }

        let Some(index) = self.moored.iter().position(|&x| x == ship) else {
            return None;
        };

        let Some(moored_round) = self.record.get(&ship) else {
            return None;
        };

        let Some(&last_round) = moored_round.last() else {
            return None;
        };
        let elapsed = self.current_round - last_round;
        let required = index + BASE_WAIT;
        return Some(required as u32 - elapsed);
    }

    fn has_more_to_offer(&self, ship: ShipId) -> bool {
        false
    }

    fn round_advance(&mut self, round: Round) {
        self.current_round = round;
    }

    fn repair_hull(&mut self, _ship: ShipId) -> RepairHullResponse {
        OptionalServiceResponse::NotImplemented
    }

    fn ask_history(&mut self, _requester: ShipId) -> HistoryResponse {
        let mut map = self.record.clone();
        map.retain(|&k, v| k != _requester);
        OptionalServiceResponse::Accepted(map)
    }
}

#[cfg(test)]
mod test {
    use geometry::Cell;

    #[test]
    fn test() {
        use super::*;
        let mut early_bird_island = EarlyBirdIsland::new(IslandInit {
            clue: Clue::Within {
                centre: Cell { q: 0, r: 0 },
                radius: 3,
            },
            seed: 1,
            params: Params::default(),
        });

        let ship1: ShipId = ShipId(1);
        let ship2: ShipId = ShipId(2);
        let ship3: ShipId = ShipId(3);
        let ship4: ShipId = ShipId(4);
        let ship5: ShipId = ShipId(5);
        let ship6: ShipId = ShipId(6);

        early_bird_island.moor(ship1);
        early_bird_island.moor(ship2);
        early_bird_island.moor(ship3);
        early_bird_island.moor(ship4);
        early_bird_island.moor(ship5);
        early_bird_island.moor(ship6);
        early_bird_island.round_advance(6);
        println!("{}", early_bird_island.ask_clue(ship6));
        assert!(false);
    }
}
