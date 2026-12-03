mod audio;
mod library;

use audio::{AudioEngine, AudioSnapshot};
use library::{
    cache_stats, clear_cache, load_state, prune_cache, save_state, scan_paths, CacheStats,
    PersistedState, ScanResult,
};
use tauri::State;

struct AppState {
    audio: AudioEngine,
}

#[tauri::command]
fn audio_snapshot(state: State<'_, AppState>) -> AudioSnapshot {
    state.audio.snapshot()
}

#[tauri::command]
fn audio_open(
    path: String,
    seek_ms: Option<u64>,
    autoplay: Option<bool>,
    state: State<'_, AppState>,
) -> Result<AudioSnapshot, String> {
    state.audio.open(path, seek_ms, autoplay.unwrap_or(true))
}

#[tauri::command]
fn audio_toggle(state: State<'_, AppState>) -> AudioSnapshot {
    state.audio.toggle()
}

#[tauri::command]
fn audio_pause(state: State<'_, AppState>) -> AudioSnapshot {
    state.audio.pause()
}

#[tauri::command]
fn audio_seek(position_ms: u64, state: State<'_, AppState>) -> Result<AudioSnapshot, String> {
    state.audio.seek(position_ms)
}

#[tauri::command]
fn audio_set_volume(volume: f32, state: State<'_, AppState>) -> AudioSnapshot {
    state.audio.set_volume(volume)
}

#[tauri::command]
fn audio_list_devices() -> Result<Vec<String>, String> {
    AudioEngine::list_devices()
}

#[tauri::command]
fn audio_set_device(
    device: Option<String>,
    state: State<'_, AppState>,
) -> Result<AudioSnapshot, String> {
    state.audio.set_device(device)
}

#[tauri::command]
fn audio_set_replay_gain_mode(
    use_album: bool,
    state: State<'_, AppState>,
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
            library_save_state
        ])
        .run(tauri::generate_context!())
        .expect("error while running FlacBox");
}
