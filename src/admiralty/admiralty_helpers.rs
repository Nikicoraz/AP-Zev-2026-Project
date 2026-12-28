use crate::admiralty::dummy_ship::DummyShip;
use crate::admiralty::logging::fields_from_action;
use crate::admiralty::{Admiralty, ZevGameMap};
use conformance::Chart;
use logging::{LogContext, RoundScope, Source};
use messages::harness_prelude::AdmiraltyToShip::Welcome;
use messages::harness_prelude::{
    Action, AdmiraltyChannelManager, AdmiraltyMessageManager, AdmiraltyToShip, CartographerToAdmiralty, EndReason,
    Outcome, ShipChannelManager, ShipToAdmiralty,
};
use shared::{Round, Seed, ShipId, TurnToken};
use shiptrait::ship_trait::ShipTrait;
use std::collections::BTreeMap;
use std::thread;
use views::{Rejection, RoundError, ShipStatus};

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

    pub(super) fn process_ship_message(&mut self, id: ShipId, msg: ShipToAdmiralty) -> Result<(), (Action, Rejection)> {
        let ShipToAdmiralty::Submit {
            round,
            token,
            action,
            outbox,
        } = msg;

        self.round_and_token_check(token, round, id)
            .map_err(|_| (action, Rejection::RoundError))?;

        // TODO: Should the ship play hold if the mail is rejected? Like this it does
        self.poste
            .add_letter_vec(id, self.round, outbox)
            .map_err(|_| (action, Rejection::MailRefused))?;

        self.process_ship_actions(id, action)
    }

    // If there's a rejection, it returns it and the action that caused it for logging purposes
    pub(super) fn process_ship_actions(&mut self, ship_id: ShipId, action: Action) -> Result<(), (Action, Rejection)> {
        // Propagate the rejection upwards
        let validated = self.chart.validate(ship_id, &action).map_err(|e| (action, e))?;

        // Once an action is validated it can be applied
        self.chart.apply(validated);
        Ok(())
    }

    pub(super) fn log_ship_action_result(
        &mut self,
        result: Result<(), (Action, Rejection)>,
        id: ShipId,
        rejections: &mut BTreeMap<ShipId, Rejection>,
        log: &mut RoundScope,
    ) {
        match result {
            Ok(_) => log.accepted(),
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
        &self,
        mut ship_channels: BTreeMap<ShipId, ShipChannelManager<ZevGameMap>>,
        admiralty: &mut AdmiraltyChannelManager<ZevGameMap>,
        weather_seed: Seed,
    ) {
        // TODO: Change how the ships are created to all the ships. (ShipTrait is not dyn compatible FML)
        let mut ships: Vec<DummyShip<ZevGameMap>> = ShipId::ALL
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

            admiralty.send_to_ship(
                id,
                Welcome {
                    params: self.params,
                    ship: ShipId(i),
                    roster: ShipId::ALL.to_vec(),
                    weather_seed,
                    map: self.chart.map().clone(),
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

    fn reason_from_outcome(outcome: &Outcome) -> EndReason {
        match outcome {
            Outcome::Declared { .. } => EndReason::Declared,
            Outcome::RoundCap { .. } => EndReason::RoundCap,
            Outcome::AllSunk { .. } => EndReason::Sunk,
            _ => panic!("EndReason not implemented"),
        }
    }
    pub(super) fn send_gameover(&self, admiralty: &mut AdmiraltyChannelManager<ZevGameMap>, outcome: Outcome) {
        for id in ShipId::ALL {
            admiralty.send_to_ship(
                id,
                AdmiraltyToShip::GameOver {
                    outcome: Some(outcome.clone()),
                    round: self.round,
                    reason: Self::reason_from_outcome(&outcome),
                },
            );
        }
    }
}
