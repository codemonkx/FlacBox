mod audio;
mod bitperfect;
mod library;
mod tray;
mod mpris;
pub mod symphonia_source;

use audio::{AudioEngine, AudioSnapshot};
use library::{
    cache_stats, clear_cache, incremental_sync, load_library, load_state, prune_cache, save_state, scan_audio_folder, scan_library as lib_scan_library, scan_paths_summary, CacheStats,
    IncrementalSyncResult, LibraryData, PersistedState, ScanSummary,
};
use tauri::{Emitter, Manager};
use tray::setup_tray;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Media keys are the only shortcuts registered with the OS. Everything else
/// stays an in-window shortcut so FlacBox never steals keys from other apps.
const MEDIA_SHORTCUTS: [&str; 3] = ["MediaPlayPause", "MediaTrackNext", "MediaTrackPrevious"];

fn media_shortcut_action(shortcut: &Shortcut) -> Option<&'static str> {
    match shortcut.to_string().as_str() {
        "MediaPlayPause" => Some("togglePlay"),
        "MediaTrackNext" => Some("next"),
        "MediaTrackPrevious" => Some("prev"),
        _ => None,
    }
}

/// Register (or refresh) the media keys with the OS. The handler is attached
/// here rather than in `setup`, and `unregister_all` is never used: that call
/// also cleared the handler bookkeeping and left the UI without events.
fn register_media_shortcuts(app: &tauri::AppHandle) -> Result<(), String> {
    let manager = app.global_shortcut();
    // Drop only the keys we own before re-registering so this is idempotent.
    let owned: Vec<Shortcut> = MEDIA_SHORTCUTS
        .iter()
        .filter_map(|binding| binding.parse::<Shortcut>().ok())
        .collect();
    let _ = manager.unregister_multiple(owned);

    for binding in MEDIA_SHORTCUTS {
        let shortcut = binding
            .parse::<Shortcut>()
            .map_err(|e| format!("Invalid media shortcut '{binding}': {e}"))?;
        let target = app.clone();
        manager
            .on_shortcut(shortcut, move |_app, shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    if let Some(action) = media_shortcut_action(shortcut) {
                        let _ = target.emit("global-shortcut", action);
                    }
                }
            })
            .map_err(|e| format!("Failed to register media shortcut '{binding}': {e}"))?;
    }
    Ok(())
}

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
fn audio_set_bit_perfect(
    enabled: bool,
    mode: Option<bitperfect::OutputMode>,
    state: tauri::State<'_, AppState>,
) -> Result<AudioSnapshot, String> {
    state.audio.set_bit_perfect(enabled, mode)
}

#[tauri::command]
async fn library_scan(app: tauri::AppHandle, paths: Vec<String>) -> Result<ScanSummary, String> {
    let paths_len = paths.len();
    let result = tauri::async_runtime::spawn_blocking(move || scan_paths_summary(&app, paths))
        .await
        .map_err(|e| e.to_string())?;
    eprintln!(
        "[library_scan] paths={}, imported={}, skipped={}, duplicates={}",
        paths_len,
        result.imported,
        result.skipped.len(),
        result.duplicates.len()
    );
    Ok(result)
}

#[tauri::command]
async fn scan_library(app: tauri::AppHandle, paths: Vec<String>) -> Result<ScanSummary, String> {
    let paths_len = paths.len();
    let result = lib_scan_library(app, paths).await;
    if let Err(ref e) = result {
        eprintln!("[scan_library] ERROR: {}", e);
    } else if let Ok(ref r) = result {
        eprintln!("[scan_library] OK: paths={}, imported={}, skipped={}, duplicates={}", paths_len, r.imported, r.skipped.len(), r.duplicates.len());
    }
    result
}

#[tauri::command]
async fn library_scan_audio_folder(path: String) -> Result<Vec<String>, String> {
    scan_audio_folder(path).await
}

#[tauri::command]
async fn library_cache_stats(app: tauri::AppHandle) -> Result<CacheStats, String> {
    tauri::async_runtime::spawn_blocking(move || cache_stats(&app))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn library_clear_cache(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || clear_cache(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn library_prune_cache(
    app: tauri::AppHandle,
    keep_paths: Vec<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || prune_cache(&app, keep_paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn library_load_state(app: tauri::AppHandle) -> PersistedState {
    tauri::async_runtime::spawn_blocking(move || load_state(&app))
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn library_save_state(
    app: tauri::AppHandle,
    state: PersistedState,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || save_state(&app, &state))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn extract_album_cover(
    app: tauri::AppHandle,
    album: String,
    high_res: Option<bool>,
) -> Result<Option<String>, String> {
    let high_res = high_res.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        library::extract_album_cover(&app, &album, high_res)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn library_load_library(app: tauri::AppHandle) -> Result<LibraryData, String> {
    let result = tauri::async_runtime::spawn_blocking(move || load_library(&app))
        .await
        .map_err(|e| e.to_string())?;
    match &result {
        Err(e) => eprintln!("[library_load_library] ERROR: {}", e),
        Ok(d) => eprintln!(
            "[library_load_library] OK: {} tracks, {} watched folders",
            d.tracks.len(),
            d.watched_folders.len()
        ),
    }
    result
}

#[tauri::command]
async fn library_incremental_sync(
    app: tauri::AppHandle,
) -> Result<IncrementalSyncResult, String> {
    let result = tauri::async_runtime::spawn_blocking(move || incremental_sync(&app))
        .await
        .map_err(|e| e.to_string())?;
    match &result {
        Err(e) => eprintln!("[library_incremental_sync] ERROR: {}", e),
        Ok(r) => eprintln!(
            "[library_incremental_sync] OK: {} new tracks, {} removed",
            r.new_tracks.len(),
            r.removed_paths.len()
        ),
    }
    result
}

#[tauri::command]
fn register_global_shortcuts(app: tauri::AppHandle) -> Result<(), String> {
    register_media_shortcuts(&app)
}

#[tauri::command]
fn unregister_global_shortcuts(app: tauri::AppHandle) -> Result<(), String> {
    let owned: Vec<Shortcut> = MEDIA_SHORTCUTS
        .iter()
        .filter_map(|binding| binding.parse::<Shortcut>().ok())
        .collect();
    app.global_shortcut()
        .unregister_multiple(owned)
        .map_err(|e| e.to_string())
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
            audio_set_bit_perfect,
            library_scan,
            scan_library,
            library_scan_audio_folder,
            library_cache_stats,
            library_clear_cache,
            library_prune_cache,
            library_load_state,
            library_save_state,
            library_load_library,
            library_incremental_sync,
            extract_album_cover,
            register_global_shortcuts,
            unregister_global_shortcuts
        ])
        .setup(|app| {
            setup_tray(app.handle())?;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
            // Global media keys are registered/unregistered from the frontend
            // when the user toggles the setting. In-app shortcuts (Space, N, P,
            // arrows) are handled by a window keydown listener instead, so this
            // process never captures keys other applications rely on.
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building FlacBox")
        .run(|_app, event| {
            if let tauri::RunEvent::Exit = event {
                library::checkpoint_and_close_db();
            }
        });
}
