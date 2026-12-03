use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use base64::Engine as _;
use lofty::picture::MimeType;
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use serde::{Deserialize, Serialize};
use tauri::Manager;

pub const STATE_VERSION: u32 = 1;
pub const CACHE_VERSION: u32 = 1;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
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
    pub lrc: Option<String>,
}

#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub tracks: Vec<ScannedTrack>,
    pub skipped: Vec<String>,
    pub duplicates: Vec<String>,
}

#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub entries: usize,
    pub bytes: u64,
    pub path: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CacheIndex {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: HashMap<String, CacheEntry>,
}

/// One cached scan of a file on disk. Keyed by the file path.
#[derive(Clone, Serialize, Deserialize, Debug)]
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
    lrc: Option<String>,
}

fn art_from_seed(seed: &str) -> String {
    const ARTS: [&str; 11] = [
        "sunset",
        "blonde",
        "currents",
        "after-hours",
        "orange",
        "spaces",
        "violet",
        "gold",
        "mint",
        "ember",
        "ocean",
    ];
    let mut hash: u32 = 2166136261;
    for b in seed.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    ARTS[(hash as usize) % ARTS.len()].to_string()
}

/// Compute a content hash for duplicate detection (first 64KB + size + mtime)
fn file_content_hash(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut file = fs::File::open(path).ok()?;
    let mut buffer = [0u8; 65536];
    let n = file.read(&mut buffer).ok()?;
    let meta = fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    buffer[..n].hash(&mut hasher);
    meta.len().hash(&mut hasher);
    mtime.hash(&mut hasher);
    Some(format!("{:x}", hasher.finish()))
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

fn extract_lrc(tagged: &lofty::file::TaggedFile) -> Option<String> {
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    // Check for SYLT (synced lyrics) or USLT (unsynced lyrics)
    // For now, check for a custom LRC field
    let lrc = tag.get(&ItemKey::Lyrics).and_then(|v| v.value().text().map(|s| s.to_string()));
    if let Some(text) = lrc {
        if text.contains("[") && text.contains("]") {
            return Some(text);
        }
    }
    None
}

fn sidecar_lrc(path: &Path) -> Option<String> {
    let mut dir = path.parent()?;
    let stem = path.file_stem()?.to_string_lossy().to_lowercase();
    let names = [
        format!("{stem}.lrc"),
        "synced.lrc".to_string(),
        "lyrics.lrc".to_string(),
    ];
    for _ in 0..3 {
        for name in &names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                let Ok(content) = fs::read_to_string(&candidate) else {
                    continue;
                };
                return Some(content);
            }
        }
        dir = dir.parent()?;
    }
    None
}

fn sidecar_cover(path: &Path) -> Option<(Vec<u8>, String)> {
    let mut dir = path.parent()?;
    let stem = path.file_stem()?.to_string_lossy().to_lowercase();
    let names = [
        format!("{stem}.jpg"),
        format!("{stem}.jpeg"),
        format!("{stem}.png"),
        "cover.jpg".to_string(),
        "cover.jpeg".to_string(),
        "cover.png".to_string(),
        "folder.jpg".to_string(),
        "folder.jpeg".to_string(),
        "folder.png".to_string(),
        "front.jpg".to_string(),
        "front.jpeg".to_string(),
        "front.png".to_string(),
    ];
    for _ in 0..3 {
        for name in &names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                let Ok(bytes) = fs::read(&candidate) else {
                    continue;
                };
                let mime = match candidate.extension().and_then(|s| s.to_str()).unwrap_or("") {
                    "png" => "image/png",
                    _ => "image/jpeg",
                };
                return Some((bytes, mime.to_string()));
            }
        }
        dir = dir.parent()?;
    }
    None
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

fn load_cache_index(dir: &Path) -> CacheIndex {
    let path = dir.join("index.json");
    let Ok(bytes) = fs::read(path) else {
        return CacheIndex::default();
    };
    let parsed: CacheIndex = serde_json::from_slice(&bytes).unwrap_or_default();
    if parsed.version != CACHE_VERSION {
        // Old or unknown schema: start fresh; covers will be cleaned up lazily.
        return CacheIndex::default();
    }
    parsed
}

