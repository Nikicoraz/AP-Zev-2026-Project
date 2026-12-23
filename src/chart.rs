mod generation;
mod validation;

use clues::Clue;
use conformance::{Chart, GenErrItem, GenError};
use generation::{
    check_connected_water, choose_treasure, create_islands, generate_cliffs, generate_islands, generate_rocks,
    plain_water_map,
};
use std::collections::{BTreeMap, BTreeSet};
use validation::{validate_ask_clue, validate_moor, validate_move};

use crate::chart::validation::{validate_accept_alliance, validate_break_alliance, validate_propose_alliance};
use geometry::{Cell, DefaultMap, Map};
use islandtrait::island::Island;
use messages::harness_prelude::{Action, Outcome};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use shared::{IslandId, Params, Round, Seed, ShipId};
use views::{Rejection, Report, ShipView, SpectatorView};
use wind::wind_at;

pub struct ZevChart {
    // Generation
    map: DefaultMap,
    treasure_cell: Cell,
    islands: BTreeMap<IslandId, Box<dyn Island>>,
    weather_seed: Seed,
    current_round: Round,

    // Validate and apply
    sunken_ships: BTreeSet<ShipId>,
    ship_positions: BTreeMap<ShipId, Cell>,
    ships_mooring: BTreeMap<ShipId, IslandId>,
    alliances: BTreeMap<ShipId, ShipId>,
    proposals: BTreeMap<ShipId, ShipId>,
}

#[derive(Debug)]
pub struct ZevChartValidatedAction {
    ship: ShipId,
    action: Action,
}

impl Chart for ZevChart {
    type ValidatedAction = ZevChartValidatedAction;

    fn generate(seed: Seed, params: &Params) -> Result<Self, GenError> {
        let mut rng = StdRng::seed_from_u64(seed);

        if params.archipelago_radius <= params.vision_range {
            return Err(GenError::VisionRangeTooHigh);
        }

        let mut current = plain_water_map(params.archipelago_radius)?;
        current = generate_islands(&mut rng, &current, params.island_count)?;
        current = generate_cliffs(&mut rng, &current, params.cliff_count)?;
        current = generate_rocks(&mut rng, &current, params.rock_count)?;

        if !check_connected_water(&current) {
            return Err(GenError::WaterNotConnected);
        }

        let chosen_treasure = choose_treasure(&mut rng, &current);

        if chosen_treasure.is_none() {
            return Err(GenError::CantPlace {
                item: GenErrItem::Treasure,
            });
        }

        let treasure_cell = chosen_treasure.unwrap();

        let islands = create_islands(&mut rng, params.island_count, &current, treasure_cell, seed, params)?;

        let mut initial_ship_positions: BTreeMap<ShipId, Cell> = BTreeMap::new();

        // Clippy suggestion, it works :/
        for (ship_id, corner) in (0_u8..).zip(current.corners()) {
            initial_ship_positions.insert(ShipId(ship_id), corner);
        }

        let weather_seed = rng.next_u64();

        Ok(Self {
            map: current,
            treasure_cell,
            islands,
            weather_seed,
            current_round: 0,
            sunken_ships: BTreeSet::new(),
            ship_positions: initial_ship_positions,
            ships_mooring: BTreeMap::new(),
            alliances: BTreeMap::new(),
            proposals: BTreeMap::new(),
        })
    }

    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection> {
        match action {
            Action::Move { to } => {
                let wind_dir = wind_at(self.weather_seed, self.current_round);
                validate_move(ship, &self.ship_positions, *to, &self.map, wind_dir)?;
                Ok(Self::ValidatedAction { ship, action: *action })
            }
            Action::Moor { island } => {
                validate_moor(ship, &self.ship_positions, *island, &self.map, &self.islands)?;
                Ok(Self::ValidatedAction { ship, action: *action })
            }
            Action::AskClue => {
                validate_ask_clue(ship, &self.ships_mooring)?;
                Ok(Self::ValidatedAction { ship, action: *action })
            }
            Action::Bombard { .. } => {
                todo!()
            }
            Action::ProposeAlliance { to } => {
                validate_propose_alliance(ship, &self.alliances, *to, &self.sunken_ships)?;
                Ok(Self::ValidatedAction { ship, action: *action })
            }
            Action::AcceptAlliance { proposer } => {
                validate_accept_alliance(ship, &self.alliances, &self.proposals, *proposer)?;
                Ok(Self::ValidatedAction { ship, action: *action })
            }
            Action::BreakAlliance => {
                validate_break_alliance(ship, &self.alliances)?;
                Ok(Self::ValidatedAction { ship, action: *action })
            }
            Action::Declare => Ok(Self::ValidatedAction { ship, action: *action }),
            Action::Hold => Ok(Self::ValidatedAction { ship, action: *action }),
            _ => {
                panic!("Unsupported action type")
            }
        }
    }

    fn apply(&mut self, action: Self::ValidatedAction) {
        todo!()
    }

    fn advance_round(&mut self) -> Vec<Report> {
        todo!()
    }

    fn view_for(&self, ship: ShipId) -> Option<ShipView> {
        todo!()
    }

    fn spectator_view(&self) -> SpectatorView {
        todo!()
    }

    fn outcome(&self) -> Option<Outcome> {
        todo!()
    }

    fn params(&self) -> Params {
        todo!()
    }

    fn map(&self) -> &impl Map {
        // Make the compiler shut up as todo!() does not work in this instance
        // Remove this when merging
        &self.map
    }

    fn weather_seed(&self) -> Seed {
        todo!()
    }

    fn round(&self) -> Round {
        todo!()
    }

    fn is_sunken(&self, ship_id: ShipId) -> bool {
        todo!()
    }

    fn learn(&mut self, to: ShipId, clues: &[Clue]) {
        todo!()
    }
}
