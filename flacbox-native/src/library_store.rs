use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::UNIX_EPOCH,
};

use lofty::config::{ParseOptions, ParsingMode};
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use rayon::prelude::*;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

pub const STATE_VERSION: u32 = 1;
pub const DB_VERSION: i64 = 1;
pub const COVER_SIZE_LARGE: u32 = 720;

const AUDIO_EXTS: &[&str] = &["flac", "wav", "mp3", "m4a", "aac", "ogg", "opus", "alac", "aiff"];
const VARIANTS: &[&str] = &[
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

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScannedTrack {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub duration_ms: u64,
    pub codec: String,
    pub bitrate: Option<u32>,
    pub size: u64,
    pub art: String,
    pub cover_file: Option<String>,
    pub lrc: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AlbumInfo {
    pub title: String,
    pub artist: String,
    pub first_track_path: String,
    pub track_count: usize,
    pub duration_ms: u64,
    pub codec: String,
    pub art: String,
    pub cover_file: Option<String>,
    pub is_hires: bool,
}

#[derive(Clone, Debug)]
pub struct ArtistInfo {
    pub name: String,
    pub track_count: usize,
    pub album_count: usize,
    pub cover_file: Option<String>,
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
    #[serde(default)]
    pub watched_folders: Option<Vec<String>>,
}

#[derive(Clone, Debug)]
pub struct LibraryData {
    pub tracks: Vec<ScannedTrack>,
    pub watched_folders: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct IncrementalSyncResult {
    pub new_tracks: Vec<ScannedTrack>,
    pub removed_paths: Vec<String>,
}

pub fn app_data_dir() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .ok_or_else(|| "data directory unavailable".to_string())?;
    let dir = base.join("com.flacbox.player");
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create app data dir: {e}"))?;
    Ok(dir)
}

fn open_db() -> Result<Connection, String> {
    let dir = app_data_dir()?;
    let db_path = dir.join("library.db");
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         CREATE TABLE IF NOT EXISTS meta (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS tracks (
             path TEXT PRIMARY KEY,
             mtime_ms INTEGER NOT NULL,
             size INTEGER NOT NULL,
             title TEXT NOT NULL,
             artist TEXT NOT NULL,
             album TEXT NOT NULL,
             album_artist TEXT,
             duration_ms INTEGER NOT NULL,
             codec TEXT NOT NULL,
             art TEXT NOT NULL,
             cover_file TEXT,
             lrc TEXT,
             date_added INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS watched_folders (
             path TEXT PRIMARY KEY
         );
         CREATE INDEX IF NOT EXISTS idx_tracks_date_added ON tracks(date_added DESC, path);",
    )
    .map_err(|e| e.to_string())?;
    let _ = conn.execute(
        "INSERT OR IGNORE INTO meta (key, value) VALUES ('db_version', ?1)",
        params![DB_VERSION.to_string()],
    );
    Ok(conn)
}

pub fn load_library() -> Result<LibraryData, String> {
    let conn = open_db()?;
    let mut stmt = conn
        .prepare(
            "SELECT path, size, title, artist, album, album_artist,
                    duration_ms, codec, art, cover_file
             FROM tracks ORDER BY date_added DESC, path",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |r| {
            let path: String = r.get(0)?;
            Ok(ScannedTrack {
                id: track_id(&path),
                path,
                size: r.get::<_, i64>(1)? as u64,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                album_artist: r.get(5)?,
                duration_ms: r.get::<_, i64>(6)? as u64,
                codec: r.get(7)?,
                bitrate: None,
                art: r.get(8)?,
                cover_file: r.get(9)?,
                lrc: None,
            })
        })
        .map_err(|e| e.to_string())?;

    let tracks: Vec<ScannedTrack> = rows.flatten().collect();
    let watched_folders = load_watched_folders(&conn);
    Ok(LibraryData {
        tracks,
        watched_folders,
    })
}

pub fn load_track_lrc(path: &str) -> Option<String> {
    if let Ok(conn) = open_db() {
        if let Ok(Some(lrc)) = conn.query_row(
            "SELECT lrc FROM tracks WHERE path = ?1",
            params![path],
            |r| r.get::<_, Option<String>>(0),
        ) {
            return Some(lrc);
        }
    }
    read_sidecar_lrc(Path::new(path))
}

fn load_watched_folders(conn: &Connection) -> Vec<String> {
    let Ok(mut stmt) = conn.prepare("SELECT path FROM watched_folders ORDER BY path") else {
        return Vec::new();
    };
    let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) else {
        return Vec::new();
    };
    rows.flatten().collect()
}

pub fn load_state() -> PersistedState {
    let mut state: PersistedState = app_data_dir()
        .ok()
        .and_then(|d| fs::read(d.join("state.json")).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();

    if let Ok(conn) = open_db() {
        let folders = load_watched_folders(&conn);
        if !folders.is_empty() {
            state.watched_folders = Some(folders);
        }
    }
    if state.version == 0 || state.version > STATE_VERSION {
        state.version = STATE_VERSION;
    }
    state
}

pub fn save_state(state: &PersistedState) -> Result<(), String> {
    let dir = app_data_dir()?;
    let mut normalized = state.clone();
    normalized.version = STATE_VERSION;
    let bytes = serde_json::to_vec_pretty(&normalized).map_err(|e| e.to_string())?;
    fs::write(dir.join("state.json"), bytes).map_err(|e| e.to_string())?;

    if let Some(folders) = &state.watched_folders {
        if let Ok(mut conn) = open_db() {
            if let Ok(tx) = conn.transaction() {
                let _ = tx.execute("DELETE FROM watched_folders", []);
                for folder in folders {
                    let _ = tx.execute(
                        "INSERT OR IGNORE INTO watched_folders (path) VALUES (?1)",
                        params![folder],
                    );
                }
                let _ = tx.commit();
            }
        }
    }
    Ok(())
}

pub fn scan_paths(paths: &[PathBuf]) -> Result<Vec<ScannedTrack>, String> {
    let mut audio_files = Vec::new();
    let mut watched = Vec::new();

    for p in paths {
        if p.is_dir() {
            watched.push(p.to_string_lossy().to_string());
            for entry in WalkDir::new(p).follow_links(true).into_iter().flatten() {
                let ep = entry.path();
                if ep.is_file() && is_audio_file(ep) {
                    audio_files.push(ep.to_path_buf());
                }
            }
        } else if p.is_file() && is_audio_file(p) {
            audio_files.push(p.to_path_buf());
        }
    }

    let mut conn = open_db()?;
    scan_paths_inner(&mut conn, &watched, &audio_files)
}

fn scan_paths_inner(
    conn: &mut Connection,
    watched: &[String],
    audio_files: &[PathBuf],
) -> Result<Vec<ScannedTrack>, String> {
    if !watched.is_empty() {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for folder in watched {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO watched_folders (path) VALUES (?1)",
                params![folder],
            );
        }
        tx.commit().map_err(|e| e.to_string())?;
    }
    if audio_files.is_empty() {
        return Ok(Vec::new());
    }
    let cache_dir = app_data_dir()?.join("cache").join("covers");
    fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;

    let scanned: Vec<(ScannedTrack, u64)> = audio_files
        .par_iter()
        .filter_map(|p| scan_single_file(p, &cache_dir))
        .collect();

    let now_ms = unix_now_ms() as i64;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    for folder in watched {
        let _ = tx.execute(
            "INSERT OR IGNORE INTO watched_folders (path) VALUES (?1)",
            params![folder],
        );
    }
    for (track, mtime_ms) in &scanned {
        let _ = tx.execute(
            "INSERT OR REPLACE INTO tracks
             (path, mtime_ms, size, title, artist, album, album_artist,
              duration_ms, codec, art, cover_file, lrc, date_added)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                track.path,
                *mtime_ms as i64,
                track.size as i64,
                track.title,
                track.artist,
                track.album,
                track.album_artist,
                track.duration_ms as i64,
                track.codec,
                track.art,
                track.cover_file,
                track.lrc,
                now_ms
            ],
        );
    }
    tx.commit().map_err(|e| e.to_string())?;

    Ok(scanned
        .into_iter()
        .map(|(mut t, _)| {
            t.lrc = None;
            t
        })
        .collect())
}

