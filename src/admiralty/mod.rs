mod admiralty_helpers;
pub mod event_handler;
mod keyed_btree_map;
mod logging_helper;
mod poste_italiane;
mod ship_round_processor;
mod ship_view_generator;

use crate::admiralty::poste_italiane::PosteItaliane;
use crate::admiralty::ship_round_processor::Chart;
use geometry::DefaultMap;
use logging::{Fields, GameScope, LogContext, Source, info};
use messages::api::generate_all_channel_managers;
use messages::harness_prelude::{
    Action, AdmiraltyMessageManager, AdmiraltyToShip, CartographerToAdmiralty, CommsOutcome, Letter,
    ShipChannelManager, ShipMessageManager, ShipToAdmiralty,
};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use shared::{Params, Round, Seed, ShipId, TurnMode, TurnToken};
use shiptrait::ship_trait::ShipTrait;
use std::collections::{BTreeMap, BTreeSet};
use std::thread;
use std::time::Duration;
use views::ShipStatus;

const CHANNEL_CAPACITY: usize = 16;
const DEFAULT_WAIT_MS: u64 = 1000;

#[deprecated(note = "Change to group ship")]
pub struct DummyShip {
    channel_manager: ShipChannelManager<DefaultMap>,
    id: ShipId,
}

impl DummyShip {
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

impl ShipTrait<DefaultMap> for DummyShip {
    fn new(channels: ShipChannelManager<DefaultMap>) -> Self {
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

pub struct Admiralty {
    mode: TurnMode,
    params: Params,
    game_seed: Seed,
    round_deadline: u32,
    paused: bool,
    step: bool,
    statuses: BTreeMap<ShipId, ShipStatus>,
    chart: Chart,
    expired: BTreeSet<ShipId>,
    round: Round,
    poste: PosteItaliane,
    round_tokens: BTreeMap<ShipId, TurnToken>,
    rng: StdRng,
}

impl Admiralty {
    // Creates the admiralty and setups the game
    pub fn new(mode: TurnMode, params: Params, game_seed: Seed) -> Self {
        Self {
            mode,
            params,
            game_seed,
            round_deadline: params.round_deadline_ms,
            paused: false,
            step: false,
            statuses: BTreeMap::new(),
            chart: Chart::generate(game_seed, &params).unwrap(),
            expired: BTreeSet::new(),
            round: 1,
            poste: PosteItaliane::new(),
            round_tokens: BTreeMap::new(),
            rng: StdRng::seed_from_u64(game_seed),
        }
    }

    // Create the ships (ships will be hardcoded in)
    // Create the map
    // Start the threads
    pub fn start_game(mut self) {
        let mut game_rng = StdRng::seed_from_u64(self.game_seed);
        let weather_seed = game_rng.next_u64();
        let mut gamescope = GameScope::new();

        // TODO: Get the cartographer channels to the cartographer
        let (mut admiralty, ship_channels, cartographer) =
            generate_all_channel_managers::<DefaultMap>(CHANNEL_CAPACITY);

        // Start all the ships
        self.start_all_ships(ship_channels, &mut admiralty, weather_seed, self.chart.map());

        // TODO: Aspettare che tutte le ship ricevano i welcome prima di inviare i roundOpen
        // Game runner, ship listener (could be outside thread)
        loop {
            // Read and process all accumulated cartographer messages
            while let CommsOutcome::Success(Some(msg)) = admiralty.try_receive_from_cartographer() {
                self.process_cartographer_message(msg);
            }

            // Only process actions if the admiralty is not paused
            if !self.paused && !self.step {
                let mut round_events = BTreeMap::new();
                let mut round_rejections = BTreeMap::new();
                let mut round_scope = gamescope.round(self.round);

                match self.mode {
                    TurnMode::Sequential => self.sequential_mode(
                        &mut admiralty,
                        &mut round_events,
                        &mut round_rejections,
                        &mut round_scope,
                    ),
                    TurnMode::Simultaneous => self.simultaneous_mode(
                        &mut admiralty,
                        &mut round_events,
                        &mut round_rejections,
                        &mut round_scope,
                    ),
                }

                // Clear the expired list and set all expired ship actions to Hold
                while let Some(ship) = self.expired.pop_first() {
                    let evaluated = self.process_ship_actions(ship, Action::Hold);

                    self.log_ship_action_result(
                        evaluated,
                        ship,
                        &mut round_events,
                        &mut round_rejections,
                        &mut round_scope,
                    );
                }

                self.send_round_results(&mut admiralty, round_events, round_rejections);

                self.round += 1;
                self.step = false;

                // TODO: Remove
                if self.round == 4 {
                    break;
                }
            } else {
                while let CommsOutcome::Success(Some(x)) = admiralty.wait_receive_from_cartographer() {
                    match x {
                        CartographerToAdmiralty::Resume | CartographerToAdmiralty::Step => {
                            self.process_cartographer_message(x);

                            // Exit the while loop
                            break;
                        }
                        _ => self.process_cartographer_message(x),
                    }
                }
            }

            thread::sleep(Duration::from_millis(DEFAULT_WAIT_MS));
        }
    }
}
