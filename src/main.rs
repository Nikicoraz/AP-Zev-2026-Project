#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

use crate::admiralty::Admiralty;
use shared::{Params, TurnMode};

mod admiralty;
mod chart;
mod dummy_island;

fn main() {
    let mut params = Params::default();

    #[cfg(debug_assertions)]
    let log_level = "DEBUG";
    let Params { round_cap, .. } = &mut params;
    *round_cap = 3;

    #[cfg(not(debug_assertions))]
    let log_level = "WARN";

    if let Err(e) = logging::init(log_level) {
        panic!("{e:?}")
    }

    let admiralty = Admiralty::new(TurnMode::Sequential, params, 42);
    admiralty.start_game();
}