pub fn incremental_sync() -> Result<IncrementalSyncResult, String> {
    let mut conn = open_db()?;
    let watched = load_watched_folders(&conn);
    let mut existing_paths = HashSet::new();
    {
        let mut stmt = conn
            .prepare("SELECT path FROM tracks")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for p in rows.flatten() {
            existing_paths.insert(p);
        }
    }

    let mut removed_paths = Vec::new();
    for p in &existing_paths {
        if !Path::new(p).exists() || !is_under_any_watched(p, &watched) {
            removed_paths.push(p.clone());
        }
    }

    let mut new_files = Vec::new();
    for folder in &watched {
        let fp = Path::new(folder);
        if !fp.exists() {
            continue;
        }
        for entry in WalkDir::new(fp).follow_links(true).into_iter().flatten() {
            let ep = entry.path();
            if ep.is_file() && is_audio_file(ep) {
                let s = ep.to_string_lossy().to_string();
                if !existing_paths.contains(&s) {
                    new_files.push(ep.to_path_buf());
                }
            }
        }
    }

    if watched.is_empty() {
        if !removed_paths.is_empty() {
            conn.execute("DELETE FROM tracks", [])
                .map_err(|e| e.to_string())?;
        }
        return Ok(IncrementalSyncResult {
            new_tracks: Vec::new(),
            removed_paths,
        });
    }

    if !removed_paths.is_empty() {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for p in &removed_paths {
            let _ = tx.execute("DELETE FROM tracks WHERE path = ?1", params![p]);
        }
        tx.commit().map_err(|e| e.to_string())?;
    }

    let new_tracks = if new_files.is_empty() {
        Vec::new()
    } else {
        scan_paths_inner(&mut conn, &watched, &new_files)?
    };

    Ok(IncrementalSyncResult {
        new_tracks,
        removed_paths,
    })
}

