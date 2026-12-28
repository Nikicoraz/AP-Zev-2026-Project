mod generation;
mod validation;

use clues::Clue;
use conformance::{Chart, GenErrItem, GenError};
use generation::{
    check_connected_water, choose_treasure, create_islands, generate_cliffs, generate_islands, generate_rocks,
    plain_water_map,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use validation::{validate_ask_clue, validate_moor, validate_move};

use crate::chart::validation::{
    validate_accept_alliance, validate_bombard, validate_break_alliance, validate_propose_alliance,
};
use geometry::{Cell, DefaultMap, Map, Terrain, visible};
use islandtrait::island::{Island, IslandResponse, OptionalServiceResponse};
use messages::harness_prelude::{Action, Outcome, ShipStanding};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use shared::{IslandId, Params, Round, Seed, ShipId};
use views::{EntityId, Event, KeyedSource, Rejection, Report, ShipStatus, ShipView, SpectatorView};
use wind::wind_at;

struct ShipState {
    position: Option<Cell>,
    hull: u32,
    ally: Option<ShipId>,
    proposal: Option<ShipId>,
    clues: BTreeSet<Clue>,
    sunk_records: Option<(Round, usize)>,
    declarations: Vec<Cell>,
}

impl ShipState {
    fn new(position: Cell, hull: u32) -> Self {
        Self {
            position: Some(position),
            hull,
            ally: None,
            proposal: None,
            clues: BTreeSet::new(),
            sunk_records: None,
            declarations: Vec::new(),
        }
    }
}

pub struct ZevChart {
    // Generation
    params: Params,
    map: DefaultMap,
    treasure_cell: Cell,
    islands: BTreeMap<IslandId, Box<dyn Island>>,
    weather_seed: Seed,
    current_round: Round,
    outcome: Option<Outcome>,

    // Validate
    ships: BTreeMap<ShipId, ShipState>,

    island_clues: BTreeSet<Clue>,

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

impl ZevChart {
    fn get_broadcast() -> BTreeSet<ShipId> {
        let mut recipients: BTreeSet<ShipId> = BTreeSet::new();
        for ship_id in 0_u8..6 {
            recipients.insert(ShipId(ship_id));
        }
        recipients
    }

    fn get_single_recipient(ship: ShipId) -> BTreeSet<ShipId> {
        let mut recipients: BTreeSet<ShipId> = BTreeSet::new();
        recipients.insert(ship);
        recipients
    }

    fn leave_if_moored(&mut self, ship: ShipId) {
        if let Some((_, island)) = self.islands.iter_mut().find(|(_, island)| island.is_moored(ship)) {
            island.leave_berth(ship);
        }
    }

    fn sink(&mut self, ship: ShipId, by: Option<ShipId>) {
        for state in self.ships.values_mut() {
            // Remove any alliance proposal involving the ship
            if state.proposal == Some(ship) {
                state.proposal = None;
            }
            // Break any alliance involving the ship
            if state.ally == Some(ship) {
                state.ally = None;
            }
        }

        self.leave_if_moored(ship);

        let state = self.ships.get_mut(&ship).expect("Tried to sink a non existent ship");
        state.position = None;
        state.proposal = None;
        state.ally = None;

        let current_round = self.current_round;
        let clues = std::mem::take(&mut state.clues);
        let full = clues.intersection(&self.island_clues).count();
        state.sunk_records = Some((current_round, full));

        if let Some(killer) = by {
            if let Some(killer_state) = self.ships.get_mut(&killer) {
                killer_state.clues.extend(clues.iter().copied());
            }
            self.pending_reports.push(Report {
                to: Self::get_single_recipient(killer),
                event: Event::Inherited { from: ship, clues },
            });
        }

        self.pending_reports.push(Report {
            to: Self::get_single_recipient(ship),
            event: Event::Sunk { ship, by },
        });
        // TODO: Check whether it should be reported as a BreakAlliance Event or just shown in the ShipView
    }

    fn observers(&self, cell: Cell) -> BTreeSet<ShipId> {
        let vision = self.params.vision_range;
        let mut result = BTreeSet::new();

        for (&id, state) in &self.ships {
            // sunk ships see nothing
            let Some(position) = state.position else {
                continue;
            };

            let mut sees = visible(&self.map, position, cell, vision);

            // ally check
            if !sees {
                if let Some(ally) = state.ally {
                    if let Some(ally_position) = self.position_of(ally) {
                        sees = visible(&self.map, ally_position, cell, vision);
                    }
                }
            }

            if sees {
                result.insert(id);
            }
        }

        result
    }

    fn apply_move(&mut self, ship: ShipId, to: Cell) {
        self.leave_if_moored(ship);

        let Some(state) = self.ships.get_mut(&ship) else {
            panic!("Validated a Move action for a non existent ship?");
        };
        state.position = Some(to);

        // Check rocks were struck
        if matches!(self.map.terrain(to), Some(Terrain::Rock)) {
            self.pending_reports.push(Report {
                to: Self::get_single_recipient(ship),
                event: Event::StruckRock { ship },
            });

            // If a rock gets struck, half the ship's hull
            let dmg = self.params.hull_strength.div_ceil(2);
            let state = self.ships.get_mut(&ship).expect("ship has vanished");
            state.hull = state.hull.saturating_sub(dmg);

            if state.hull == 0 {
                self.sink(ship, None);
            }
        }
    }

    fn apply_moor(&mut self, ship: ShipId, island: IslandId) {
        self.leave_if_moored(ship);

        if let Some(target_island) = self.islands.get_mut(&island) {
            target_island.moor(ship);
            self.pending_reports.push(Report {
                to: Self::get_single_recipient(ship),
                event: Event::Moored { island },
            });
        } else {
            panic!("Validated Moor Action has a non existing target");
        }
    }

    fn apply_ask_clue(&mut self, ship: ShipId) {
        if let Some((island_id, island)) = self.islands.iter_mut().find(|(_, island)| island.is_moored(ship)) {
            let answer = island.ask_clue(ship);
            if let IslandResponse::Respond(clue) = &answer {
                if let Some(state) = self.ships.get_mut(&ship) {
                    state.clues.insert(*clue);
                }
            }
            self.pending_reports.push(Report {
                to: Self::get_single_recipient(ship),
                event: Event::Answered {
                    island: *island_id,
                    answer,
                },
            });
        } else {
            panic!("Validated AskClue Action has a non existing target");
        }
    }

    fn apply_bombard(&mut self, ship: ShipId, target: ShipId) {
        let Some(target_position) = self.position_of(target) else {
            panic!("Validated Bombard action has a sunk or non-existing target");
        };

        let mut witnesses = self.observers(target_position);
        witnesses.insert(target);
        self.pending_reports.push(Report {
            to: witnesses,
            event: Event::Fired { by: ship, target },
        });

        let Some(target_state) = self.ships.get_mut(&target) else {
            panic!("Target ship does not exist")
        };
        let dmg = self.params.bombard_damage;
        target_state.hull = target_state.hull.saturating_sub(dmg);
        let hull_left = target_state.hull;

        self.pending_reports.push(Report {
            to: Self::get_single_recipient(ship),
            event: Event::Hit { target, hull_left },
        });

        if hull_left == 0 {
            self.sink(target, Some(ship));
        }
    }

    fn apply_accept_alliance(&mut self, ship: ShipId, proposer: ShipId) {
        // proposals are consumed
        if let Some(state) = self.ships.get_mut(&proposer) {
            state.proposal = None;
            state.ally = Some(ship);
        }

        if let Some(state) = self.ships.get_mut(&ship) {
            state.proposal = None;
            state.ally = Some(proposer);
        }

        self.pending_reports.push(Report {
            to: Self::get_broadcast(),
            event: Event::AllianceFormed {
                proposer,
                accepter: ship,
            },
        });
    }

    fn apply_break_alliance(&mut self, ship: ShipId) {
        let former_ally = self.ships.get_mut(&ship).and_then(|s| s.ally.take());

        let Some(former_ally) = former_ally else {
            panic!("Ship was never allied in the first place");
        };

        if let Some(state) = self.ships.get_mut(&former_ally) {
            state.ally = None;
        }

        self.pending_reports.push(Report {
            to: Self::get_broadcast(),
            event: Event::AllianceBroken {
                by: ship,
                with: former_ally,
            },
        });
    }

    fn apply_declare(&mut self, ship: ShipId) {
        let Some(position) = self.position_of(ship) else {
            panic!("Non-existing or sunk ship tried to declare");
        };

        if let Some(state) = self.ships.get_mut(&ship) {
            state.declarations.push(position);
        }

        self.pending_reports.push(Report {
            to: Self::get_broadcast(),
            event: Event::Declared { ship, cell: position },
        });

        if position == self.treasure_cell {
            self.outcome = Some(Outcome::Declared {
                winner: ship,
                treasure: position,
            });
        }
    }

    fn apply_propose_alliance(&mut self, ship: ShipId, to: ShipId) {
        if let Some(state) = self.ships.get_mut(&ship) {
            state.proposal = Some(to);
        }
    }

    // Position of a ship afloat, None if sunk
    fn position_of(&self, id: ShipId) -> Option<Cell> {
        self.ships.get(&id).and_then(|s| s.position)
    }

    fn positions_map(&self) -> BTreeMap<ShipId, Option<Cell>> {
        let mut map = BTreeMap::new();
        for (id, state) in &self.ships {
            map.insert(*id, state.position);
        }
        map
    }

    fn alliances_map(&self) -> BTreeMap<ShipId, ShipId> {
        let mut map = BTreeMap::new();
        for (id, state) in &self.ships {
            if let Some(ally) = state.ally {
                map.insert(*id, ally);
            }
        }
        map
    }

    fn proposals_map(&self) -> BTreeMap<ShipId, ShipId> {
        let mut map = BTreeMap::new();
        for (id, state) in &self.ships {
            if let Some(target) = state.proposal {
                map.insert(*id, target);
            }
        }
        map
    }

    fn status_of(&self, ship: ShipId) -> Option<ShipStatus> {
        let state = self.ships.get(&ship)?;

        if let Some((sunk_round, full)) = state.sunk_records {
            return Some(ShipStatus::Sunk {
                sunk_round,
                full_strength_clues_at_sinking: full,
            });
        }

        Some(ShipStatus::Afloat {
            position: state.position?,
            hull: state.hull,
            moored: self.islands.values().any(|i| i.is_moored(ship)),
            ally: state.ally,
            owned_clues: state.clues.clone(),
        })
    }

    fn ranking(&self) -> [ShipStanding; 6] {
        let mut ranking = [0, 1, 2, 3, 4, 5].map(|i| self.standing(ShipId(i)));
        ranking.sort_by_key(|s| (std::cmp::Reverse(s.full_clues), s.ship));
        ranking
    }

    fn standing(&self, ship: ShipId) -> ShipStanding {
        let state = &self.ships[&ship];

        if let Some((round, count)) = state.sunk_records {
            return ShipStanding {
                ship,
                full_clues: u8::try_from(count).unwrap_or(u8::MAX),
                sunk_round: Some(round),
            };
        }

        let count = state.clues.intersection(&self.island_clues).count();

        ShipStanding {
            ship,
            full_clues: u8::try_from(count).unwrap_or(u8::MAX),
            sunk_round: None,
        }
    }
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

        let mut initial_ship_positions: BTreeMap<ShipId, Option<Cell>> = BTreeMap::new();
        let mut initial_ship_hulls: BTreeMap<ShipId, u32> = BTreeMap::new();

        // Clippy suggestion, it works :/
        for (ship_id, corner) in (0_u8..).zip(current.corners()) {
            initial_ship_positions.insert(ShipId(ship_id), Some(corner));
            initial_ship_hulls.insert(ShipId(ship_id), params.hull_strength);
        }

        let weather_seed = rng.next_u64();

        let mut ships: BTreeMap<ShipId, ShipState> = BTreeMap::new();
        let corners = current.corners();
        for (i, corner) in corners.iter().enumerate() {
            let ship_id = ShipId(u8::try_from(i).unwrap());
            ships.insert(ship_id, ShipState::new(*corner, params.hull_strength));
        }

        Ok(Self {
            params: *params,
            map: current,
            treasure_cell,
            islands,
            weather_seed,
            outcome: None,
            current_round: 1,
            ships,
            island_clues: BTreeSet::new(),
            pending_reports: Vec::new(),
        })
    }

    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection> {
        let positions = self.positions_map();
        let alliances = self.alliances_map();
        let proposals = self.proposals_map();

        if self.position_of(ship).is_none() {
            return Err(Rejection::TargetHasSunk);
        }
        match action {
            Action::Move { to } => {
                let wind_dir = wind_at(self.weather_seed, self.current_round);
                validate_move(ship, &positions, *to, &self.map, wind_dir)?;
            }
            Action::Moor { island } => {
                validate_moor(ship, &positions, *island, &self.map, &self.islands)?;
            }
            Action::AskClue => {
                validate_ask_clue(ship, &self.islands)?;
            }
            Action::Bombard { target } => {
                validate_bombard(ship, &positions, *target, &self.map, &self.params)?;
            }
            Action::ProposeAlliance { to } => {
                validate_propose_alliance(ship, &alliances, *to, &positions)?;
            }
            Action::AcceptAlliance { proposer } => {
                validate_accept_alliance(ship, &alliances, &proposals, *proposer)?;
            }
            Action::BreakAlliance => {
                validate_break_alliance(ship, &alliances)?;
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
                self.apply_move(ship, to);
            }
            // Possible reports: Moored
            Action::Moor { island } => {
                self.apply_moor(ship, island);
            }
            // Possible reports: Answered
            Action::AskClue => {
                self.apply_ask_clue(ship);
            }
            // Possible reports: Fired, Hit, Miss, Sunk
            Action::Bombard { target } => {
                self.apply_bombard(ship, target);
            }
            // Possible reports:
            // ISSUE: Missing Event type for communicating that there's an incoming proposal, an Event would go stale though,
            // so the best solution would be to convey this info inside ShipView.
            Action::ProposeAlliance { to } => {
                self.apply_propose_alliance(ship, to);
            }
            // Possible reports: AllianceFormed
            // Alliances are public, so everybody gets notified
            Action::AcceptAlliance { proposer } => {
                self.apply_accept_alliance(ship, proposer);
            }
            // Possible reports: AllianceBroken
            // Alliances are public, so everybody get notified
            Action::BreakAlliance => {
                self.apply_break_alliance(ship);
            }
            // Possible reports: Declared
            // Declarations are public
            Action::Declare => {
                self.apply_declare(ship);
            }
            Action::Hold => {}
            _ => {
                panic!("Unsupported action type");
            }
        }
    }

    fn advance_round(&mut self) -> Vec<Report> {
        // Dispatch pending_reports and emptying the pending_reports buffer
        // Call advance_round on every Island
        // Call services for every moored ship
        // Increment current_round field
        let mut pending_reports = std::mem::take(&mut self.pending_reports);

        if self.outcome.is_some() {
            return pending_reports;
        }

        self.current_round += 1;

        // Give every island its turn
        for (&island_id, island) in &mut self.islands {
            island.round_advance(self.current_round.clone());

            for ship in (0u8..6).map(ShipId) {
                if !island.is_moored(ship) {
                    continue;
                }

                if let OptionalServiceResponse::Accepted(points) = island.repair_hull(ship)
                    && let Some(state) = self.ships.get_mut(&ship)
                {
                    let healed = state.hull.saturating_add(points).min(self.params.hull_strength);
                    if healed > state.hull {
                        state.hull = healed;
                        pending_reports.push(Report {
                            to: Self::get_single_recipient(ship),
                            event: Event::Repaired {
                                island: island_id,
                                hull: healed,
                            },
                        });
                    }
                }

                if let OptionalServiceResponse::Accepted(history) = island.ask_history(ship) {
                    pending_reports.push(Report {
                        to: Self::get_single_recipient(ship),
                        event: Event::Visitors {
                            island: island_id,
                            visits: history,
                        },
                    });
                }
            }
        }

        // Check whether all ships are sunk
        let all_sunken = (0u8..=5).all(|i| self.is_sunken(ShipId(i)));

        // Check whether the game has ended
        if all_sunken {
            self.outcome = Some(Outcome::AllSunk {
                ranking: self.ranking(),
            });
        } else if self.current_round > self.params.round_cap {
            self.outcome = Some(Outcome::RoundCap {
                ranking: self.ranking(),
            });
        }

        pending_reports
    }

    fn view_for(&self, ship: ShipId) -> Option<ShipView> {
        let status = self.status_of(ship)?;
        let vision = self.params.vision_range;

        let positions = match status {
            ShipStatus::Afloat { position, ally, .. } => {
                let own = position;
                let ally = ally;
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
        let positions = ShipInformation::from_fn(|id| self.position_of(id));
        let views = ShipInformation::from_fn(|id| self.view_for(id));

        SpectatorView {
            ship_position: Box::new(positions),
            ship_views: Box::new(views),
            // BUG: Possible bug that might get the empty vector
            events: self.pending_reports.clone(),
        }
    }

    fn outcome(&self) -> Option<Outcome> {
        self.outcome.clone()
    }

    fn params(&self) -> Params {
        self.params.clone()
    }

    fn map(&self) -> &impl Map {
        // Make the compiler shut up as todo!() does not work in this instance
        // Remove this when merging
        &self.map
    }

    fn weather_seed(&self) -> Seed {
        self.weather_seed.clone()
    }

    fn round(&self) -> Round {
        self.current_round.clone()
    }

    fn is_sunken(&self, ship_id: ShipId) -> bool {
        self.ships.get(&ship_id).is_some_and(|s| s.sunk_records.is_some())
    }

    fn learn(&mut self, to: ShipId, clues: &[Clue]) {
        if let Some(state) = self.ships.get_mut(&to) {
            if state.position.is_some() {
                for clue in clues {
                    state.clues.insert(*clue);
                }
            }
        }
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
