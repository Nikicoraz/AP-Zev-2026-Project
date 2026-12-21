mod generation;

use clues::Clue;
use conformance::{Chart, GenErrItem, GenError};
use generation::{
    check_connected_water, choose_treasure, create_islands, generate_cliffs, generate_islands, generate_rocks,
    plain_water_map,
};

use geometry::{Cell, DefaultMap, Map};
use islandtrait::island::Island;
use messages::harness_prelude::{Action, Outcome};
use rand::SeedableRng;
use rand::rngs::StdRng;
use shared::{Params, Round, Seed, ShipId};
use views::{Rejection, Report, ShipView, SpectatorView};

pub struct ZevChart {
    map: DefaultMap,
    treasure_cell: Cell,
    islands: Vec<Box<dyn Island>>,
    outcome: Option<Outcome>,
    params: Params,
    round: Round,
    weather_seed: Seed,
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
            return Err(GenError::CantPlace {
                item: GenErrItem::Treasure,
            });
        }

        let treasure_cell = chosen_treasure.unwrap();

        let islands = create_islands(&mut rng, params.island_count, &current, treasure_cell, seed, params)?;

        let mut hasher = blake3::Hasher::new();
        hasher.update(&seed.to_le_bytes());
        let mut out = [0u8; 8];
        out.copy_from_slice(&hasher.finalize().as_bytes()[..8]);
        let weather_seed = u64::from_le_bytes(out);

        Ok(Self {
            map: current,
            treasure_cell,
            islands,
            outcome: None,
            params: params.clone(),
            round: 1,
            weather_seed,
        })
    }

    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection> {
        todo!()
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
        self.outcome.clone()
    }

    fn params(&self) -> Params {
        self.params.clone()
    }

    fn map(&self) -> &impl Map {
        // Make the compiler shut up as todo!() does not work in this instance
        &self.map
    }

    fn weather_seed(&self) -> Seed {
        self.weather_seed.clone()
    }

    fn round(&self) -> Round {
        self.round.clone()
    }

    fn is_sunken(&self, ship_id: ShipId) -> bool {
        todo!()
    }

    fn learn(&mut self, to: ShipId, clues: &[Clue]) {
        todo!()
    }
}