fn scan_single_file(path: &Path, cache_dir: &Path) -> Option<(ScannedTrack, u64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let size = meta.len();
    let path_str = path.to_string_lossy().to_string();

    let parse_options = ParseOptions::new().parsing_mode(ParsingMode::Relaxed);
    let tagged = Probe::open(path).ok()?.options(parse_options).read().ok()?;
    let props = tagged.properties();
    let duration_ms = props.duration().as_millis() as u64;
    let codec = codec_label(path, props);

    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();
    let title = tag
        .and_then(|t| t.title().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_title);
    let artist = tag
        .and_then(|t| t.artist().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let album = tag
        .and_then(|t| t.album().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Album".to_string());
    let album_artist = tag
        .and_then(|t| t.get_string(&ItemKey::AlbumArtist).map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty());

    let lrc = read_sidecar_lrc(path).or_else(|| {
        tag.and_then(|t| t.get_string(&ItemKey::Lyrics).map(|s| s.to_string()))
            .filter(|s| !s.trim().is_empty())
    });

    let cover_file = extract_cover(
        path,
        tag,
        cache_dir,
        &album,
        album_artist.as_deref().unwrap_or(&artist),
    );
    let art = VARIANTS[fnv1a(&album) as usize % VARIANTS.len()].to_string();

    Some((
        ScannedTrack {
            id: track_id(&path_str),
            path: path_str,
            title,
            artist,
            album,
            album_artist,
            duration_ms,
            codec,
            bitrate: props.audio_bitrate(),
            size,
            art,
            cover_file,
            lrc,
        },
        mtime_ms,
    ))
}

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn extract_cover(
    path: &Path,
    tag: Option<&lofty::tag::Tag>,
    cache_dir: &Path,
    album: &str,
    artist: &str,
) -> Option<String> {
    let key = format!("{:016x}", fnv1a(&format!("{album}::{artist}")));
    let out_path = cache_dir.join(format!("{key}.jpg"));
    if out_path.exists() {
        return Some(out_path.to_string_lossy().to_string());
    }

    let img = if let Some(pic) = tag.and_then(|t| t.pictures().first()) {
        image::load_from_memory(pic.data()).ok()
    } else {
        None
    }
    .or_else(|| {
        let dir = path.parent()?;
        for name in [
            "cover.jpg",
            "cover.png",
            "folder.jpg",
            "folder.png",
            "front.jpg",
            "front.png",
            "album.jpg",
            "album.png",
            "Cover.jpg",
            "Folder.jpg",
        ] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                if let Ok(bytes) = fs::read(&candidate) {
                    if let Ok(decoded) = image::load_from_memory(&bytes) {
                        return Some(decoded);
                    }
                }
            }
        }
        None
    })?;

    let thumb = if img.width() > COVER_SIZE_LARGE || img.height() > COVER_SIZE_LARGE {
        img.thumbnail(COVER_SIZE_LARGE, COVER_SIZE_LARGE)
    } else {
        img
    };
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = cache_dir.join(format!("{key}.{seq}.tmp.jpg"));
    thumb
        .to_rgb8()
        .save_with_format(&tmp_path, image::ImageFormat::Jpeg)
        .ok()?;
    if fs::rename(&tmp_path, &out_path).is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    if out_path.exists() {
        Some(out_path.to_string_lossy().to_string())
    } else {
        None
    }
}

