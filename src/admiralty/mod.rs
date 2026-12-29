mod admiralty_helpers;
mod dummy_ship;
mod logging;
mod mail_relay;
mod ship_round_processor;

use crate::admiralty::mail_relay::MailRelay;
use crate::chart::ZevChart;
use conformance::Chart;
use ::logging::GameScope;
use messages::api::generate_all_channel_managers;
use messages::harness_prelude::{Action, AdmiraltyMessageManager, CartographerToAdmiralty, CommsOutcome};
use rand::prelude::SliceRandom;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use shared::{Params, Round, Seed, ShipId, TurnMode, TurnToken};
use shiptrait::ship_trait::ShipTrait;
use std::collections::{BTreeMap, BTreeSet};
use std::thread;
use std::time::Duration;

const CHANNEL_CAPACITY: usize = 16;
const DEFAULT_WAIT_MS: u64 = 1000;
type ZevGameMap = <ZevChart as Chart>::GameMap;

pub struct Admiralty {
    mode: TurnMode,
    params: Params,
    game_seed: Seed,
    rng: StdRng,

    chart: ZevChart,
    round: Round,
    mail: MailRelay,

    paused: bool,
    step: bool,
    expired: BTreeSet<ShipId>,
    sunk: BTreeSet<ShipId>,
    round_tokens: BTreeMap<ShipId, TurnToken>,
}

impl Admiralty {
    // Creates the admiralty and setups the game
    // Can panic if the seed cannot generate a chart
    pub fn new(mode: TurnMode, params: Params, game_seed: Seed) -> Self {
        match ZevChart::generate(game_seed, &params) {
            Ok(chart) => Self {
                paused: false,
                step: false,
                expired: BTreeSet::new(),
                round: 1,
                mail: MailRelay::new(),
                round_tokens: BTreeMap::new(),
                rng: StdRng::seed_from_u64(game_seed),
                sunk: BTreeSet::new(),
                mode,
                params,
                game_seed,
                chart,
            },
            Err(e) => panic!("{:?} while generating chart with seed {}", e, game_seed),
        }
    }

    // Create the ships (ships will be hardcoded in)
    // Create the map
    // Start the threads
    pub fn start_game(mut self) {
        let mut game_rng = StdRng::seed_from_u64(self.game_seed);
        let weather_seed = game_rng.next_u64();

        // Generate the conflict order
        let mut conflict_order = ShipId::ALL;
        conflict_order.shuffle(&mut self.rng);

        // GameScope is the log object which logs the results of the game once it gets deallocated
        let mut gamescope = GameScope::new();

        // TODO: Get the cartographer channels to the cartographer
        let (mut admiralty, ship_channels, cartographer) = generate_all_channel_managers(CHANNEL_CAPACITY);

        // Start all the ships
        self.start_all_ships(ship_channels, &mut admiralty, weather_seed);

        // Main game loop
        loop {
            // Read and process all accumulated cartographer messages
            while let CommsOutcome::Success(Some(msg)) = admiralty.try_receive_from_cartographer() {
                self.process_cartographer_message(msg);
            }

            // Only process actions if the admiralty is not paused
            if !self.paused && !self.step {
                let mut round_rejections = BTreeMap::new();

                // Start a new round for logging
                let mut round_scope = gamescope.round(self.round);

                match self.mode {
                    TurnMode::Sequential => {
                        self.sequential_mode(&mut admiralty, &conflict_order, &mut round_rejections, &mut round_scope)
                    }
                    TurnMode::Simultaneous => {
                        self.simultaneous_mode(&mut admiralty, &conflict_order, &mut round_rejections, &mut round_scope)
                    }
                }

                // Clear the expired list and set all expired ship actions to Hold
                while let Some(ship) = self.expired.pop_first() {
                    let evaluated = self.process_ship_actions(ship, Action::Hold);

                    self.log_ship_action_result(evaluated, ship, &mut round_rejections, &mut round_scope);
                }

                self.send_round_results(&mut admiralty, round_rejections);
                conflict_order.rotate_left(1);

                // If there's an outcome then the game has ended
                if let Some(outcome) = self.chart.outcome() {
                    self.send_gameover(&mut admiralty, outcome);
                    // Exit game loop
                    break;
                }

                self.round += 1;
                self.step = false;
            } else {
                // Wait for the cartographer to unpause
                while let CommsOutcome::Success(Some(x)) = admiralty.wait_receive_from_cartographer() {
                    match x {
                        CartographerToAdmiralty::Resume | CartographerToAdmiralty::Step => {
                            self.process_cartographer_message(x);

                            // Exit the inner while loop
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
