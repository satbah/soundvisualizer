mod app;
mod audio;
mod plugins;
mod visuals;
mod web_ui;

use app::VisualizerApp;
use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: String::from("soundvisualizer"),
        window_width: 1600,
        window_height: 900,
        fullscreen: false,
        sample_count: 4,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = VisualizerApp::bootstrap();

    loop {
        if !app.update(get_frame_time()) {
            break;
        }
        app.draw();
        next_frame().await;
    }
}