/// Extract the original, unresized embedded artwork bytes (or sidecar cover image) directly from disk.
pub fn extract_original_cover_bytes(track_path: &str) -> Option<Vec<u8>> {
    let p = Path::new(track_path);
    let parse_options = ParseOptions::new().parsing_mode(ParsingMode::Relaxed);
    if let Ok(probe) = Probe::open(p) {
        if let Ok(tagged) = probe.options(parse_options).read() {
            let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
            if let Some(pic) = tag.and_then(|t| t.pictures().first()) {
                return Some(pic.data().to_vec());
            }
        }
    }
    if let Ok(tagged) = lofty::read_from_path(p) {
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
        if let Some(pic) = tag.and_then(|t| t.pictures().first()) {
            return Some(pic.data().to_vec());
        }
    }
    if let Some(dir) = p.parent() {
        for name in [
            "cover.jpg",
            "cover.png",
            "folder.jpg",
            "folder.png",
            "front.jpg",
            "front.png",
            "album.jpg",
            "album.png",
            "Cover.jpg",
            "Folder.jpg",
        ] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                if let Ok(bytes) = fs::read(&candidate) {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

/// Extract embedded or folder artwork from `track_path`, write a cached thumbnail to disk
/// if missing, and return the cached thumbnail path.
pub fn ensure_cover_cached_for_track(track_path: &str, album: &str, artist: &str) -> Option<String> {
    let cache_dir = app_data_dir().ok()?.join("cache").join("covers");
    let _ = fs::create_dir_all(&cache_dir);
    let key = format!("{:016x}", fnv1a(&format!("{album}::{artist}")));
    let out_path = cache_dir.join(format!("{key}.jpg"));
    if out_path.is_file() {
        return Some(out_path.to_string_lossy().to_string());
    }
    let bytes = extract_original_cover_bytes(track_path)?;
    let img = image::load_from_memory(&bytes).ok()?;
    let thumb = if img.width() > COVER_SIZE_LARGE || img.height() > COVER_SIZE_LARGE {
        img.thumbnail(COVER_SIZE_LARGE, COVER_SIZE_LARGE)
    } else {
        img
    };
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = cache_dir.join(format!("{key}.{seq}.tmp.jpg"));
    thumb
        .to_rgb8()
        .save_with_format(&tmp_path, image::ImageFormat::Jpeg)
        .ok()?;
    if fs::rename(&tmp_path, &out_path).is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    if out_path.is_file() {
        Some(out_path.to_string_lossy().to_string())
    } else {
        None
    }
}

fn read_sidecar_lrc(path: &Path) -> Option<String> {
    let lrc_path = path.with_extension("lrc");
    fs::read_to_string(lrc_path)
        .ok()
        .filter(|s| !s.trim().is_empty())
}

fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|s| AUDIO_EXTS.contains(&s.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn codec_label(path: &Path, props: &lofty::properties::FileProperties) -> String {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("audio")
        .to_uppercase();
    let sr = props.sample_rate().unwrap_or(0);
    let depth = props.bit_depth().unwrap_or(0);
    let mut parts = Vec::new();
    if depth > 0 {
        parts.push(format!("{depth}-bit"));
    }
    parts.push(ext);
    if sr > 0 {
        parts.push(format!("{:.1}kHz", sr as f32 / 1000.0));
    }
    parts.join(" ")
}

fn track_id(path: &str) -> String {
    format!("trk_{:016x}", fnv1a(path))
}

fn fnv1a(s: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for b in s.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn unix_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn format_duration(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02}")
}

pub fn format_codec_badge(codec: &str) -> String {
    let tokens: Vec<&str> = codec.split_whitespace().take(2).collect();
    if tokens.is_empty() {
        "AUDIO".to_string()
    } else {
        tokens.join(" ")
    }
}

fn normalize_album_key_title(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    let stripped = [
        "(original motion picture soundtrack)",
        "[original motion picture soundtrack]",
        "(original background score)",
        "[original background score]",
        "(original soundtrack)",
        "- original motion picture soundtrack",
    ]
    .iter()
    .fold(lower, |acc, s| acc.replace(s, ""));
    stripped
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn primary_artist_key(raw: &str) -> String {
    let base = raw
        .split([',', '&', ';'])
        .next()
        .unwrap_or(raw)
        .split(" feat.")
        .next()
        .unwrap_or(raw)
        .split(" ft.")
        .next()
        .unwrap_or(raw);
    base.trim().to_lowercase()
}

pub fn build_albums(tracks: &[ScannedTrack]) -> Vec<AlbumInfo> {
    let mut map: HashMap<(String, String), AlbumInfo> = HashMap::new();
    let mut order: Vec<(String, String)> = Vec::new();

    for t in tracks {
        let norm_title = normalize_album_key_title(&t.album);
        let artist_src = t.album_artist.as_deref().unwrap_or(&t.artist);
        let norm_artist = primary_artist_key(artist_src);
        let key = (norm_title, norm_artist);
        let hires = t.bitrate.is_some_and(|b| b > 1500)
            || t.codec.to_lowercase().contains("dsd")
            || t.codec.to_lowercase().contains("24");
        let entry = map.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            AlbumInfo {
                title: t.album.clone(),
                artist: t.album_artist.clone().unwrap_or_else(|| {
                    t.artist
                        .split([',', '&'])
                        .next()
                        .unwrap_or(&t.artist)
                        .trim()
                        .to_string()
                }),
                first_track_path: t.path.clone(),
                track_count: 0,
                duration_ms: 0,
                codec: format_codec_badge(&t.codec),
                art: t.art.clone(),
                cover_file: t.cover_file.clone(),
                is_hires: hires,
            }
        });
        entry.track_count += 1;
        entry.duration_ms += t.duration_ms;
        entry.is_hires |= hires;
        if entry.cover_file.is_none() && t.cover_file.is_some() {
            entry.cover_file = t.cover_file.clone();
        }
    }

    order
        .into_iter()
        .filter_map(|k| map.remove(&k))
        .collect()
}

pub fn build_artists(tracks: &[ScannedTrack]) -> Vec<ArtistInfo> {
    let mut map: HashMap<String, (ArtistInfo, HashSet<String>)> = HashMap::new();
    for t in tracks {
        let name = t.album_artist.as_deref().unwrap_or(&t.artist).trim();
        let key = name.to_lowercase();
        let (info, albums) = map.entry(key).or_insert_with(|| {
            (
                ArtistInfo {
                    name: name.to_string(),
                    track_count: 0,
                    album_count: 0,
                    cover_file: t.cover_file.clone(),
                },
                HashSet::new(),
            )
        });
        info.track_count += 1;
        albums.insert(t.album.to_lowercase());
        info.album_count = albums.len();
        if info.cover_file.is_none() && t.cover_file.is_some() {
            info.cover_file = t.cover_file.clone();
        }
    }
    let mut artists: Vec<ArtistInfo> = map.into_values().map(|(a, _)| a).collect();
    artists.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    artists
}

fn is_under_any_watched(track_path: &str, watched: &[String]) -> bool {
    let tp = Path::new(track_path);
    watched.iter().any(|dir| tp.starts_with(Path::new(dir)))
}

pub fn remove_watched_folder(folder: &str) -> Result<Vec<String>, String> {
    let mut conn = open_db()?;
    conn.execute("DELETE FROM watched_folders WHERE path = ?1", params![folder])
        .map_err(|e| e.to_string())?;
    let remaining = load_watched_folders(&conn);

    let mut removed = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT path FROM tracks")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for p in rows.flatten() {
            if remaining.is_empty() || !is_under_any_watched(&p, &remaining) {
                removed.push(p);
            }
        }
    }

    if remaining.is_empty() {
        conn.execute("DELETE FROM tracks", [])
            .map_err(|e| e.to_string())?;
    } else if !removed.is_empty() {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for p in &removed {
            let _ = tx.execute("DELETE FROM tracks WHERE path = ?1", params![p]);
        }
        tx.commit().map_err(|e| e.to_string())?;
    }

    Ok(removed)
}

pub fn prune_missing_tracks() -> Result<Vec<String>, String> {
    let mut conn = open_db()?;
    let mut missing = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT path FROM tracks")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for p in rows.flatten() {
            if !Path::new(&p).exists() {
                missing.push(p);
            }
        }
    }
    if !missing.is_empty() {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for p in &missing {
            let _ = tx.execute("DELETE FROM tracks WHERE path = ?1", params![p]);
        }
        tx.commit().map_err(|e| e.to_string())?;
    }
    Ok(missing)
}

