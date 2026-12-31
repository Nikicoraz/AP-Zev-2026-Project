mod application;
mod interface;
mod rendering;

use geometry::DefaultMap;
use macroquad::prelude::{Conf, next_frame};
use shared::{Params, Seed};

use application::AppState;
use rendering::Renderer;

pub struct Setup {
    pub params: Params,
    pub map: DefaultMap,
    pub weather_seed: Seed,
}

pub fn launch(setup: Setup) {
    let conf = Conf {
        window_title: "Cartographer".to_owned(),
        window_width: 800,
        window_height: 800,
        window_resizable: true,
        high_dpi: true,
        sample_count: 4,
        ..Conf::default()
    };
    macroquad::Window::from_config(conf, run(setup));
}

async fn run(setup: Setup) {
    let mut state = AppState::new(setup.params, setup.map, setup.weather_seed);
    let mut renderer = Renderer::new(&state.world);

    loop {
        renderer.update_camera();
        renderer.draw(&state);
        for action in interface::draw(&state) {
            state.apply(&action);
        }
        next_frame().await;
    }
}
