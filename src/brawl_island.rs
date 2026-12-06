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
const BERTH_NUMBER: u8 = 6;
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
        if self.moored_ships.len() < BERTH_NUMBER as usize {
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
        if self.moored_ships.len() < BERTH_NUMBER as usize {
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
                let since = self.current_round.saturating_sub(last_ask);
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
                let rounds_since_last_ask = self.current_round.saturating_sub(last_repair);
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

#[cfg(test)]
mod tests {
    use super::*;
    use clues::{Axis, Bound};
    use rand::rngs::StdRng;
    use rand::{RngExt, SeedableRng};

    fn all_clues() -> Vec<Clue> {
        vec![
            Clue::Within {
                centre: Cell { q: 2, r: -1 },
                radius: 4,
            },
            Clue::Beyond {
                centre: Cell { q: -3, r: 2 },
                radius: 5,
            },
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtLeast(-2),
            },
            Clue::HalfPlane {
                axis: Axis::S,
                bound: Bound::AtMost(3),
            },
            Clue::Nearer {
                a: Cell { q: 1, r: 1 },
                b: Cell { q: 3, r: -2 },
            },
        ]
    }

    #[test]
    fn check_clue_weakening() {
        for clue in all_clues() {
            let island_init = IslandInit {
                clue,
                seed: 1738,
                params: Params::default(),
            };

            let island = BrawlIsland::new(island_init);

            for weakened_clue in island
                .clue_levels
                .iter()
                .take(island.clue_levels.len().saturating_sub(1))
            {
                assert_eq!(
                    std::mem::discriminant(weakened_clue),
                    std::mem::discriminant(&island.clue)
                );
                assert!(
                    weakened_clue.is_weaker_than(island.clue).unwrap_or(false),
                    "{weakened_clue} è più stretto di {clue}"
                );
            }
        }
    }

    #[test]
    fn lone_ship_gets_the_full_clue_after_budget() {
        let test_seed = 1738;
        let mut rng = StdRng::seed_from_u64(test_seed);

        for _ in 0..8 {
            let island_init = IslandInit {
                clue: all_clues()[0],
                seed: test_seed,
                params: Params::default()
                    .with_archipelago_radius(rng.random_range(4..=200))
                    .with_island_count(rng.random_range(2..=40))
                    .with_round_cap(rng.random_range(20..=1000)),
            };

            let mut island = BrawlIsland::new(island_init);
            let budget = island.round_budget;

            island.moor(ShipId(0));

            let mut first_full = None;
            for round in 1..=budget + ASKING_INTERVAL {
                island.round_advance(round);
                if let IslandResponse::Respond(c) = island.ask_clue(ShipId(0))
                    && c == island.clue
                    && first_full.is_none()
                {
                    first_full = Some(round);
                }
            }

            let r = first_full.expect("Full clue must be eventually disclosed");
            assert!(
                r >= budget && r < budget + ASKING_INTERVAL,
                "Clue discolsed at round {r} having budget {budget}"
            );
        }
    }

    #[test]
    fn wait_doesnt_lie() {
        let island_init = IslandInit {
            clue: all_clues()[0],
            seed: 1738,
            params: Params::default(),
        };

        let mut island = BrawlIsland::new(island_init);
        island.moor(ShipId(0));

        let mut wait: u32 = 0;
        let mut reached_round: Round = 0;
        for round in 1..=ASKING_INTERVAL {
            if let IslandResponse::Wait(n) = island.ask_clue(ShipId(0)) {
                assert!(n >= 1, "Wait time must be positive");
                wait = n;
                reached_round = round;
                break;
            }
            island.round_advance(round);
        }

        for round in reached_round + 1..reached_round + wait {
            island.round_advance(round);
            assert!(
                !matches!(island.ask_clue(ShipId(0)), IslandResponse::Respond(_)),
                "Ship should not get a valid response before wait time"
            );
        }

        island.round_advance(reached_round + wait);
        assert!(
            !matches!(island.ask_clue(ShipId(0)), IslandResponse::Wait(_)),
            "Ship should not wait more than what was initially stated"
        );
    }
}
