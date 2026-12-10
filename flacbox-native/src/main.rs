#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod audio;
mod bitperfect;
mod desktop_media;
mod library_store;
mod library_watcher;
mod ui;

use std::{path::PathBuf, sync::Arc};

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

#[cfg(windows)]
pub fn windows_pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "default".to_string());
    let sanitized: String = user
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    format!(r"\\.\pipe\flacbox-{sanitized}")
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

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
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

    #[cfg(windows)]
    let ipc_listener = {
        use std::io::Write;

        let pipe_name = windows_pipe_name();
        if let Ok(mut pipe) = std::fs::OpenOptions::new().write(true).open(&pipe_name) {
            let _ = writeln!(pipe, "RAISE");
            for file in &initial_files {
                let _ = writeln!(pipe, "OPEN:{file}");
            }
            let _ = pipe.flush();
            return Ok(());
        }
        Some(pipe_name)
    };

    #[cfg(not(any(unix, windows)))]
    let ipc_listener: Option<()> = None;

    let audio = AudioEngine::new();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("FlacBox")
        .with_app_id("flacbox")
        .with_decorations(false)
        .with_transparent(!cfg!(windows))
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([960.0, 640.0]);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    #[cfg(not(windows))]
    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        vsync: false,
        ..Default::default()
    };
    #[cfg(windows)]
    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            present_mode: eframe::wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: Some(1),
            ..Default::default()
        },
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
