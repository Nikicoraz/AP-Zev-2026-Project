#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

use crate::admiralty::Admiralty;
use shared::{Params, TurnMode};

mod admiralty;
mod chart;
mod dummy_island;

fn main() {
    let params = Params::default();

    #[cfg(debug_assertions)]
    let log_level = "DEBUG";

    #[cfg(not(debug_assertions))]
    let log_level = "WARN";

    match logging::init(log_level) {
        Err(e) => panic!("{:?}", e),
        Ok(_) => (),
    }

    let admiralty = Admiralty::new(TurnMode::Sequential, params, 42);
    admiralty.start_game();
}
