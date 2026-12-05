/*
This island has the characteristic of trying to start brawls between ships.
It achieves so by holding onto clues until more than one ships comes to the island.
Once more ships come to an island, it will make them both wait for the stronger clue,
making the fight for it.
 */
use clues::Clue;
use geometry::Cell;
use islandtrait::island::{
    HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse, RepairHullResponse,
};
use shared::{Params, Round, Seed, ShipId};
use std::collections::{BTreeMap, BTreeSet};

const K_NUMERATOR: u32 = 1;
const K_DENOMINATOR: u32 = 2;
const BERTH_NUMBER: usize = 6;
const ASKING_INTERVAL: Round = 3;
const REPAIR_INTERVAL: Round = 4;
const REPAIR_AMOUNT: u32 = 1;

struct ShipInfo {
    round_budget: u32,
    clue_levels_len: usize,
    progress: usize,
    last_given: Option<Clue>,
    last_ask: Option<Round>,
    last_repair: Option<Round>,
}

impl ShipInfo {
    fn new(round_budget: u32, clue_levels_len: usize) -> Self {
        Self {
            round_budget,
            clue_levels_len,
            progress: 0,
            last_given: None,
            last_ask: None,
            last_repair: None,
        }
    }

    fn increase_progress(&mut self, amount: usize) {
        self.progress = (self.progress + amount).min(self.round_budget as usize);
    }

    fn level(&self) -> usize {
        self.clue_levels_len
            .min((self.progress * self.clue_levels_len) / self.round_budget as usize)
    }

    fn threshold(&self, level: usize) -> usize {
        (level * self.round_budget as usize).div_ceil(self.clue_levels_len)
    }

    fn update_last_ask(&mut self, value: Round) {
        self.last_ask = Some(value);
    }

    fn update_last_given(&mut self, clue: Clue) {
        self.last_given = Some(clue);
    }

    fn update_last_repair(&mut self, value: Round) {
        self.last_repair = Some(value);
    }
}

pub struct BrawlIsland {
    clue: Clue,
    seed: Seed,
    params: Params,

    current_round: Round,

    moored_ships: BTreeSet<ShipId>,
    moored_ships_info: BTreeMap<ShipId, ShipInfo>,

    round_budget: u32,
    clue_levels: Vec<Clue>,

    history: BTreeMap<ShipId, Vec<Round>>,
}

impl BrawlIsland {
    fn compute_round_budget(round_cap: u32, island_count: u8) -> u32 {
        ((K_NUMERATOR * round_cap) / (K_DENOMINATOR * u32::from(island_count))).clamp(1, round_cap)
    }

    fn weakening_ladder(radius: u32, full: Clue) -> Vec<Clue> {
        let sea = Cell { q: 0, r: 0 };
        let mut ruled_out: Vec<Cell> = sea.disc(radius).filter(|c| !full.holds(*c)).collect();
        let mut ladder = vec![full];

        let limit = radius.saturating_mul(4).saturating_add(4);

        for times in 1..=limit {
            let Ok(candidate) = full.weaken(radius, times) else {
                continue;
            };
            let before = ruled_out.len();
            ruled_out.retain(|c| !candidate.holds(*c));
            if ruled_out.is_empty() {
                break;
            }
            if ruled_out.len() < before {
                ladder.push(candidate);
            }
        }
        ladder
    }

    fn level_table(ladder: &[Clue], budget: u32) -> Vec<Clue> {
        let room = ladder.len().saturating_sub(1);
        let n = room.min(budget as usize).max(1);
        (1..=n)
            .filter_map(|l| ladder.get(room * (n - l) / n).copied())
            .collect()
    }
}

impl Island for BrawlIsland {
    fn new(init: IslandInit) -> Self
    where
        Self: Sized,
    {
        let params = init.params;
        let round_budget = BrawlIsland::compute_round_budget(params.round_cap, params.island_count);
        let clue_levels = BrawlIsland::level_table(
            &BrawlIsland::weakening_ladder(params.archipelago_radius, init.clue),
            round_budget,
        );

        Self {
            clue: init.clue,
            seed: init.seed,
            params,
            moored_ships: BTreeSet::new(),
            moored_ships_info: BTreeMap::new(),
            current_round: 0,
            round_budget,
            clue_levels,
            history: BTreeMap::new(),
        }
    }

