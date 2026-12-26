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

use crate::chart::validation::{
    validate_accept_alliance, validate_bombard, validate_break_alliance, validate_propose_alliance,
};
use geometry::{Cell, DefaultMap, Map, Terrain};
use islandtrait::island::{Island, IslandResponse};
use messages::harness_prelude::{Action, Outcome};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use shared::{IslandId, Params, Round, Seed, ShipId};
use views::{Event, Rejection, Report, ShipView, SpectatorView};
use wind::wind_at;

pub struct ZevChart {
    // Generation
    params: Params,
    map: DefaultMap,
    treasure_cell: Cell,
    islands: BTreeMap<IslandId, Box<dyn Island>>,
    weather_seed: Seed,
    current_round: Round,

    // Validate
    sunken_ships: BTreeSet<ShipId>,
    ship_positions: BTreeMap<ShipId, Cell>,
    ship_hulls: BTreeMap<ShipId, u32>,
    alliances: BTreeMap<ShipId, ShipId>,
    proposals: BTreeMap<ShipId, ShipId>,
    declarations: Vec<(ShipId, Cell)>,

    // Pending action for reports
    // This field gets filled by the `apply` method.
    // It gets read and reset by the `advance_round` method.
    pending_reports: Vec<Report>,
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
        let mut initial_ship_hulls: BTreeMap<ShipId, u32> = BTreeMap::new();

        // Clippy suggestion, it works :/
        for (ship_id, corner) in (0_u8..).zip(current.corners()) {
            initial_ship_positions.insert(ShipId(ship_id), corner);
            initial_ship_hulls.insert(ShipId(ship_id), params.hull_strength);
        }

        let weather_seed = rng.next_u64();

