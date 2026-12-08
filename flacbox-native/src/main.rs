#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../src-tauri/src/audio.rs"]
mod audio;
#[path = "../../src-tauri/src/bitperfect.rs"]
mod bitperfect;
mod desktop_media;
mod library_store;
mod library_watcher;
mod ui;

use std::path::PathBuf;

use audio::AudioEngine;
use ui::{app_shell::FlacBoxApp, theme::apply_figcraft_theme};

#[cfg(unix)]
pub fn ipc_socket_path() -> PathBuf {
    let user = std::env::var("USER").unwrap_or_else(|_| "default".to_string());
    let sanitized: String = user
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    PathBuf::from(format!("/tmp/flacbox-{sanitized}.sock"))
}

fn collect_cli_audio_paths() -> Vec<String> {
    let cwd = std::env::current_dir().ok();
    std::env::args()
        .skip(1)
        .filter(|arg| !arg.starts_with('-'))
        .filter_map(|arg| {
            let p = PathBuf::from(&arg);
            let abs = if p.is_absolute() {
                p
            } else if let Some(ref base) = cwd {
                base.join(&p)
            } else {
                p
            };
            let resolved = std::fs::canonicalize(&abs).unwrap_or(abs);
            if resolved.is_file() {
                Some(resolved.to_string_lossy().to_string())
            } else {
                None
            }
        })
        .collect()
}

fn main() -> eframe::Result<()> {
    let initial_files = collect_cli_audio_paths();

    #[cfg(unix)]
    let ipc_listener = {
        use std::io::Write;
        use std::os::unix::net::{UnixListener, UnixStream};

        let sock_path = ipc_socket_path();
        if let Ok(mut stream) = UnixStream::connect(&sock_path) {
            let _ = writeln!(stream, "RAISE");
            for file in &initial_files {
                let _ = writeln!(stream, "OPEN:{file}");
            }
            let _ = stream.flush();
            return Ok(());
        }
        if sock_path.exists() {
            let _ = std::fs::remove_file(&sock_path);
        }
        UnixListener::bind(&sock_path).ok()
    };

    #[cfg(not(unix))]
    let ipc_listener: Option<()> = None;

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
            Ok(Box::new(FlacBoxApp::new(cc, audio, ipc_listener, initial_files)))
        }),
    )
}
