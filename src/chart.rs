mod generation;

use clues::Clue;
use conformance::{Chart, GenErrItem, GenError};
use generation::{
    check_connected_water, choose_treasure, create_islands, generate_cliffs, generate_islands, generate_rocks,
    plain_water_map,
};

use geometry::{Cell, DefaultMap, Map, visible};
use islandtrait::island::Island;
use messages::harness_prelude::{Action, Outcome};
use rand::SeedableRng;
use rand::rngs::StdRng;
use shared::{Params, Round, Seed, ShipId};
use std::collections::BTreeSet;
use std::fmt::Debug;
use views::{EntityId, KeyedSource, Rejection, Report, ShipStatus, ShipView, SpectatorView};

pub struct ZevChart {
    map: DefaultMap,
    treasure_cell: Cell,
    islands: Vec<Box<dyn Island>>,
    statuses: [ShipStatus; 6],
    params: Params,
    last_reports: Vec<Report>,
}

impl ZevChart {
    // Position of a ship afloat, None if sunk
    fn position_of(&self, id: ShipId) -> Option<Cell> {
        match self.statuses.get(id.index())? {
            ShipStatus::Afloat { position, .. } => Some(*position),
            ShipStatus::Sunk { .. } => None,
        }
    }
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

        let corners = current.corners();
        let statuses: [ShipStatus; 6] = std::array::from_fn(|i| ShipStatus::Afloat {
            position: corners[i],
            hull: params.hull_strength,
            moored: false,
            ally: None,
            owned_clues: BTreeSet::new(),
        });

        Ok(Self {
            map: current,
            treasure_cell,
            islands,
            statuses,
            params: *params,
            last_reports: Vec::new(),
        })
    }

    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection> {
        todo!()
    }

    fn apply(&mut self, action: Self::ValidatedAction) {
        todo!()
    }

    fn advance_round(&mut self) -> Vec<Report> {
        let reports = Vec::new();

        // todo: lots of stuff

        self.last_reports.clone_from(&reports);
        reports
    }

    fn view_for(&self, ship: ShipId) -> Option<ShipView> {
        let status = self.statuses.get(ship.index())?;
        let vision = self.params.vision_range;

        let positions = match status {
            ShipStatus::Afloat { position, ally, .. } => {
                let own = *position;
                let ally = *ally;
                let ally_pos = ally.and_then(|a| self.position_of(a));

                ShipInformation::from_fn(|id| {
                    if id == ship {
                        return Some(own);
                    }

                    let target = self.position_of(id)?; // sunken ships are never shown
                    if Some(id) == ally {
                        // shows the ally
                        return Some(target);
                    }
                    let seen_by_current = visible(&self.map, own, target, vision);
                    let seen_by_ally = ally_pos.is_some_and(|a| visible(&self.map, a, target, vision));
                    (seen_by_current || seen_by_ally).then_some(target)
                })
            }
            ShipStatus::Sunk { .. } => ShipInformation::from_fn(|_| None),
        };

        Some(ShipView {
            ship_position: Box::new(positions),
            ship_status: status.clone(),
        })
    }

    fn spectator_view(&self) -> SpectatorView {
        let positions = ShipInformation::from_fn(|id| match &self.statuses[id.index()] {
            ShipStatus::Afloat { position, .. } => Some(*position),
            ShipStatus::Sunk { .. } => None,
        });
        let views = ShipInformation::from_fn(|id| self.view_for(id));

        SpectatorView {
            ship_position: Box::new(positions),
            ship_views: Box::new(views),
            events: self.last_reports.clone(),
        }
    }

    fn outcome(&self) -> Option<Outcome> {
        todo!()
    }

    fn params(&self) -> Params {
        todo!()
    }

    fn map(&self) -> &impl Map {
        // Make the compiler shut up as todo!() does not work in this instance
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

#[derive(Debug)]
struct ShipInformation<T> {
    slots: [Option<T>; 6],
}

impl<T> ShipInformation<T> {
    fn from_fn(mut f: impl FnMut(ShipId) -> Option<T>) -> Self {
        Self {
            slots: std::array::from_fn(|i| f(ShipId::from_index(i))),
        }
    }
}

impl<T: Debug + Send> KeyedSource for ShipInformation<T> {
    type Key = ShipId;
    type Value = Option<T>;

    fn iter(&self) -> Box<dyn Iterator<Item = (Self::Key, &Self::Value)> + '_> {
        Box::new(self.slots.iter().enumerate().map(|(i, v)| (ShipId::from_index(i), v)))
    }

    fn get(&self, key: ShipId) -> &Option<T> {
        &self.slots[key.index()]
    }
}
