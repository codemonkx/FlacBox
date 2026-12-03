use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use base64::Engine as _;
use lofty::picture::MimeType;
use lofty::prelude::*;
use lofty::probe::Probe;
use serde::{Deserialize, Serialize};
use tauri::Manager;

#[derive(Clone, Serialize, Deserialize)]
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

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub entries: usize,
    pub bytes: u64,
    pub path: String,
}

/// One cached scan of a file on disk. Keyed by the file path.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheEntry {
    mtime_ms: u64,
    size: u64,
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
    codec: String,
    art: String,
    cover_file: Option<String>,
    cover_mime: Option<String>,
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

fn mime_label(mime: &MimeType) -> String {
    match mime {
        MimeType::Jpeg => "image/jpeg",
        MimeType::Png => "image/png",
        MimeType::Gif => "image/gif",
        MimeType::Bmp => "image/bmp",
        MimeType::Tiff => "image/tiff",
        MimeType::Unknown(m) if !m.as_str().trim().is_empty() => m.as_str(),
        _ => "image/jpeg",
    }
    .to_string()
}

fn extract_cover(tagged: &lofty::file::TaggedFile) -> Option<(Vec<u8>, String)> {
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    Some((pic.data().to_vec(), mime_label(pic.mime_type()?)))
}

fn cover_data_url(bytes: &[u8], mime: &str) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:{mime};base64,{b64}")
}

fn hash_path(value: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in value.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn cover_file_name(path: &str) -> String {
    format!("{}.cover", hash_path(path))
}

fn cache_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let mut dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app data dir unavailable: {e}"))?;
    dir.push("cache");
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create cache dir: {e}"))?;
    Ok(dir)
}

fn load_cache_map(dir: &Path) -> HashMap<String, CacheEntry> {
    let path = dir.join("index.json");
    let Ok(bytes) = fs::read(path) else {
        return HashMap::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn save_cache_map(dir: &Path, cache: &HashMap<String, CacheEntry>) -> Result<(), String> {
    let path = dir.join("index.json");
    let bytes = serde_json::to_vec(cache).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| e.to_string())
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let mtime_ms = modified.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
    Some((mtime_ms, meta.len()))
}

fn read_cover_data_url(dir: &Path, file: &str, mime: &str) -> Option<String> {
    let bytes = fs::read(dir.join(file)).ok()?;
    Some(cover_data_url(&bytes, mime))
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

pub fn scan_paths(app: &tauri::AppHandle, paths: Vec<String>) -> ScanResult {
    let mut tracks = Vec::new();
    let mut skipped = Vec::new();

    let cache_root = cache_dir(app).ok();
    let cover_root = cache_root.as_ref().map(|dir| dir.join("covers"));
    let mut cache = cache_root
        .as_ref()
        .map(|dir| load_cache_map(dir))
        .unwrap_or_default();
    let mut dirty = false;

    for raw in paths {
        let path = PathBuf::from(&raw);
        if !path.is_file() {
            skipped.push(raw);
            continue;
        }

        let stamp = file_stamp(&path);

        // Fast path: unchanged file, reuse the cached metadata and cover.
        if let (Some((mtime_ms, size)), Some(entry)) = (stamp, cache.get(&raw)) {
            if entry.mtime_ms == mtime_ms && entry.size == size {
                let cover_data_url = match (&cover_root, &entry.cover_file, &entry.cover_mime) {
                    (Some(dir), Some(file), Some(mime)) => {
                        read_cover_data_url(dir, file, mime)
                    }
                    _ => None,
                };
                tracks.push(ScannedTrack {
                    id: raw.clone(),
                    path: raw.clone(),
                    title: entry.title.clone(),
                    artist: entry.artist.clone(),
                    album: entry.album.clone(),
                    duration_ms: entry.duration_ms,
                    codec: entry.codec.clone(),
                    art: entry.art.clone(),
                    cover_data_url,
                });
                continue;
            }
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
        let art = art_from_seed(&album);

        let (track_cover, cover_file, cover_mime) = match extract_cover(&tagged) {
            Some((bytes, mime)) => {
                let mut file_name = None;
                if let Some(dir) = &cover_root {
                    let name = cover_file_name(&raw);
                    if fs::create_dir_all(dir).is_ok() && fs::write(dir.join(&name), &bytes).is_ok() {
                        file_name = Some(name);
                    }
                }
                (Some(cover_data_url(&bytes, &mime)), file_name, Some(mime))
            }
            None => {
                // Drop any cover left from a previous scan of the same path.
                if let Some(previous) = cache.get(&raw) {
                    if let (Some(dir), Some(file)) = (&cover_root, &previous.cover_file) {
                        let _ = fs::remove_file(dir.join(file));
                    }
                }
                (None, None, None)
            }
        };

        if let Some((mtime_ms, size)) = stamp {
            cache.insert(
                raw.clone(),
                CacheEntry {
                    mtime_ms,
                    size,
                    title: title.clone(),
                    artist: artist.clone(),
                    album: album.clone(),
                    duration_ms,
                    codec: codec.clone(),
                    art: art.clone(),
                    cover_file,
                    cover_mime,
                },
            );
            dirty = true;
        }

        tracks.push(ScannedTrack {
            id: raw.clone(),
            path: raw,
            title,
            artist,
            album,
            duration_ms,
            codec,
            art,
            cover_data_url: track_cover,
        });
    }

    if dirty {
        if let Some(dir) = &cache_root {
            let _ = save_cache_map(dir, &cache);
        }
    }

    ScanResult { tracks, skipped }
}

pub fn cache_stats(app: &tauri::AppHandle) -> CacheStats {
    let dir = cache_dir(app).unwrap_or_default();
    let cache = load_cache_map(&dir);
    let mut bytes = fs::metadata(dir.join("index.json"))
        .map(|m| m.len())
        .unwrap_or(0);
    if let Ok(entries) = fs::read_dir(dir.join("covers")) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                bytes += meta.len();
            }
        }
    }
    CacheStats {
        entries: cache.len(),
        bytes,
        path: dir.to_string_lossy().to_string(),
    }
}

pub fn clear_cache(app: &tauri::AppHandle) -> Result<(), String> {
    let dir = cache_dir(app)?;
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("failed to clear cache: {e}"))?;
    }
    Ok(())
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    pub volume: Option<f32>,
    pub last_path: Option<String>,
    pub queue_paths: Option<Vec<String>>,
    pub tracks: Option<Vec<ScannedTrack>>,
    pub shuffle: Option<bool>,
    pub repeat: Option<String>,
    pub autoplay: Option<bool>,
    pub output_device: Option<String>,
    pub shortcuts: Option<HashMap<String, String>>,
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
