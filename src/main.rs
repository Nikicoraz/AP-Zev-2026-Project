#![deny(unsafe_code)]
#![deny(clippy::pedantic)]
use islandtrait::{
    island::{Island, IslandInit, IslandResponse, RepairHullResponse},
    types::Clue,
};

struct TestIsland {
    clue: Clue,
}

impl Island for TestIsland {
    fn new(init: IslandInit) -> Self
    where
        Self: Sized,
    {
        todo!()
    }

    fn moor(&mut self, ship: islandtrait::types::ShipId) {
        todo!()
    }

    fn can_moor(&self, ship: islandtrait::types::ShipId) -> islandtrait::island::MoorResponse {
        todo!()
    }

    fn is_moored(&self, ship: islandtrait::types::ShipId) -> bool {
        todo!()
    }

    fn leave_berth(&mut self, ship: islandtrait::types::ShipId) {
        todo!()
    }

    fn ask_clue(&mut self, ship: islandtrait::types::ShipId) -> IslandResponse {
        todo!()
    }

    fn remaining_wait(&self, ship: islandtrait::types::ShipId) -> Option<u32> {
        todo!()
    }

    fn has_more_to_offer(&self, ship: islandtrait::types::ShipId) -> bool {
        todo!()
    }

    fn round_advance(&mut self, round: islandtrait::types::Round) {
        todo!()
    }

    fn repair_hull(&mut self, _ship: islandtrait::types::ShipId) -> Option<RepairHullResponse> {
        None
    }

    fn ask_history(
        &self,
        _requester: islandtrait::types::ShipId,
    ) -> Option<std::collections::BTreeMap<islandtrait::types::ShipId, Vec<islandtrait::types::Round>>> {
        None
    }
}

fn main() {
    println!("Hello, world!");
}
