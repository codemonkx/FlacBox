#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../src-tauri/src/audio.rs"]
mod audio;
#[path = "../../src-tauri/src/bitperfect.rs"]
mod bitperfect;
mod desktop_media;
mod library_store;
mod ui;

use audio::AudioEngine;
use ui::{app_shell::FlacBoxApp, theme::apply_figcraft_theme};

fn main() -> eframe::Result<()> {
    let audio = AudioEngine::new();
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("FlacBox")
            .with_decorations(false)
            .with_transparent(true)
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 640.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "FlacBox",
        native_options,
        Box::new(move |cc| {
            apply_figcraft_theme(&cc.egui_ctx);
            Ok(Box::new(FlacBoxApp::new(cc, audio)))
        }),
    )
}
