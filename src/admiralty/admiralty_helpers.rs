use crate::admiralty::logging_helper::fields_from_action;
use crate::admiralty::{Admiralty, DummyShip};
use geometry::{DefaultMap, Map};
use logging::{LogContext, RoundScope, Source};
use messages::harness_prelude::AdmiraltyToShip::Welcome;
use messages::harness_prelude::{
    Action, AdmiraltyChannelManager, AdmiraltyMessageManager, CartographerToAdmiralty, ShipChannelManager,
    ShipToAdmiralty,
};
use shared::{Round, Seed, ShipId, TurnToken};
use shiptrait::ship_trait::ShipTrait;
use std::collections::{BTreeMap, BTreeSet};
use std::thread;
use views::{Event, Rejection, RoundError, ShipStatus};

impl Admiralty {
    pub(super) fn process_cartographer_message(&mut self, msg: CartographerToAdmiralty) {
        match msg {
            CartographerToAdmiralty::Pause => {
                self.paused = true;
            }
            CartographerToAdmiralty::Resume => {
                self.paused = false;
            }
            CartographerToAdmiralty::Step => {
                self.paused = true;
                self.step = true;
            }
            CartographerToAdmiralty::SetMode { mode } => {
                self.mode = mode;
            }
            CartographerToAdmiralty::SetDeadline { deadline_ms } => {
                self.round_deadline = deadline_ms;
            }
            CartographerToAdmiralty::ExpireTurn { ship } => {
                self.expired.insert(ship);
            }
            CartographerToAdmiralty::Dump => {}
        }
    }

    fn round_and_token_check(&mut self, token: TurnToken, round: Round, id: ShipId) -> Result<(), RoundError> {
        if round != self.round {
            return Err(RoundError::WrongRound { open: self.round });
        }

        // TODO: if token was not saved maybe panic!()
        if let Some(stored_token) = self.round_tokens.remove(&id) {
            if stored_token != token {
                return Err(RoundError::StaleToken);
            }
        }

        Ok(())
    }

    pub(super) fn process_ship_success(
        &mut self,
        id: ShipId,
        msg: ShipToAdmiralty,
    ) -> Result<BTreeMap<ShipId, Vec<Event>>, (Action, Rejection)> {
        let ShipToAdmiralty::Submit {
            round,
            token,
            action,
            outbox,
        } = msg;

        self.round_and_token_check(token, round, id)
            .map_err(|_| (action, Rejection::RoundError))?;

        // TODO: Should the ship play hold if the mail is rejected?
        self.poste
            .add_letter_vec(id, self.round, outbox)
            .map_err(|_| (action, Rejection::MailRefused))?;

        self.process_ship_actions(id, action)
    }

    pub(super) fn process_ship_actions(
        &mut self,
        ship_id: ShipId,
        action: Action,
    ) -> Result<BTreeMap<ShipId, Vec<Event>>, (Action, Rejection)> {
        // TODO: return a result with the new ship state or change the staus inside self...

        // TODO: The result of the action should be sent to the ship
        let validated = self.chart.validate(ship_id, &action).map_err(|e| (action, e))?;
        self.chart.apply(validated);

        Ok(self.generate_events_from_actions(ship_id, action))
        // match self.chart.validate(ship_id, &action) {
        //     Ok(validated) => {
        //         self.chart.apply(validated);
        //         // TODO: add events to the vec
        //         log.accepted();
        //     }
        //     Err(e) => {
        //
        //         log.rejected(
        //             LogContext {
        //                 round: Some(self.round),
        //                 source: Source::Admiralty,
        //                 dir: None,
        //                 ship: Some(ship_id),
        //             },
        //             fields_from_action(&action, ship_id, &self),
        //         )
        //     }
        // }
    }

    pub(super) fn log_ship_action_result(
        &mut self,
        result: Result<BTreeMap<ShipId, Vec<Event>>, (Action, Rejection)>,
        id: ShipId,
        events: &mut BTreeMap<ShipId, Vec<Event>>,
        rejections: &mut BTreeMap<ShipId, Rejection>,
        log: &mut RoundScope,
    ) {
        match result {
            Ok(resulting_events) => {
                log.accepted();
                for (id, resulting_events) in resulting_events {
                    events.entry(id).or_insert(Vec::new()).extend(resulting_events);
                }
            }
            Err((action, rejection)) => {
                rejections.insert(id, rejection);
                log.rejected(
                    LogContext {
                        round: Some(self.round),
                        source: Source::Admiralty,
                        dir: None,
                        ship: Some(id),
                    },
                    fields_from_action(action, id, rejection, &self),
                )
            }
        }
    }

    pub(super) fn start_all_ships(
        &mut self,
        mut ship_channels: BTreeMap<ShipId, ShipChannelManager<DefaultMap>>,
        admiralty: &mut AdmiraltyChannelManager<DefaultMap>,
        weather_seed: Seed,
        map: DefaultMap,
    ) {
        // TODO: Change how the ships are created to all the ships. (ShipTrait is not dyn compatible FML)
        let mut ships: Vec<DummyShip> = ShipId::ALL
            .map(|x| {
                ship_channels
                    .remove(&x)
                    .expect(&format!("Channel for ship {:?} does not exist", x))
            })
            .map(|channel| DummyShip::new(channel))
            .into_iter()
            .collect();

        // Current ship id
        let mut i: u8 = 0;

        while let Some(mut ship) = ships.pop() {
            thread::spawn(move || ship.run());
            let id = ShipId(i);

            // TODO: Change map to the one generated by the chart
            admiralty.send_to_ship(
                id,
                Welcome {
                    params: self.params,
                    ship: ShipId(i),
                    roster: ShipId::ALL.to_vec(),
                    weather_seed,
                    map: map.clone(),
                },
            );

            self.statuses.insert(
                id,
                ShipStatus::Afloat {
                    ally: None,
                    hull: self.params.hull_strength,
                    moored: false,
                    owned_clues: BTreeSet::new(),
                    position: *map
                        .corners()
                        .get(i as usize)
                        .expect(format!("Cannot find corner for ship {}", i).as_str()),
                },
            );

            i += 1;
        }
    }

    pub(super) fn get_status_or_panic(&self, id: ShipId) -> &ShipStatus {
        self.statuses.get(&id).expect("Ship not registered")
    }

    pub(super) fn get_status_mut_or_panic(&mut self, id: ShipId) -> &mut ShipStatus {
        self.statuses.get_mut(&id).expect("Ship not registered")
    }
}
