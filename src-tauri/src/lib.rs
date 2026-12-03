mod audio;
mod library;
mod tray;
mod mpris;

use audio::{AudioEngine, AudioSnapshot};
use library::{
    cache_stats, clear_cache, load_state, prune_cache, save_state, scan_paths, CacheStats,
    PersistedState, ScanResult,
};
use tauri::{Emitter, Manager};
use tray::setup_tray;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState, Shortcut};

struct AppState {
    audio: AudioEngine,
}

#[tauri::command]
fn audio_snapshot(state: tauri::State<'_, AppState>) -> AudioSnapshot {
    state.audio.snapshot()
}

#[tauri::command]
fn audio_open(
    path: String,
    seek_ms: Option<u64>,
    autoplay: Option<bool>,
    state: tauri::State<'_, AppState>,
) -> Result<AudioSnapshot, String> {
    state.audio.open(path, seek_ms, autoplay.unwrap_or(true))
}

#[tauri::command]
fn audio_toggle(state: tauri::State<'_, AppState>) -> AudioSnapshot {
    state.audio.toggle()
}

#[tauri::command]
fn audio_pause(state: tauri::State<'_, AppState>) -> AudioSnapshot {
    state.audio.pause()
}

#[tauri::command]
fn audio_seek(position_ms: u64, state: tauri::State<'_, AppState>) -> Result<AudioSnapshot, String> {
    state.audio.seek(position_ms)
}

#[tauri::command]
fn audio_set_volume(volume: f32, state: tauri::State<'_, AppState>) -> AudioSnapshot {
    state.audio.set_volume(volume)
}

#[tauri::command]
fn audio_list_devices() -> Result<Vec<String>, String> {
    AudioEngine::list_devices()
}

#[tauri::command]
fn audio_set_device(
    device: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<AudioSnapshot, String> {
    state.audio.set_device(device)
}

#[tauri::command]
fn audio_set_replay_gain_mode(
    use_album: bool,
    state: tauri::State<'_, AppState>,
) -> AudioSnapshot {
    state.audio.set_replay_gain_mode(use_album)
}

#[tauri::command]
fn library_scan(app: tauri::AppHandle, paths: Vec<String>) -> ScanResult {
    scan_paths(&app, paths)
}

#[tauri::command]
fn library_cache_stats(app: tauri::AppHandle) -> CacheStats {
    cache_stats(&app)
}

#[tauri::command]
fn library_clear_cache(app: tauri::AppHandle) -> Result<(), String> {
    clear_cache(&app)
}

#[tauri::command]
fn library_prune_cache(app: tauri::AppHandle, keep_paths: Vec<String>) -> Result<(), String> {
    prune_cache(&app, keep_paths)
}

#[tauri::command]
fn library_load_state(app: tauri::AppHandle) -> PersistedState {
    load_state(&app)
}

#[tauri::command]
fn library_save_state(app: tauri::AppHandle, state: PersistedState) -> Result<(), String> {
    save_state(&app, &state)
}

#[tauri::command]
fn register_global_shortcuts(
    shortcuts: std::collections::HashMap<String, String>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let manager = app.global_shortcut();
    // First unregister all existing shortcuts
    manager.unregister_all().map_err(|e| e.to_string())?;
    
    for (_action, binding) in shortcuts {
        if binding.trim().is_empty() {
            continue;
        }
        // Parse the shortcut string into a Shortcut
        let shortcut = binding
            .parse::<Shortcut>()
            .map_err(|e| format!("Invalid shortcut '{}': {}", binding, e))?;
        
        // Register the shortcut
        manager
            .register(shortcut)
            .map_err(|e| format!("Failed to register global shortcut '{}': {}", binding, e))?;
    }
    Ok(())
}

#[tauri::command]
fn unregister_global_shortcuts(app: tauri::AppHandle) -> Result<(), String> {
    let manager = app.global_shortcut();
    manager.unregister_all().map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .manage(AppState {
            audio: AudioEngine::new(),
        })
        .invoke_handler(tauri::generate_handler![
            audio_snapshot,
            audio_open,
            audio_toggle,
            audio_pause,
            audio_seek,
            audio_set_volume,
            audio_list_devices,
            audio_set_device,
            audio_set_replay_gain_mode,
            library_scan,
            library_cache_stats,
            library_clear_cache,
            library_prune_cache,
            library_load_state,
            library_save_state,
            register_global_shortcuts,
            unregister_global_shortcuts
        ])
        .setup(|app| {
            setup_tray(app.handle())?;
            
            // Register a catch-all handler for all global shortcuts
            // We'll register a handler for each shortcut that gets registered via the command
            // For now, set up a generic handler using the on_shortcuts method
            let app_handle = app.handle().clone();
            let _ = app.global_shortcut().on_shortcuts(
                vec!["Space", "MediaPlayPause", "MediaNextTrack", "MediaPreviousTrack", 
                     "MediaStop", "VolumeUp", "VolumeDown", "VolumeMute"],
                move |app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let _ = app_handle.emit("global-shortcut", shortcut.to_string());
                    }
                },
            );
            
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running FlacBox");
}
