use std::{
    fs,
    path::{Path, PathBuf},
};

use base64::Engine as _;
use lofty::picture::MimeType;
use lofty::prelude::*;
use lofty::probe::Probe;
use serde::Serialize;
use tauri::Manager;

#[derive(Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedTrack {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub codec: String,
    pub art: String,
    pub cover_data_url: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub tracks: Vec<ScannedTrack>,
    pub skipped: Vec<String>,
}

fn art_from_seed(seed: &str) -> String {
    const ARTS: [&str; 11] = [
        "sunset", "blonde", "currents", "after-hours", "orange", "spaces", "violet", "gold", "mint",
        "ember", "ocean",
    ];
    let mut hash: u32 = 2166136261;
    for b in seed.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    ARTS[(hash as usize) % ARTS.len()].to_string()
}

fn cover_data_url(tagged: &lofty::file::TaggedFile) -> Option<String> {
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    let mime = match pic.mime_type() {
        Some(MimeType::Jpeg) => "image/jpeg",
        Some(MimeType::Png) => "image/png",
        Some(MimeType::Gif) => "image/gif",
        Some(MimeType::Bmp) => "image/bmp",
        Some(MimeType::Tiff) => "image/tiff",
        Some(MimeType::Unknown(m)) => m.as_str(),
        _ => "image/jpeg",
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(pic.data());
    Some(format!("data:{mime};base64,{b64}"))
}

fn codec_label(path: &Path, props: &lofty::properties::FileProperties) -> String {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("audio")
        .to_uppercase();
    let sr = props.sample_rate().unwrap_or(0);
    let depth = props.bit_depth().unwrap_or(0);
    let channels = props.channels().unwrap_or(0);
    let mut parts: Vec<String> = Vec::new();
    if depth > 0 {
        parts.push(format!("{depth}-bit"));
    }
    parts.push(ext);
    if sr > 0 {
        parts.push(format!("{:.1}kHz", sr as f32 / 1000.0));
    }
    if channels > 0 {
        parts.push(format!("{channels}ch"));
    }
    parts.join(" ")
}

pub fn scan_paths(paths: Vec<String>) -> ScanResult {
    let mut tracks = Vec::new();
    let mut skipped = Vec::new();
    for raw in paths {
        let path = PathBuf::from(&raw);
        if !path.is_file() {
            skipped.push(raw);
            continue;
        }
        let tagged = match Probe::open(&path).and_then(|p| p.read()) {
            Ok(t) => t,
            Err(_) => {
                skipped.push(raw);
                continue;
            }
        };
        let props = tagged.properties();
        let duration_ms = props.duration().as_millis() as u64;
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

        let file_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown track")
            .to_string();

        let title = tag
            .and_then(|t| t.title().map(|s| s.into_owned()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| file_stem.clone());
        let artist = tag
            .and_then(|t| t.artist().map(|s| s.into_owned()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Unknown artist".to_string());
        let album = tag
            .and_then(|t| t.album().map(|s| s.into_owned()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Unknown album".to_string());

        let codec = codec_label(&path, props);
        let id = path.to_string_lossy().to_string();
        let art = art_from_seed(&album);
        let cover_data_url = cover_data_url(&tagged);
        tracks.push(ScannedTrack {
            id: id.clone(),
            path: id,
            title,
            artist,
            album,
            duration_ms,
            codec,
            art,
            cover_data_url,
        });
    }
    ScanResult { tracks, skipped }
}

#[derive(Clone, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    pub volume: Option<f32>,
    pub last_path: Option<String>,
    pub queue_paths: Option<Vec<String>>,
    pub tracks: Option<Vec<ScannedTrack>>,
    pub shuffle: Option<bool>,
    pub repeat: Option<String>,
    pub autoplay: Option<bool>,
}

pub fn state_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let mut dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app data dir unavailable: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create app data dir: {e}"))?;
    dir.push("state.json");
    Ok(dir)
}

pub fn load_state(app: &tauri::AppHandle) -> PersistedState {
    let Ok(path) = state_path(app) else { return PersistedState::default(); };
    let Ok(bytes) = fs::read(path) else { return PersistedState::default(); };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn save_state(app: &tauri::AppHandle, state: &PersistedState) -> Result<(), String> {
    let path = state_path(app)?;
    let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| e.to_string())
}
