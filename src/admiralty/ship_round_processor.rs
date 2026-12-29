use crate::admiralty::Admiralty;
use crate::admiralty::logging::EMPTY_FIELDS;
use conformance::Chart;
use geometry::Map;
use logging::{Dir, LogContext, RoundScope, Source, warn};
use messages::harness_prelude::AdmiraltyToShip::{GameOver, RoundOpen, RoundResult};
use messages::harness_prelude::{
    Action, AdmiraltyChannelManager, AdmiraltyMessageManager, CommsOutcome, EndReason, Outcome,
};
use rand::Rng;
use shared::{ShipId, TurnToken};
use std::collections::{BTreeMap, BTreeSet};
use views::{Event, Rejection};

impl Admiralty {
    /// Can panic if the [`ShipId`] does not have a view inside [`Chart`]
    pub(super) fn send_new_round_to_ship<T: Map + Clone + PartialEq + Send>(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<T>,
        id: ShipId,
    ) {
        let view = self
            .chart
            .view_for(id)
            .unwrap_or_else(|| panic!("Cannot get view for ship {id:?}"));

        // Generate a new random turn token
        let turn_token = TurnToken::new(self.rng.next_u64());
        self.round_tokens.insert(id, turn_token.clone());

        admiralty.send_to_ship(
            id,
            RoundOpen {
                round: self.round,
                deadline_ms: self.params.round_deadline_ms,
                token: turn_token,
                view,
            },
        );
    }

    pub(super) fn simultaneous_mode<T: Map + Clone + Send + PartialEq>(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<T>,
        conflict_order: [ShipId; 6],
        rejections: &mut BTreeMap<ShipId, Rejection>,
        log: &mut RoundScope,
    ) {
        // Open the round
        for id in ShipId::ALL {
            if !self.expired.contains(&id) && !self.sunk.contains(&id) {
                self.send_new_round_to_ship(admiralty, id);
            }
        }

        // Receive all actions
        for id in conflict_order {
            if !self.expired.contains(&id) && !self.sunk.contains(&id) {
                self.receive_round_result_from_ship(admiralty, id, rejections, log);
            }
        }
    }

    pub(super) fn sequential_mode<T: Map + Clone + PartialEq + Send>(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<T>,
        conflict_order: [ShipId; 6],
        rejections: &mut BTreeMap<ShipId, Rejection>,
        log: &mut RoundScope,
    ) {
        for id in conflict_order {
            if !self.expired.contains(&id) && !self.sunk.contains(&id) {
                self.send_new_round_to_ship(admiralty, id);
                self.receive_round_result_from_ship(admiralty, id, rejections, log);
            }
        }
    }

    /// Could panic if the communication channel is full, but should never happen
    pub(super) fn receive_round_result_from_ship<T: Map + Clone + PartialEq + Send>(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<T>,
        id: ShipId,
        rejections: &mut BTreeMap<ShipId, Rejection>,
        log: &mut RoundScope,
    ) {
        match admiralty.receive_from_ship(id) {
            CommsOutcome::Success(msg) => {
                if let Some(msg) = msg {
                    let evaluated = self.process_ship_message(id, msg);
                    self.log_ship_action_result(evaluated, id, rejections, log);
                } else {
                    warn(
                        LogContext {
                            round: Some(self.round),
                            source: Source::Admiralty,
                            dir: Some(Dir::Recv),
                            ship: Some(id),
                        },
                        EMPTY_FIELDS,
                        format!("Success ship message {msg:?} is none"),
                    );
                }
            }
            CommsOutcome::Full => {
                panic!("The communication channel should never be full")
            }
            CommsOutcome::TimeOut => {
                let evaluated = self.process_ship_action(id, Action::Hold);
                self.log_ship_action_result(evaluated, id, rejections, log);
                log.deadline_missed(LogContext {
                    round: Some(self.round),
                    source: Source::Admiralty,
                    dir: Some(Dir::Recv),
                    ship: Some(id),
                });
            }
            CommsOutcome::NonExistent => warn(
                LogContext {
                    round: Some(self.round),
                    ship: Some(id),
                    dir: Some(Dir::Recv),
                    source: Source::Admiralty,
                },
                EMPTY_FIELDS,
                "Ship is still afloat but closed communication channel with admiralty",
            ),
        }
    }

    // The events and rejections of the current round are consumed at the end
    pub(super) fn send_round_results<T: Map + Clone + PartialEq + Send>(
        &mut self,
        admiralty: &mut AdmiraltyChannelManager<T>,
        mut rejections: BTreeMap<ShipId, Rejection>,
    ) {
        let reports = self.chart.advance_round();
        let mut sunk = BTreeSet::new();
        let mut correctly_declared = false;

        // Convert Vec<Report> -> BTreeMap<ShipId, Vec<Events>>
        let mut event_map = reports.iter().fold(BTreeMap::new(), |mut acc, report| {
            report.to.iter().for_each(|to| {
                acc.entry(*to).or_insert(Vec::new()).push(report.event.clone());
                match report.event {
                    Event::Sunk { ship, .. } => {
                        sunk.insert(ship);
                    }
                    Event::Declared { .. } => {
                        if let Some(Outcome::Declared { .. }) = self.chart.outcome() {
                            // From the protocol: Immediately after a correct Treasure declaration every Action processing
                            // stops and the game ends, declaring the winner
                            correctly_declared = true;
                        }
                    }
                    _ => {}
                }
            });
            acc
        });

        if correctly_declared {
            return;
        }

        for id in ShipId::ALL {
            if sunk.contains(&id) {
                admiralty.send_to_ship(
                    id,
                    GameOver {
                        outcome: None,
                        round: self.round,
                        reason: EndReason::Sunk,
                    },
                );
            } else {
                admiralty.send_to_ship(
                    id,
                    RoundResult {
                        round: self.round,
                        events: event_map.remove(&id).unwrap_or_default(),
                        inbox: self.mail.get_letters(id),
                        rejected: rejections.remove(&id),
                    },
                );
            }
        }
    }
}