pub fn clear_cover_cache() -> Result<(), String> {
    let cache_dir = app_data_dir()?.join("cache").join("covers");
    if cache_dir.exists() {
        fs::remove_dir_all(&cache_dir).map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
    Ok(())
}

/// Clear cached cover thumbnails, reset `cover_file` in SQLite, force a full rescan
/// across all watched directories & existing tracks, and re-extract embedded or folder artwork.
pub fn rebuild_artwork_cache() -> Result<Vec<ScannedTrack>, String> {
    clear_cover_cache()?;
    let watched: Vec<String>;
    {
        let mut conn = open_db()?;
        watched = load_watched_folders(&conn);
        if watched.is_empty() {
            conn.execute("DELETE FROM tracks", [])
                .map_err(|e| e.to_string())?;
            return Ok(Vec::new());
        }
        let mut unwatched = Vec::new();
        {
            let mut stmt = conn
                .prepare("SELECT path FROM tracks")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            for p in rows.flatten() {
                if !is_under_any_watched(&p, &watched) {
                    unwatched.push(p);
                }
            }
        }
        if !unwatched.is_empty() {
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            for p in &unwatched {
                let _ = tx.execute("DELETE FROM tracks WHERE path = ?1", params![p]);
            }
            tx.commit().map_err(|e| e.to_string())?;
        }
        conn.execute("UPDATE tracks SET cover_file = NULL", [])
            .map_err(|e| e.to_string())?;
    }

    let mut all_paths: HashSet<PathBuf> = HashSet::new();
    for folder in &watched {
        let fp = Path::new(folder);
        if fp.exists() {
            for entry in WalkDir::new(fp).follow_links(true).into_iter().flatten() {
                let ep = entry.path();
                if ep.is_file() && is_audio_file(ep) {
                    all_paths.insert(ep.to_path_buf());
                }
            }
        }
    }

    let path_vec: Vec<PathBuf> = all_paths.into_iter().collect();
    if !path_vec.is_empty() {
        let _ = scan_paths(&path_vec)?;
    }

    Ok(load_library()?.tracks)
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    pub last_path: Option<String>,
    #[serde(default)]
    pub position_ms: u64,
    #[serde(default)]
    pub queue: Vec<String>,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default = "default_repeat_off")]
    pub repeat: String,
    #[serde(default = "default_volume_one")]
    pub volume: f32,
}

fn default_repeat_off() -> String {
    "off".to_string()
}

fn default_volume_one() -> f32 {
    1.0
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            last_path: None,
            position_ms: 0,
            queue: Vec::new(),
            shuffle: false,
            repeat: "off".to_string(),
            volume: 1.0,
        }
    }
}

pub fn session_file_path() -> Result<PathBuf, String> {
    let base = dirs::config_dir()
        .or_else(dirs::data_local_dir)
        .ok_or_else(|| "config directory unavailable".to_string())?;
    let dir = base.join("flacbox");
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create config dir: {e}"))?;
    Ok(dir.join("session.json"))
}

pub fn load_session() -> Option<SessionState> {
    let path = session_file_path().ok()?;
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_session(session: &SessionState) -> Result<(), String> {
    let path = session_file_path()?;
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(session).map_err(|e| e.to_string())?;
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