fn save_cache_index(dir: &Path, cache: &CacheIndex) -> Result<(), String> {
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

/// Remove cover files not referenced by the index. Best-effort.
fn gc_covers(dir: &Path, cache: &CacheIndex) {
    let cover_dir = dir.join("covers");
    let Ok(entries) = fs::read_dir(&cover_dir) else {
        return;
    };
    let referenced: HashSet<String> = cache
        .entries
        .values()
        .filter_map(|e| e.cover_file.clone())
        .collect();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !referenced.contains(&name) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub fn scan_paths(app: &tauri::AppHandle, paths: Vec<String>) -> ScanResult {
    let mut tracks = Vec::new();
    let mut skipped = Vec::new();
    let mut duplicates = Vec::new();
    let mut seen_hashes: std::collections::HashMap<String, String> = std::collections::HashMap::new();

    let cache_root = cache_dir(app).ok();
    let cover_root = cache_root.as_ref().map(|dir| dir.join("covers"));
    let mut index = cache_root
        .as_ref()
        .map(|dir| load_cache_index(dir))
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
        if let (Some((mtime_ms, size)), Some(entry)) = (stamp, index.entries.get(&raw)) {
            if entry.mtime_ms == mtime_ms && entry.size == size {
                let cover_data_url = match (&cover_root, &entry.cover_file, &entry.cover_mime) {
                    (Some(dir), Some(file), Some(mime)) => read_cover_data_url(dir, file, mime),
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
                    lrc: entry.lrc.clone(),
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

        let (track_cover, cover_file, cover_mime) = match extract_cover(&tagged)
            .or_else(|| sidecar_cover(&path))
        {
            Some((bytes, mime)) => {
                let mut file_name = None;
                if let Some(dir) = &cover_root {
                    let name = cover_file_name(&raw);
                    if fs::create_dir_all(dir).is_ok() && fs::write(dir.join(&name), &bytes).is_ok()
                    {
                        file_name = Some(name);
                    }
                }
                (Some(cover_data_url(&bytes, &mime)), file_name, Some(mime))
            }
            None => {
                // Drop any cover left from a previous scan of the same path.
                if let Some(previous) = index.entries.get(&raw) {
                    if let (Some(dir), Some(file)) = (&cover_root, &previous.cover_file) {
                        let _ = fs::remove_file(dir.join(file));
                    }
                }
                (None, None, None)
            }
        };

        // Duplicate detection by content hash
        if let Some(hash) = file_content_hash(&PathBuf::from(&raw)) {
            if let Some(existing_path) = seen_hashes.get(&hash) {
                duplicates.push(format!("{} (duplicate of {})", raw, existing_path));
            } else {
                seen_hashes.insert(hash, raw.clone());
            }
        }

        // Try to load LRC from tags or sidecar file
        let lrc = extract_lrc(&tagged).or_else(|| sidecar_lrc(&path));

        // Cache entry
        if let Some((mtime_ms, size)) = stamp {
            index.entries.insert(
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
                    lrc: lrc.clone(),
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
            lrc,
        });
    }

    if dirty {
        if let Some(dir) = &cache_root {
            index.version = CACHE_VERSION;
            let _ = save_cache_index(dir, &index);
            gc_covers(dir, &index);
        }
    }

    ScanResult { tracks, skipped, duplicates }
}

/// Drop cache entries whose files are no longer in the library. Best-effort.
pub fn prune_cache(app: &tauri::AppHandle, keep_paths: Vec<String>) -> Result<(), String> {
    let dir = cache_dir(app)?;
    let mut index = load_cache_index(&dir);
    let keep: HashSet<String> = keep_paths.into_iter().collect();
    let before = index.entries.len();
    index.entries.retain(|path, _| keep.contains(path));
    if index.entries.len() != before {
        index.version = CACHE_VERSION;
        save_cache_index(&dir, &index)?;
        gc_covers(&dir, &index);
    }
    Ok(())
}

pub fn cache_stats(app: &tauri::AppHandle) -> CacheStats {
    let dir = cache_dir(app).unwrap_or_default();
    let index = load_cache_index(&dir);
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
        entries: index.entries.len(),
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

#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    #[serde(default)]
    pub version: u32,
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

pub fn normalize_persisted_state(mut state: PersistedState) -> PersistedState {
    if state.version == 0 {
        state.version = STATE_VERSION;
    }
    // Unknown future/invalid versions: keep what we can, but don't crash.
    if state.version > STATE_VERSION {
        state.version = STATE_VERSION;
    }
    state
}

pub fn load_state(app: &tauri::AppHandle) -> PersistedState {
    let Ok(path) = state_path(app) else {
        return PersistedState::default();
    };
    let Ok(bytes) = fs::read(path) else {
        return PersistedState::default();
    };
    let state = serde_json::from_slice(&bytes).unwrap_or_default();
    normalize_persisted_state(state)
}

pub fn save_state(app: &tauri::AppHandle, state: &PersistedState) -> Result<(), String> {
    let path = state_path(app)?;
    let mut normalized = state.clone();
    normalized.version = STATE_VERSION;
    let bytes = serde_json::to_vec_pretty(&normalized).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_state_version() {
        let s = normalize_persisted_state(PersistedState::default());
        assert_eq!(s.version, STATE_VERSION);
        let future = normalize_persisted_state(PersistedState {
            version: 99,
            volume: Some(0.5),
            ..Default::default()
        });
        assert_eq!(future.version, STATE_VERSION);
        assert_eq!(future.volume, Some(0.5));
    }

    #[test]
    fn cache_index_mismatch_is_ignored() {
        let dir = std::env::temp_dir().join(format!("flacbox-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("index.json"),
            br#"{"version":999,"entries":{"x":{"mtimeMs":1,"size":2,"title":"t","artist":"a","album":"al","durationMs":3,"codec":"FLAC","art":"sunset","coverFile":null,"coverMime":null}}}"#,
        )
        .unwrap();
        let index = load_cache_index(&dir);
        assert_eq!(index.version, 0);
        assert!(index.entries.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cover_gc_removes_unreferenced_files() {
        let dir = std::env::temp_dir().join(format!("flacbox-gc-{}", std::process::id()));
        let covers = dir.join("covers");
        fs::create_dir_all(&covers).unwrap();
        fs::write(covers.join("keep.cover"), b"ok").unwrap();
        fs::write(covers.join("drop.cover"), b"old").unwrap();
        let mut index = CacheIndex {
            version: CACHE_VERSION,
            entries: HashMap::new(),
        };
        index.entries.insert(
            "a.flac".to_string(),
            CacheEntry {
                mtime_ms: 1,
                size: 1,
                title: "t".into(),
                artist: "a".into(),
                album: "al".into(),
                duration_ms: 1,
                codec: "FLAC".into(),
                art: "sunset".into(),
                cover_file: Some("keep.cover".into()),
                cover_mime: Some("image/jpeg".into()),
                lrc: None,
            },
        );
        gc_covers(&dir, &index);
        assert!(covers.join("keep.cover").exists());
        assert!(!covers.join("drop.cover").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