        Ok(Self {
            params: *params,
            map: current,
            treasure_cell,
            islands,
            weather_seed,
            current_round: 0,
            sunken_ships: BTreeSet::new(),
            ship_positions: initial_ship_positions,
            alliances: BTreeMap::new(),
            proposals: BTreeMap::new(),
            ship_hulls: initial_ship_hulls,
            pending_reports: Vec::new(),
            declarations: Vec::new(),
        })
    }

    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection> {
        // TODO: Check everytime if the action ship or the target ship is sunk, passing sunken_ships to validate methods
        match action {
            Action::Move { to } => {
                let wind_dir = wind_at(self.weather_seed, self.current_round);
                validate_move(ship, &self.ship_positions, *to, &self.map, wind_dir)?;
            }
            Action::Moor { island } => {
                validate_moor(ship, &self.ship_positions, *island, &self.map, &self.islands)?;
            }
            Action::AskClue => {
                validate_ask_clue(ship, &self.islands)?;
            }
            Action::Bombard { target } => {
                validate_bombard(
                    ship,
                    &self.ship_positions,
                    *target,
                    &self.sunken_ships,
                    &self.map,
                    &self.params,
                )?;
            }
            Action::ProposeAlliance { to } => {
                validate_propose_alliance(ship, &self.alliances, *to, &self.sunken_ships)?;
            }
            Action::AcceptAlliance { proposer } => {
                validate_accept_alliance(ship, &self.alliances, &self.proposals, *proposer)?;
            }
            Action::BreakAlliance => {
                validate_break_alliance(ship, &self.alliances)?;
            }
            Action::Declare | Action::Hold => {}
            _ => {
                panic!("Unsupported action type")
            }
        }

        Ok(Self::ValidatedAction { ship, action: *action })
    }

    fn apply(&mut self, action: Self::ValidatedAction) {
        let (ship, validated_action) = (action.ship, action.action);

        match validated_action {
            // Possible reports: StruckRock, Sunk
            Action::Move { to } => {
                self.ship_positions.insert(ship, to);

                // Check rocks were struck
                // Only the struck ship receives the event
                if matches!(self.map.terrain(to), Some(Terrain::Rock)) {
                    let mut recipients: BTreeSet<ShipId> = BTreeSet::new();
                    recipients.insert(ship);
                    self.pending_reports.push(Report {
                        to: recipients.clone(),
                        event: Event::StruckRock { ship },
                    });

                    // If a rock gets struck, half the ship's hull
                    if let Some(&former_hull_health) = self.ship_hulls.get(&ship) {
                        let new_hull_health = former_hull_health / 2;
                        self.ship_hulls.insert(ship, new_hull_health);

                        // If a ship's hull reaches 0, then it is sunk
                        if new_hull_health == 0 {
                            self.pending_reports.push(Report {
                                to: recipients.clone(),
                                event: Event::Sunk { ship, by: None },
                            });
                        }
                    } else {
                        panic!("Validated Move action for a non existing ship");
                    }
                }
            }
            // Possible reports: Moored
            Action::Moor { island } => {
                if let Some(target_island) = self.islands.get_mut(&island) {
                    target_island.moor(ship);
                    let mut recipients: BTreeSet<ShipId> = BTreeSet::new();
                    recipients.insert(ship);
                    self.pending_reports.push(Report {
                        to: recipients,
                        event: Event::Moored { island },
                    });
                } else {
                    panic!("Validated Moor Action has a non existing target");
                }
            }
            // Possible reports: Answered
            // TODO: Check whether Repaired, Visitors are possible reports generated by AskClue
            Action::AskClue => {
                if let Some((island_id, island)) = self.islands.iter_mut().find(|(_, island)| island.is_moored(ship)) {
                    let mut recipients: BTreeSet<ShipId> = BTreeSet::new();
                    recipients.insert(ship);
                    self.pending_reports.push(Report {
                        to: recipients,
                        event: Event::Answered {
                            island: *island_id,
                            answer: island.ask_clue(ship),
                        },
                    });
                } else {
                    panic!("Validated AskClue Action has a non existing target");
                }
            }
            Action::Bombard { .. } => {}
            // Possible reports:
            // ISSUE: Missing Event type for communicating that there's an incoming proposal, an Event would go stale though,
            // so the best solution would be to convey this info inside ShipView.
            Action::ProposeAlliance { to } => {
                self.proposals.insert(ship, to);
            }
            // Possible reports: AllianceFormed
            // Alliances are public, so everybody get notified
            Action::AcceptAlliance { proposer } => {
                self.proposals.remove(&proposer);
                self.alliances.insert(proposer, ship);
                self.alliances.insert(ship, proposer);

                let mut recipients: BTreeSet<ShipId> = BTreeSet::new();
                for (ship_id, _) in (0_u8..).zip(self.map().corners()) {
                    recipients.insert(ShipId(ship_id));
                }

                self.pending_reports.push(Report {
                    to: recipients,
                    event: Event::AllianceFormed {
                        proposer,
                        accepter: ship,
                    },
                });
            }
            // Possible reports: AllianceBroken
            // Alliances are public, so everybody get notified
            Action::BreakAlliance => {
                if let Some(former_ally) = self.alliances.remove(&ship) {
                    self.alliances.remove(&former_ally);

                    let mut recipients: BTreeSet<ShipId> = BTreeSet::new();
                    for (ship_id, _) in (0_u8..).zip(self.map().corners()) {
                        recipients.insert(ShipId(ship_id));
                    }

                    self.pending_reports.push(Report {
                        to: recipients,
                        event: Event::AllianceBroken {
                            by: ship,
                            with: former_ally,
                        },
                    });
                } else {
                    panic!("Ship was never allied in the first place");
                }
            }
            // Possible reports: Declared
            // Declarations are public
            Action::Declare => {
                if let Some(&position) = self.ship_positions.get(&ship) {
                    self.declarations.push((ship, position));
                    let mut recipients: BTreeSet<ShipId> = BTreeSet::new();
                    for (ship_id, _) in (0_u8..).zip(self.map().corners()) {
                        recipients.insert(ShipId(ship_id));
                    }
                    self.pending_reports.push(Report {
                        to: recipients,
                        event: Event::Declared { ship, cell: position },
                    });
                } else {
                    panic!("Non-existing ship tried to declare");
                }
            }
            Action::Hold => {}
            _ => {
                panic!("Unsupported action type");
            }
        }
    }

    fn advance_round(&mut self) -> Vec<Report> {
        todo!()
    }

    fn view_for(&self, _ship: ShipId) -> Option<ShipView> {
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

    fn is_sunken(&self, _ship_id: ShipId) -> bool {
        todo!()
    }

    fn learn(&mut self, _to: ShipId, _clues: &[Clue]) {
        todo!()
    }
}
