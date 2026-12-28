use geometry::Map;
use logging::{Fields, LogContext, Source, info};
use messages::harness_prelude::{
    Action, AdmiraltyToShip, CommsOutcome, Letter, ShipChannelManager, ShipMessageManager, ShipToAdmiralty,
};
use shared::{ShipId, TurnToken};
use shiptrait::ship_trait::ShipTrait;

#[deprecated(note = "Change to group ship")]
pub struct DummyShip<T: Map + Clone + PartialEq + Send> {
    channel_manager: ShipChannelManager<T>,
    id: ShipId,
}

impl<T: Map + Clone + PartialEq + Send> DummyShip<T> {
    fn process_round(&mut self) {
        let second_message = self.channel_manager.receive_from_admiralty();

        let outbox = if self.id == ShipId(1) {
            vec![Letter {
                to: ShipId(0),
                text: "Ciao".to_string(),
                clues: Vec::new(),
            }]
        } else if self.id == ShipId(3) {
            let letter = Letter {
                to: ShipId(4),
                text: "Ciao2".to_string(),
                clues: Vec::new(),
            };

            vec![letter.clone(), letter.clone(), letter.clone(), letter.clone()]
        } else {
            Vec::new()
        };

        match second_message {
            CommsOutcome::Success(Some(x)) => match x {
                AdmiraltyToShip::RoundOpen { round, token, .. } => {
                    self.channel_manager.send_to_admiralty(ShipToAdmiralty::Submit {
                        round,
                        token: if self.id == ShipId(2) {
                            TurnToken::new(42)
                        } else {
                            token
                        },
                        action: Action::Hold,
                        outbox,
                    });
                }
                _ => {}
            },
            _ => {}
        };

        let round_result = self.channel_manager.receive_from_admiralty();
        match round_result {
            CommsOutcome::Success(msg) => {
                if let Some(AdmiraltyToShip::RoundResult { inbox, .. }) = msg {
                    for letter in inbox {
                        info(
                            LogContext::new(Source::Ship(self.id)),
                            Fields::default(),
                            format!("Received letter {:?}", letter),
                        )
                    }
                }
            }
            _ => {}
        }
    }
}

impl<T: Map + Clone + PartialEq + Send> ShipTrait<T> for DummyShip<T> {
    fn new(channels: ShipChannelManager<T>) -> Self {
        Self {
            channel_manager: channels,
            id: ShipId(0),
        }
    }

    fn run(&mut self) {
        let welcome = self.channel_manager.receive_from_admiralty();
        match welcome {
            CommsOutcome::Success(a) => match a {
                Some(x) => match x {
                    AdmiraltyToShip::Welcome { ship, .. } => self.id = ship,
                    _ => {}
                },
                None => {}
            },
            _ => {}
        }

        let rounds = 3;
        for _ in 0..rounds {
            self.process_round()
        }
    }
}
