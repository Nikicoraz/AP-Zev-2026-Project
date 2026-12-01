#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

mod cartographer;
mod chart;
mod dummy_island;

fn main() {
    cartographer::main();
}
