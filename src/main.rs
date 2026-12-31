#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

mod cartographer;
mod chart;

fn main() {
    let seed = rand::random();
    let params = shared::Params::default();
    let generation_result = chart::Chart::generate(seed, &params);
    let chart = match generation_result {
        Ok(returned_chart) => returned_chart,
        Err(chart::GenError::Error(message)) => {
            panic!("{}", message);
        }
    };
    let map: &geometry::DefaultMap = chart.map();

    cartographer::launch(cartographer::Setup {
        params,
        map: map.clone(),
        weather_seed: seed,
    });
}
