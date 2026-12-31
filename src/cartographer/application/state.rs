use geometry::{DefaultMap, Direction};
use shared::{Params, Round, Seed};
use wind::wind_at;

pub struct World {
    pub params: Params,
    pub map: DefaultMap,
    pub weather_seed: Seed,
}

pub struct LayerToggles {
    pub terrain: bool,
    pub grid: bool,
    pub coastlines: bool,
}

impl Default for LayerToggles {
    fn default() -> Self {
        Self {
            terrain: true,
            grid: false,
            coastlines: true,
        }
    }
}

pub struct AppState {
    pub world: World,
    pub layers: LayerToggles,
    round: Round, // TODO derive from the AdmiraltyToCartographer::State
}

impl AppState {
    pub fn new(params: Params, map: DefaultMap, weather_seed: Seed) -> Self {
        Self {
            world: World {
                params,
                map,
                weather_seed,
            },
            layers: LayerToggles::default(),
            round: 1,
        }
    }

    pub fn wind(&self) -> Direction {
        wind_at(self.world.weather_seed, self.round)
    }

    pub fn advance_round(&mut self) {
        // debug purposes, TODO delete later
        self.round = (self.round + 1).min(self.world.params.round_cap);
    }

    pub fn round(&self) -> Round {
        self.round
    }
}