    fn moor(&mut self, ship: ShipId) {
        if self.moored_ships.len() < BERTH_NUMBER {
            self.moored_ships.insert(ship);
            // First time visiting the island
            if !self.moored_ships_info.contains_key(&ship) {
                self.moored_ships_info
                    .insert(ship, ShipInfo::new(self.round_budget, self.clue_levels.len()));

                self.history.insert(ship, vec![self.current_round]);
            }
        } else {
            panic!("No more berths are available");
        }
    }

    fn can_moor(&self, _ship: ShipId) -> MoorResponse {
        // The "moor", the better >:)
        if self.moored_ships.len() < BERTH_NUMBER {
            MoorResponse::Accepted
        } else {
            MoorResponse::NoBerth
        }
    }

    fn is_moored(&self, ship: ShipId) -> bool {
        self.moored_ships.contains(&ship)
    }

    fn leave_berth(&mut self, ship: ShipId) {
        self.moored_ships.remove(&ship);
    }

    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {
        if !self.is_moored(ship) {
            return IslandResponse::Refused;
        }

        if !self.has_more_to_offer(ship) {
            return IslandResponse::NothingMore;
        }

        if let Some(wait_time) = self.remaining_wait(ship) {
            return IslandResponse::Wait(wait_time);
        }

        if let Some(info) = self.moored_ships_info.get_mut(&ship) {
            let level = info.level();
            let clue_to_give = self.clue_levels[level.saturating_sub(1)];
            info.update_last_ask(self.current_round);
            info.update_last_given(clue_to_give);
            IslandResponse::Respond(clue_to_give)
        } else {
            IslandResponse::Refused
        }
    }

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {
        // TODO: Check protocol
        if !self.is_moored(ship) {
            return None;
        }

        if let Some(info) = self.moored_ships_info.get(&ship) {
            let mut wait: usize = 0;

            if info.level() == 0 {
                wait = info.threshold(1).saturating_sub(info.progress);
            }

            if let Some(last_ask) = info.last_ask {
                let since = self.current_round - last_ask;
                if since < ASKING_INTERVAL {
                    wait = wait.max(ASKING_INTERVAL.saturating_sub(since) as usize);
                }
            }

            if wait > 0 {
                return u32::try_from(wait).ok();
            }
        }

        None
    }

    fn has_more_to_offer(&self, ship: ShipId) -> bool {
        // TODO: Check protocol
        if !self.is_moored(ship) {
            return false;
        }

        if let Some(info) = self.moored_ships_info.get(&ship)
            && let Some(given) = info.last_given
        {
            let is_at_full_strength = match given.is_weaker_than(self.clue) {
                Ok(result) => !result,
                Err(msg) => {
                    panic!("{msg}");
                }
            };

            if is_at_full_strength {
                return false;
            }
        }

        true
    }

    fn round_advance(&mut self, round: Round) {
        self.current_round = round;
        for ship in &self.moored_ships {
            if let Some(info) = self.moored_ships_info.get_mut(ship) {
                info.increase_progress(self.moored_ships.len());
            }

            if let Some(history_entry) = self.history.get_mut(ship) {
                history_entry.push(self.current_round);
            }
        }
    }

    fn repair_hull(&mut self, ship: ShipId) -> RepairHullResponse {
        if !self.is_moored(ship) {
            return OptionalServiceResponse::Refused;
        }

        if let Some(info) = self.moored_ships_info.get_mut(&ship) {
            if let Some(last_repair) = info.last_repair {
                let rounds_since_last_ask = self.current_round - last_repair;
                if rounds_since_last_ask >= REPAIR_INTERVAL {
                    info.update_last_repair(self.current_round);
                    return OptionalServiceResponse::Accepted(REPAIR_AMOUNT);
                }

                return OptionalServiceResponse::Refused;
            }

            info.update_last_repair(self.current_round);
            return OptionalServiceResponse::Accepted(REPAIR_AMOUNT);
        }

        OptionalServiceResponse::Refused
    }

    fn ask_history(&mut self, _requester: ShipId) -> HistoryResponse {
        OptionalServiceResponse::Accepted(self.history.clone())
    }
}
