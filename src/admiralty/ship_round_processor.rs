use crate::admiralty::Admiralty;
use crate::admiralty::logging_helper::EMPTY_FIELDS;
use clues::Clue;
use conformance::GenError;
use geometry::{Cell, DefaultMap, Terrain};
use logging::{Dir, LogContext, RoundScope, Source, warn};
use messages::harness_prelude::AdmiraltyToShip::{RoundOpen, RoundResult};
use messages::harness_prelude::{
    Action, AdmiraltyChannelManager, AdmiraltyMessageManager, CommsOutcome, Outcome, ShipToAdmiralty,
};
use shared::{Params, Round, Seed, ShipId, TurnToken};
use std::collections::BTreeMap;
use views::{Event, Rejection, Report, ShipStatus, ShipView, SpectatorView};

#[deprecated(note = "Switch to group chart implementation")]
pub struct Chart {
    map: DefaultMap,
}

#[deprecated(note = "Switch to group chart implementation")]
pub struct ValidatedAction {}

impl Chart {
    pub(crate) fn generate(seed: Seed, params: &Params) -> Result<Self, GenError> {
        Ok(Chart {
            map: DefaultMap::try_new(10, Cell { q: 0, r: 0 }.disc(10).map(|x| (x, Terrain::Clear))).unwrap(),
        })
    }

    pub fn validate(&self, ship: ShipId, action: &Action) -> Result<ValidatedAction, Rejection> {
        Ok(ValidatedAction {})
    }

    pub fn apply(&mut self, action: ValidatedAction) {}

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

    pub fn map(&self) -> DefaultMap {
        self.map.clone()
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

impl Admiralty {
    pub(super) fn simultaneous_mode(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<DefaultMap>,
        events: &mut BTreeMap<ShipId, Vec<Event>>,
        rejections: &mut BTreeMap<ShipId, Rejection>,
        log: &mut RoundScope,
    ) {
        // Open the round
        for id in ShipId::ALL {
            if !self.expired.contains(&id) {
                self.send_new_round_to_ship(admiralty, id);
            }
        }

        // Receive all actions
        for id in ShipId::ALL {
            if !self.expired.contains(&id) {
                self.receive_round_result_from_ship(admiralty, id, events, rejections, log);
            }
        }
    }

    pub(super) fn sequential_mode(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<DefaultMap>,
        events: &mut BTreeMap<ShipId, Vec<Event>>,
        rejections: &mut BTreeMap<ShipId, Rejection>,
        log: &mut RoundScope,
    ) {
        for id in ShipId::ALL {
            if !self.expired.contains(&id) {
                self.send_new_round_to_ship(admiralty, id);
                self.receive_round_result_from_ship(admiralty, id, events, rejections, log);
            }
        }
    }

    pub(super) fn receive_round_result_from_ship(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<DefaultMap>,
        id: ShipId,
        events: &mut BTreeMap<ShipId, Vec<Event>>,
        rejections: &mut BTreeMap<ShipId, Rejection>,
        log: &mut RoundScope,
    ) {
        match admiralty.receive_from_ship(id) {
            CommsOutcome::Success(msg) => {
                if let Some(msg) = msg {
                    match msg {
                        ShipToAdmiralty::Submit {
                            round,
                            action,
                            token,
                            outbox,
                        } => {
                            // TODO: check token if the same as the one of the round open
                            for letter in outbox {
                                self.poste.add_letter(id, self.round, letter);
                            }
                            self.process_ship_actions(id, action, events, rejections, log);
                        }
                    }
                } else {
                    warn(
                        LogContext {
                            round: Some(self.round),
                            source: Source::Admiralty,
                            dir: Some(Dir::Recv),
                            ship: Some(id),
                        },
                        EMPTY_FIELDS,
                        format!("Success ship message {:?} is none", msg),
                    );
                }
            }
            CommsOutcome::Full => {
                panic!("The communication channel should never be full")
            }
            CommsOutcome::TimeOut => {
                self.process_ship_actions(id, Action::Hold, events, rejections, log);
                log.deadline_missed(LogContext {
                    round: Some(self.round),
                    source: Source::Admiralty,
                    dir: Some(Dir::Recv),
                    ship: Some(id),
                });
            }
            CommsOutcome::NonExistent => {
                match self
                    .statuses
                    .get(&id)
                    .expect("Tried to fetch status for non existent ship")
                {
                    ShipStatus::Afloat { .. } => warn(
                        LogContext {
                            round: Some(self.round),
                            ship: Some(id),
                            dir: Some(Dir::Recv),
                            source: Source::Admiralty,
                        },
                        EMPTY_FIELDS,
                        "Ship is still afloat but closed communication channel with admiralty",
                    ),
                    _ => {}
                }
            }
        }
    }

    pub(super) fn send_new_round_to_ship(&mut self, admiralty: &mut AdmiraltyChannelManager<DefaultMap>, id: ShipId) {
        let view = self.generate_ship_view(id);

        // TODO: Also here nonce generation
        admiralty.send_to_ship(
            id,
            RoundOpen {
                round: self.round,
                deadline_ms: self.round_deadline,
                token: TurnToken::new(6),
                view,
            },
        );
    }

    // The events and rejections of the current round are consumed at the end
    pub(super) fn send_round_results(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<DefaultMap>,
        mut events: BTreeMap<ShipId, Vec<Event>>,
        mut rejections: BTreeMap<ShipId, Rejection>,
    ) {
        for id in ShipId::ALL {
            admiralty.send_to_ship(
                id,
                RoundResult {
                    round: self.round,
                    events: events.remove(&id).unwrap_or_default(),
                    inbox: self.poste.get_letters(id),
                    rejected: rejections.remove(&id),
                },
            );
        }
    }
}
