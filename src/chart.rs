mod generation;
use generation::{create_islands, generate_cliffs, generate_islands, generate_rocks, plain_water_map, check_connected_water, choose_treasure};

use conformance::chart::{Action, Chart, GenErrItem, GenError, Outcome, Rejection, Report, ShipView, SpectatorView};
use geometry::{Cell, DefaultMap, Map, Terrain};
use islandtrait::island::{Island, IslandInit};
use num_integer::Roots;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use shared::{Params, Round, Seed, ShipId};

pub struct ZevChart {
    map: DefaultMap,
    treasure_cell: Cell,
    islands: Vec<Box<dyn Island>>,
}

impl Chart for ZevChart {
    type ValidatedAction = ();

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
            return Err(GenError::CantPlace{ item: GenErrItem::Treasure });
        }

        let treasure_cell = chosen_treasure.unwrap();

        let islands = create_islands(&mut rng, params.island_count, &current, treasure_cell, seed, params)?;

        Ok(Self {
            map: current,
            treasure_cell,
            islands,
        })
    }

    fn validate(
        &self,
        ship: ShipId,
        action: &Action,
    ) -> Result<Self::ValidatedAction, Rejection> {
        todo!()
    }

    fn apply(&mut self, action: Self::ValidatedAction) -> Vec<Report> {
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

    fn map(&self) -> &DefaultMap {
        &self.map
    }

    fn weather_seed(&self) -> Seed {
        todo!()
    }

    fn round(&self) -> Round {
        todo!()
    }
}

