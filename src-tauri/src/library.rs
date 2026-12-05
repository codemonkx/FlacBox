use std::{
    collections::{HashMap, HashSet},
    fs,
    ops::Deref,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
    time::UNIX_EPOCH,
};

use lofty::config::{ParseOptions, ParsingMode};
use lofty::picture::MimeType;
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use rayon::prelude::*;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

pub const STATE_VERSION: u32 = 1;
pub const DB_VERSION: i64 = 1;
pub const COVER_SIZE_GRID: u32 = 180;
pub const COVER_SIZE_LARGE: u32 = 640;

/// Cap on parallel file-scan threads so HDDs / mounted NTFS volumes don't thrash.
const SCAN_THREADS: usize = 6;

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
    /// Absolute path to the cached cover thumbnail, load with convertFileSrc().
    pub cover_file: Option<String>,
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
pub struct ScanSummary {
    pub imported: usize,
    pub added: usize,
    pub updated: usize,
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

#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub scanned: usize,
    pub total: usize,
    pub current_track: Option<String>,
    pub stage: ScanStage,
}

#[derive(Clone, Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ScanStage {
    Discovering,
    Scanning,
    Saving,
    Done,
}

/// Library data returned by load_library.
#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LibraryData {
    pub tracks: Vec<ScannedTrack>,
    pub watched_folders: Vec<String>,
}

/// Result type for incremental sync.
#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IncrementalSyncResult {
    pub new_tracks: Vec<ScannedTrack>,
    pub removed_paths: Vec<String>,
}

/// One row in the `tracks` table.
#[derive(Clone, Debug)]
struct TrackRow {
    path: String,
    mtime_ms: u64,
    size: u64,
    title: String,
    artist: String,
    album: String,
    album_artist: Option<String>,
    duration_ms: u64,
    codec: String,
    art: String,
    cover_file: Option<String>,
    lrc: Option<String>,
}

impl TrackRow {
    fn into_track(self) -> ScannedTrack {
        let bitrate = if self.size > 0 && self.duration_ms > 0 {
            let dur_sec = self.duration_ms as f64 / 1000.0;
            Some(((self.size as f64 * 8.0) / (dur_sec * 1000.0)).round() as u32)
        } else {
            None
        };
        ScannedTrack {
            id: self.path.clone(),
            path: self.path,
            title: self.title,
            artist: self.artist,
            album: self.album,
            album_artist: self.album_artist,
            duration_ms: self.duration_ms,
            codec: self.codec,
            bitrate,
            size: self.size,
            art: self.art,
            cover_file: self.cover_file.filter(|p| p.ends_with("_180.jpg")),
            lrc: self.lrc,
        }
    }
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

/// Fast dedup key: canonical path + mtime + size (no content reading).
fn file_dedup_key(path: &Path, mtime_ms: u64, size: u64) -> String {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    format!("{}|{}|{}", canonical.to_string_lossy(), mtime_ms, size)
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
    let lrc = tag
        .get(&ItemKey::Lyrics)
        .and_then(|v| v.value().text().map(|s| s.to_string()));
    if let Some(text) = lrc {
        if text.contains('[') && text.contains(']') {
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

/// Downscale a cover to a JPEG thumbnail using Triangle filter.
fn resize_cover(bytes: &[u8], max_size: u32, quality: u8) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = image::GenericImageView::dimensions(&img);
    if w == 0 || h == 0 {
        return None;
    }
    let thumb = img.resize(
        max_size,
        max_size,
        image::imageops::FilterType::Triangle,
    );
    let mut out = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    encoder.encode_image(&thumb).ok()?;
    Some(out)
}

fn hash_path(value: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in value.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn album_cover_file_name(album_key: &str, high_res: bool) -> String {
    if high_res {
        format!("{}_640.jpg", hash_path(album_key))
    } else {
        format!("{}_180.jpg", hash_path(album_key))
    }
}

/// Normalized album key for grouping: album title only (lowercase, trimmed).
fn album_key(album: &str, _album_artist: &Option<String>) -> String {
    let key = album.trim().to_lowercase();
    if key.is_empty() {
        "unknown album".to_string()
    } else {
        key
    }
}

fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app data dir unavailable: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create app data dir: {e}"))?;
    Ok(dir)
}

fn db_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join("library.db"))
}

/// Covers live under app_data/cache/covers so the asset protocol can serve them.
fn cache_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app_data_dir(app)?.join("cache");
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create cache dir: {e}"))?;
    Ok(dir)
}

fn covers_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = cache_dir(app)?.join("covers");
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create covers dir: {e}"))?;
    Ok(dir)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Cached library connection. Opening SQLite, switching WAL on, creating the
/// schema and checking the one-time JSON migration used to happen on *every*
/// call — including the 500 ms state-save path. The connection is opened once
/// and reused; `clear_cache` resets it before deleting the database file.
static DB_CONN: OnceLock<Mutex<Option<Connection>>> = OnceLock::new();

fn db_conn_cell() -> &'static Mutex<Option<Connection>> {
    DB_CONN.get_or_init(|| Mutex::new(None))
}

/// Guard that dereferences to the cached connection and releases the lock when
/// dropped. Long-running work (the parallel scan phase) drops it explicitly so
/// state saves are not blocked for the whole import.
struct DbGuard {
    guard: MutexGuard<'static, Option<Connection>>,
}

impl Deref for DbGuard {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.guard
            .as_ref()
            .expect("library.db connection is initialised while guarded")
    }
}

fn wal_checkpoint_truncate(conn: &Connection) {
    if let Err(e) = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);") {
        eprintln!("[wal_checkpoint] failed: {e}");
    }
}

/// Checkpoint the WAL and close the cached SQLite connection on app exit.
pub fn checkpoint_and_close_db() {
    if let Ok(mut guard) = db_conn_cell().lock() {
        if let Some(conn) = guard.take() {
            wal_checkpoint_truncate(&conn);
            drop(conn);
        }
    }
}

fn open_db(app: &AppHandle) -> Result<DbGuard, String> {
    let mut guard = db_conn_cell()
        .lock()
        .map_err(|_| "library.db lock poisoned".to_string())?;
    if guard.is_none() {
        let path = db_path(app)?;
        let conn =
            Connection::open(&path).map_err(|e| format!("failed to open library.db: {e}"))?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| format!("failed to enable WAL: {e}"))?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|e| format!("failed to set synchronous: {e}"))?;
        init_schema(&conn)?;
        if let Err(e) = migrate_json_if_needed(app, &conn) {
            eprintln!("[migrate] skipped: {e}");
        }
        *guard = Some(conn);
    }
    Ok(DbGuard { guard })
}

fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS meta (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS tracks (
            path         TEXT PRIMARY KEY,
            mtime_ms     INTEGER NOT NULL,
            size         INTEGER NOT NULL,
            title        TEXT NOT NULL,
            artist       TEXT NOT NULL,
            album        TEXT NOT NULL,
            album_artist TEXT,
            duration_ms  INTEGER NOT NULL,
            codec        TEXT NOT NULL,
            art          TEXT NOT NULL,
            cover_file   TEXT,
            lrc          TEXT,
            date_added   INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_tracks_album      ON tracks(album);
        CREATE INDEX IF NOT EXISTS idx_tracks_artist     ON tracks(artist);
        CREATE INDEX IF NOT EXISTS idx_tracks_date_added ON tracks(date_added);
        CREATE TABLE IF NOT EXISTS watched_folders (
            path     TEXT PRIMARY KEY,
            added_at INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS album_covers (
            album_key  TEXT PRIMARY KEY,
            cover_file TEXT NOT NULL,
            updated_at INTEGER NOT NULL DEFAULT 0
        );
        "#,
    )
    .map_err(|e| format!("failed to init schema: {e}"))?;
    conn.execute(
        "INSERT INTO meta(key, value) VALUES('db_version', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![DB_VERSION.to_string()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// One-time import of the legacy JSON cache into SQLite.
fn migrate_json_if_needed(app: &AppHandle, conn: &Connection) -> Result<(), String> {
    let already: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'json_migrated'", [], |r| r.get(0))
        .ok();
    if already.is_some() {
        return Ok(());
    }

    #[derive(Deserialize)]
    struct OldEntry {
        #[serde(rename = "mtimeMs", default)]
        mtime_ms: u64,
        #[serde(default)]
        size: u64,
        #[serde(default)]
        title: String,
        #[serde(default)]
        artist: String,
        #[serde(default)]
        album: String,
        #[serde(rename = "albumArtist", default)]
        album_artist: Option<String>,
        #[serde(rename = "durationMs", default)]
        duration_ms: u64,
        #[serde(default)]
        codec: String,
        #[serde(default)]
        art: String,
        #[serde(rename = "coverFile", default)]
        cover_file: Option<String>,
        #[serde(default)]
        lrc: Option<String>,
    }
    #[derive(Deserialize)]
    struct OldIndex {
        #[serde(default)]
        entries: HashMap<String, OldEntry>,
        #[serde(rename = "watchedFolders", default)]
        watched_folders: Vec<String>,
    }

    let json_path = cache_dir(app)?.join("index.json");
    let mark_done = |conn: &Connection| -> Result<(), String> {
        conn.execute(
            "INSERT INTO meta(key, value) VALUES('json_migrated', '1')
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    };

    let bytes = match fs::read(&json_path) {
        Ok(b) => b,
        Err(_) => return mark_done(conn),
    };
    let parsed: OldIndex = match serde_json::from_slice(&bytes) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[migrate] old index.json unreadable ({e}); rebuilding");
            let _ = fs::remove_file(&json_path);
            return mark_done(conn);
        }
    };

    let covers = covers_dir(app)?;
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    {
        let mut stmt = tx
            .prepare(
                "INSERT INTO tracks
                   (path, mtime_ms, size, title, artist, album, album_artist,
                    duration_ms, codec, art, cover_file, lrc, date_added)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
                 ON CONFLICT(path) DO NOTHING",
            )
            .map_err(|e| e.to_string())?;
        for (path, e) in &parsed.entries {
            let cover_file = e.cover_file.as_ref().map(|f| {
                if Path::new(f).is_absolute() {
                    f.clone()
                } else {
                    covers.join(f).to_string_lossy().to_string()
                }
            });
            stmt.execute(params![
                path,
                e.mtime_ms as i64,
                e.size as i64,
                e.title,
                e.artist,
                e.album,
                e.album_artist,
                e.duration_ms as i64,
                e.codec,
                e.art,
                cover_file,
                e.lrc,
                now_ms(),
            ])
            .map_err(|e| e.to_string())?;
        }
        let mut wf = tx
            .prepare("INSERT OR IGNORE INTO watched_folders(path, added_at) VALUES(?1, ?2)")
            .map_err(|e| e.to_string())?;
        for folder in collapse_nested_folders(&parsed.watched_folders) {
            wf.execute(params![folder, now_ms()]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    eprintln!("[migrate] imported {} tracks from index.json", parsed.entries.len());
    mark_done(conn)?;
    let _ = fs::remove_file(&json_path);
    Ok(())
}

fn load_tracks_map(conn: &Connection) -> HashMap<String, TrackRow> {
    let mut map = HashMap::new();
    let Ok(mut stmt) = conn.prepare(
        "SELECT path, mtime_ms, size, title, artist, album, album_artist,
                duration_ms, codec, art, cover_file, lrc FROM tracks",
    ) else {
        return map;
    };
    let Ok(rows) = stmt.query_map([], |r| {
        Ok(TrackRow {
            path: r.get(0)?,
            mtime_ms: r.get::<_, i64>(1)? as u64,
            size: r.get::<_, i64>(2)? as u64,
            title: r.get(3)?,
            artist: r.get(4)?,
            album: r.get(5)?,
            album_artist: r.get(6)?,
            duration_ms: r.get::<_, i64>(7)? as u64,
            codec: r.get(8)?,
            art: r.get(9)?,
            cover_file: r.get(10)?,
            lrc: r.get(11)?,
        })
    }) else {
        return map;
    };
    for row in rows.flatten() {
        map.insert(row.path.clone(), row);
    }
    map
}

fn load_album_covers(conn: &Connection) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(mut stmt) = conn.prepare("SELECT album_key, cover_file FROM album_covers") else {
        return map;
    };
    let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
    else {
        return map;
    };
    for (k, v) in rows.flatten() {
        map.insert(k, v);
    }
    map
}

fn load_watched_folders(conn: &Connection) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(mut stmt) = conn.prepare("SELECT path FROM watched_folders ORDER BY path") else {
        return out;
    };
    if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
        for r in rows.flatten() {
            out.push(r);
        }
    }
    collapse_nested_folders(&out)
}

/// Drop folders that are already covered by a parent folder in the list, so
/// incremental sync walks the minimum set of roots.
fn collapse_nested_folders(folders: &[String]) -> Vec<String> {
    let mut sorted: Vec<PathBuf> = folders.iter().map(PathBuf::from).collect();
    sorted.sort();
    sorted.dedup();
    let mut out: Vec<String> = Vec::new();
    for p in sorted {
        if out.iter().any(|parent| p.starts_with(parent)) {
            continue;
        }
        out.push(p.to_string_lossy().to_string());
    }
    out
}

/// Load the full library from SQLite (tracks + watched folders).
pub fn load_library(app: &AppHandle) -> Result<LibraryData, String> {
    let conn = open_db(app)?;
    let mut stmt = conn
        .prepare(
            "SELECT path, mtime_ms, size, title, artist, album, album_artist,
                    duration_ms, codec, art, cover_file, lrc
             FROM tracks ORDER BY date_added DESC, path",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(TrackRow {
                path: r.get(0)?,
                mtime_ms: r.get::<_, i64>(1)? as u64,
                size: r.get::<_, i64>(2)? as u64,
                title: r.get(3)?,
                artist: r.get(4)?,
                album: r.get(5)?,
                album_artist: r.get(6)?,
                duration_ms: r.get::<_, i64>(7)? as u64,
                codec: r.get(8)?,
                art: r.get(9)?,
                cover_file: r.get(10)?,
                lrc: r.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let tracks: Vec<ScannedTrack> = rows.flatten().map(TrackRow::into_track).collect();
    let watched_folders = load_watched_folders(&conn);
    Ok(LibraryData {
        tracks,
        watched_folders,
    })
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let mtime_ms = modified.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
    Some((mtime_ms, meta.len()))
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

/// Intermediate track data produced by the parallel scan phase.
struct TrackData {
    title: String,
    artist: String,
    album: String,
    album_artist: Option<String>,
    duration_ms: u64,
    codec: String,
    bitrate: Option<u32>,
    art: String,
    lrc: Option<String>,
    mtime_ms: u64,
    size: u64,
    album_key: String,
}

struct ScannedFile {
    path: String,
    result: Result<TrackData, String>,
}

fn scan_one(raw: &str, existing: &HashMap<String, TrackRow>) -> ScannedFile {
    let path = PathBuf::from(raw);
    if !path.is_file() {
        return ScannedFile {
            path: raw.to_string(),
            result: Err("not a file".to_string()),
        };
    }
    let Some((mtime_ms, size)) = file_stamp(&path) else {
        return ScannedFile {
            path: raw.to_string(),
            result: Err("stat failed".to_string()),
        };
    };

    // Fast cache hit: unchanged file, reuse stored metadata + cover.
    if let Some(entry) = existing.get(raw) {
        if entry.mtime_ms == mtime_ms && entry.size == size {
            return ScannedFile {
                path: raw.to_string(),
                result: Ok(TrackData {
                    title: entry.title.clone(),
                    artist: entry.artist.clone(),
                    album: entry.album.clone(),
                    album_artist: entry.album_artist.clone(),
                    duration_ms: entry.duration_ms,
                    codec: entry.codec.clone(),
                    bitrate: if size > 0 && entry.duration_ms > 0 {
                        let dur_sec = entry.duration_ms as f64 / 1000.0;
                        Some(((size as f64 * 8.0) / (dur_sec * 1000.0)).round() as u32)
                    } else {
                        None
                    },
                    art: entry.art.clone(),
                    lrc: entry.lrc.clone(),
                    mtime_ms,
                    size,
                    album_key: album_key(&entry.album, &entry.album_artist),
                }),
            };
        }
    }

    let parse_options = ParseOptions::new().parsing_mode(ParsingMode::Relaxed);
    let tagged = match Probe::open(&path)
        .map(|p| p.options(parse_options))
        .and_then(|p| p.read())
    {
        Ok(t) => t,
        Err(e) => {
            return ScannedFile {
                path: raw.to_string(),
                result: Err(e.to_string()),
            }
        }
    };
    let props = tagged.properties();
    let duration_ms = props.duration().as_millis() as u64;
    let duration_sec = duration_ms as f64 / 1000.0;
    let bitrate = props
        .audio_bitrate()
        .filter(|&b| b > 0)
        .or_else(|| props.overall_bitrate().filter(|&b| b > 0))
        .or_else(|| {
            if duration_sec > 0.0 && size > 0 {
                Some(((size as f64 * 8.0) / (duration_sec * 1000.0)).round() as u32)
            } else {
                None
            }
        });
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
    let album_artist = tag
        .and_then(|t| {
            t.get(&ItemKey::AlbumArtist)
                .and_then(|v| v.value().text().map(|s| s.to_string()))
        })
        .filter(|s| !s.trim().is_empty());

    let codec = codec_label(&path, props);
    let art = art_from_seed(&album);
    let key = album_key(&album, &album_artist);
    // Covers are no longer decoded during import: that was the dominant cost of
    // a folder scan. They are extracted on demand the first time artwork is
    // visible (see `extract_album_cover`).
    let lrc = extract_lrc(&tagged).or_else(|| sidecar_lrc(&path));

    ScannedFile {
        path: raw.to_string(),
        result: Ok(TrackData {
            title,
            artist,
            album,
            album_artist,
            duration_ms,
            codec,
            bitrate,
            art,
            lrc,
            mtime_ms,
            size,
            album_key: key,
        }),
    }
}

/// Write a resized cover to disk and return its absolute path.
fn write_cover(bytes: &[u8], covers: &Path, album_key: &str, high_res: bool) -> Option<String> {
    let (max_size, quality) = if high_res {
        (COVER_SIZE_LARGE, 88)
    } else {
        (COVER_SIZE_GRID, 82)
    };
    let thumb = resize_cover(bytes, max_size, quality).unwrap_or_else(|| bytes.to_vec());
    let path = covers.join(album_cover_file_name(album_key, high_res));
    if fs::create_dir_all(covers).is_err() || fs::write(&path, &thumb).is_err() {
        return None;
    }
    Some(path.to_string_lossy().to_string())
}

/// Longest common ancestor directory of a set of file paths.
fn common_ancestor(paths: &[String]) -> Option<PathBuf> {
    let mut iter = paths.iter();
    let first = PathBuf::from(iter.next()?);
    let mut acc: Vec<_> = first.parent()?.components().map(|c| c.as_os_str().to_owned()).collect();
    for p in iter {
        let parent = PathBuf::from(p);
        let comps: Vec<_> = parent
            .parent()?
            .components()
            .map(|c| c.as_os_str().to_owned())
            .collect();
        let mut len = 0;
        while len < acc.len() && len < comps.len() && acc[len] == comps[len] {
            len += 1;
        }
        acc.truncate(len);
    }
    if acc.is_empty() {
        return None;
    }
    let mut out = PathBuf::new();
    for c in acc {
        out.push(c);
    }
    Some(out)
}

/// Scan the given files. Runs the whole pipeline synchronously (call from a
/// blocking context / spawn_blocking); heavy work is parallelised internally
/// with a bounded rayon pool.
pub fn scan_paths(app: &AppHandle, paths: Vec<String>) -> ScanResult {
    let total = paths.len();
    if total == 0 {
        return ScanResult {
            tracks: Vec::new(),
            skipped: Vec::new(),
            duplicates: Vec::new(),
        };
    }

    let covers = match covers_dir(app) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[scan_paths] covers dir failed: {e}");
            return ScanResult {
                tracks: Vec::new(),
                skipped: vec![e],
                duplicates: Vec::new(),
            };
        }
    };

    // Load the dedup/cover indexes, then release the connection so the parallel
    // metadata pass does not block the 500 ms state-save path.
    let (existing, known_album_covers) = {
        let conn = match open_db(app) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[scan_paths] db open failed: {e}");
                return ScanResult {
                    tracks: Vec::new(),
                    skipped: vec![e],
                    duplicates: Vec::new(),
                };
            }
        };
        (load_tracks_map(&conn), load_album_covers(&conn))
    };

    let throttle = std::time::Duration::from_millis(250);
    let mut last_emit_at = std::time::Instant::now() - throttle;
    let mut emit = |stage: ScanStage, scanned: usize, current: Option<String>, force: bool| {
        let now = std::time::Instant::now();
        if force || scanned == total || now.duration_since(last_emit_at) >= throttle {
            let _ = app.emit(
                "library-scan-progress",
                ScanProgress {
                    scanned,
                    total,
                    current_track: current,
                    stage,
                },
            );
            last_emit_at = now;
        }
    };

    emit(ScanStage::Discovering, 0, None, true);
    emit(ScanStage::Scanning, 0, None, true);

    // Phase 1: bounded parallel metadata extraction.
    let pool = match rayon::ThreadPoolBuilder::new().num_threads(SCAN_THREADS).build() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[scan_paths] rayon pool failed: {e}");
            return ScanResult {
                tracks: Vec::new(),
                skipped: vec![e.to_string()],
                duplicates: Vec::new(),
            };
        }
    };
    let scanned: Vec<ScannedFile> = pool.install(|| {
        paths
            .par_iter()
            .map(|raw| scan_one(raw, &existing))
            .collect()
    });

    // Phase 2: sequential merge, dedup, progress.
    let mut tracks: Vec<ScannedTrack> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut duplicates: Vec<String> = Vec::new();
    let mut seen_dedup: HashMap<String, String> = HashMap::new();
    let mut rows_to_upsert: Vec<TrackRow> = Vec::new();
    let mut scanned_count = 0usize;

    for ScannedFile { path: raw, result } in scanned {
        scanned_count += 1;
        emit(ScanStage::Scanning, scanned_count, Some(raw.clone()), false);

        let data = match result {
            Ok(d) => d,
            Err(e) => {
                skipped.push(format!("{raw}: {e}"));
                continue;
            }
        };

        let dedup_key = file_dedup_key(Path::new(&raw), data.mtime_ms, data.size);
        if let Some(prior) = seen_dedup.get(&dedup_key) {
            duplicates.push(format!("{raw} (duplicate of {prior})"));
            continue;
        }
        seen_dedup.insert(dedup_key, raw.clone());

        // Reuse a thumbnail that was already extracted for this album. Missing
        // covers are extracted lazily on first display (extract_album_cover).
        let cover_file: Option<String> = known_album_covers
            .get(&data.album_key)
            .filter(|p| Path::new(p).exists())
            .cloned();

        rows_to_upsert.push(TrackRow {
            path: raw.clone(),
            mtime_ms: data.mtime_ms,
            size: data.size,
            title: data.title.clone(),
            artist: data.artist.clone(),
            album: data.album.clone(),
            album_artist: data.album_artist.clone(),
            duration_ms: data.duration_ms,
            codec: data.codec.clone(),
            art: data.art.clone(),
            cover_file: cover_file.clone(),
            lrc: data.lrc.clone(),
        });

        tracks.push(ScannedTrack {
            id: raw.clone(),
            path: raw,
            title: data.title,
            artist: data.artist,
            album: data.album,
            album_artist: data.album_artist,
            duration_ms: data.duration_ms,
            codec: data.codec,
            bitrate: data.bitrate,
            size: data.size,
            art: data.art,
            cover_file,
            lrc: data.lrc,
        });
    }

    // Phase 3: single transaction for all upserts (+ watched folders).
    emit(ScanStage::Saving, scanned_count, None, true);
    let write_result = (|| -> Result<(), String> {
        let conn = open_db(app)?;
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO tracks
                       (path, mtime_ms, size, title, artist, album, album_artist,
                        duration_ms, codec, art, cover_file, lrc, date_added)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,
                             COALESCE((SELECT date_added FROM tracks WHERE path = ?1), ?13))
                     ON CONFLICT(path) DO UPDATE SET
                        mtime_ms = excluded.mtime_ms,
                        size = excluded.size,
                        title = excluded.title,
                        artist = excluded.artist,
                        album = excluded.album,
                        album_artist = excluded.album_artist,
                        duration_ms = excluded.duration_ms,
                        codec = excluded.codec,
                        art = excluded.art,
                        cover_file = COALESCE(excluded.cover_file, tracks.cover_file),
                        lrc = excluded.lrc",
                )
                .map_err(|e| e.to_string())?;
            let ts = now_ms();
            for row in &rows_to_upsert {
                stmt.execute(params![
                    row.path,
                    row.mtime_ms as i64,
                    row.size as i64,
                    row.title,
                    row.artist,
                    row.album,
                    row.album_artist,
                    row.duration_ms as i64,
                    row.codec,
                    row.art,
                    row.cover_file,
                    row.lrc,
                    ts,
                ])
                .map_err(|e| e.to_string())?;
            }

            // Persist the scanned folder(s) for incremental sync.
            if paths.len() > 1 {
                if let Some(folder) = common_ancestor(&paths) {
                    if folder.parent().is_some() {
                        tx.execute(
                            "INSERT OR IGNORE INTO watched_folders(path, added_at) VALUES(?1, ?2)",
                            params![folder.to_string_lossy().to_string(), ts],
                        )
                        .map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        // Reuse the cached connection for the orphan-cover sweep.
        gc_covers(&conn, &covers);
        wal_checkpoint_truncate(&conn);
        Ok(())
    })();

    if let Err(e) = write_result {
        eprintln!("[scan_paths] db write failed: {e}");
        skipped.push(format!("db write failed: {e}"));
    }

    emit(ScanStage::Done, scanned_count, None, true);

    ScanResult {
        tracks,
        skipped,
        duplicates,
    }
}

/// Lazily extract the cover for one album and cache it on disk + in SQLite.
///
/// Called by the UI the first time artwork for an album becomes visible, so a
/// bulk import only has to read audio metadata.
pub fn extract_album_cover(
    app: &AppHandle,
    album: &str,
    high_res: bool,
) -> Result<Option<String>, String> {
    let key = album_key(album, &None);
    let covers = covers_dir(app)?;
    let target_path = covers.join(album_cover_file_name(&key, high_res));
    if target_path.exists() {
        return Ok(Some(target_path.to_string_lossy().to_string()));
    }

    // Look up an existing thumbnail and the album's track list, then release the
    // connection before decoding so the (slow) image work does not block other
    // database users such as the debounced state save.
    let candidates: Vec<String> = {
        let conn = open_db(app)?;
        if !high_res {
            if let Some(path) = load_album_covers(&conn).get(&key) {
                if path.ends_with("_180.jpg") && Path::new(path).exists() {
                    return Ok(Some(path.clone()));
                }
            }
        }
        let mut candidates = Vec::new();
        let mut stmt = conn
            .prepare("SELECT path, album FROM tracks")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;
        for row in rows.flatten() {
            let (path, track_album) = row;
            if album_key(&track_album, &None) == key {
                candidates.push(path);
            }
        }
        candidates
    };

    // Try a handful of tracks: albums normally share artwork, and probing every
    // file in a large album just to find a missing cover is wasteful.
    for raw in candidates.iter().take(3) {
        let path = PathBuf::from(raw);
        if !path.is_file() {
            continue;
        }
        let bytes = match Probe::open(&path).and_then(|p| p.read()) {
            Ok(tagged) => extract_cover(&tagged).or_else(|| sidecar_cover(&path)),
            Err(_) => sidecar_cover(&path),
        };
        let Some((bytes, _)) = bytes else {
            continue;
        };
        let Some(abs) = write_cover(&bytes, &covers, &key, high_res) else {
            continue;
        };

        if !high_res {
            // Cache 256x256 grid cover in SQLite so the next launch hydrates instantly.
            let conn = open_db(app)?;
            conn.execute(
                "INSERT INTO album_covers(album_key, cover_file, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(album_key) DO UPDATE SET
                    cover_file = excluded.cover_file,
                    updated_at = excluded.updated_at",
                params![key, abs, now_ms()],
            )
            .map_err(|e| e.to_string())?;
            for candidate in &candidates {
                conn.execute(
                    "UPDATE tracks SET cover_file = ?1 WHERE path = ?2",
                    params![abs, candidate],
                )
                .map_err(|e| e.to_string())?;
            }
            wal_checkpoint_truncate(&conn);
        }
        return Ok(Some(abs));
    }

    Ok(None)
}

/// Delete cover files not referenced by any track or album cache row.
fn gc_covers(conn: &Connection, covers: &Path) {
    let Ok(entries) = fs::read_dir(covers) else {
        return;
    };
    let mut referenced: HashSet<String> = HashSet::new();
    if let Ok(mut stmt) = conn.prepare("SELECT cover_file FROM tracks WHERE cover_file IS NOT NULL") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
            for p in rows.flatten() {
                if let Some(name) = Path::new(&p).file_name() {
                    referenced.insert(name.to_string_lossy().to_string());
                }
            }
        }
    }
    if let Ok(mut stmt) = conn.prepare("SELECT cover_file FROM album_covers") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
            for p in rows.flatten() {
                if let Some(name) = Path::new(&p).file_name() {
                    referenced.insert(name.to_string_lossy().to_string());
                }
            }
        }
    }
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !referenced.contains(&name) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Remove tracks (and their covers) whose files are no longer in the library.
pub fn prune_cache(app: &AppHandle, keep_paths: Vec<String>) -> Result<(), String> {
    let conn = open_db(app)?;
    let keep: HashSet<String> = keep_paths.into_iter().collect();
    let existing = load_tracks_map(&conn);
    let to_remove: Vec<String> = existing
        .keys()
        .filter(|p| !keep.contains(*p))
        .cloned()
        .collect();
    if !to_remove.is_empty() {
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        {
            let mut stmt = tx
                .prepare("DELETE FROM tracks WHERE path = ?1")
                .map_err(|e| e.to_string())?;
            for p in &to_remove {
                stmt.execute(params![p]).map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        if let Ok(covers) = covers_dir(app) {
            gc_covers(&conn, &covers);
        }
        wal_checkpoint_truncate(&conn);
    }
    Ok(())
}

/// Incremental sync: rescan watched folders for new/removed files.
pub fn incremental_sync(app: &AppHandle) -> Result<IncrementalSyncResult, String> {
    let (watched_folders, indexed) = {
        let conn = open_db(app)?;
        let folders = load_watched_folders(&conn);
        if folders.is_empty() {
            return Ok(IncrementalSyncResult {
                new_tracks: Vec::new(),
                removed_paths: Vec::new(),
            });
        }
        let indexed: HashSet<String> = load_tracks_map(&conn).into_keys().collect();
        (folders, indexed)
    };

    let unmounted_roots: Vec<&str> = watched_folders
        .iter()
        .map(String::as_str)
        .filter(|folder| !Path::new(folder).exists())
        .collect();
    let is_under_unmounted = |p: &str| -> bool {
        let path = Path::new(p);
        unmounted_roots.iter().any(|root| path.starts_with(root))
    };

    let audio_extensions = [
        "flac", "wav", "mp3", "m4a", "aac", "ogg", "opus", "alac", "aiff",
    ];
    let mut discovered: Vec<String> = Vec::new();
    for folder in &watched_folders {
        if !Path::new(folder).exists() {
            continue;
        }
        for entry in walkdir::WalkDir::new(folder)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                    if audio_extensions.contains(&ext.to_lowercase().as_str()) {
                        discovered.push(entry.path().to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    let discovered_set: HashSet<String> = discovered.iter().cloned().collect();

    let new_paths: Vec<String> = discovered
        .iter()
        .filter(|p| !indexed.contains(*p))
        .cloned()
        .collect();

    // Safety guard: if we found nothing but the library is non-empty, assume a
    // transient failure (unmounted drive, permission error, ...) and do not
    // treat the entire library as removed. Also never prune tracks under an
    // unmounted watched-folder root.
    let removed_paths: Vec<String> = if discovered_set.is_empty() && !indexed.is_empty() {
        eprintln!("[incremental_sync] discovery empty; skipping removal to protect the library");
        Vec::new()
    } else {
        // Only drop tracks whose file is actually gone and whose watched root is mounted.
        indexed
            .iter()
            .filter(|p| !is_under_unmounted(p) && !Path::new(p.as_str()).exists())
            .cloned()
            .collect()
    };

    let new_tracks = if new_paths.is_empty() {
        Vec::new()
    } else {
        scan_paths(app, new_paths).tracks
    };

    if !removed_paths.is_empty() {
        // Keep every track that still exists on disk (or lives under an unmounted
        // watched root) plus anything just discovered.
        let keep: Vec<String> = indexed
            .iter()
            .filter(|p| is_under_unmounted(p) || Path::new(p.as_str()).exists())
            .cloned()
            .chain(discovered_set.iter().cloned())
            .collect();
        let _ = prune_cache(app, keep);
    }

    Ok(IncrementalSyncResult {
        new_tracks,
        removed_paths,
    })
}

pub fn cache_stats(app: &AppHandle) -> CacheStats {
    let conn = match open_db(app) {
        Ok(c) => c,
        Err(_) => {
            return CacheStats {
                entries: 0,
                bytes: 0,
                path: String::new(),
            }
        }
    };
    let entries: usize = conn
        .query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0) as usize;

    let mut bytes = 0u64;
    if let Ok(p) = db_path(app) {
        for suffix in ["", "-wal", "-shm"] {
            let mut f = p.clone().into_os_string();
            f.push(suffix);
            if let Ok(meta) = fs::metadata(PathBuf::from(f)) {
                bytes += meta.len();
            }
        }
    }
    if let Ok(dir) = covers_dir(app) {
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.flatten() {
                if let Ok(meta) = e.metadata() {
                    bytes += meta.len();
                }
            }
        }
    }

    CacheStats {
        entries,
        bytes,
        path: app
            .path()
            .app_data_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
    }
}

pub fn clear_cache(app: &AppHandle) -> Result<(), String> {
    let dir = app_data_dir(app)?;
    // Hold the cached-connection lock while deleting: otherwise another thread
    // could reopen library.db between the reset and the file removal, leaving
    // the app writing into an unlinked database.
    let mut guard = db_conn_cell()
        .lock()
        .map_err(|_| "library.db lock poisoned".to_string())?;
    *guard = None;
    let db = dir.join("library.db");
    for suffix in ["", "-wal", "-shm"] {
        let mut f = db.clone().into_os_string();
        f.push(suffix);
        let _ = fs::remove_file(PathBuf::from(f));
    }
    let cache = dir.join("cache");
    if cache.exists() {
        fs::remove_dir_all(&cache).map_err(|e| format!("failed to clear cache: {e}"))?;
    }
    drop(guard);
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
    /// Watched music folders (mirrored for the UI; the DB is authoritative).
    #[serde(default)]
    pub watched_folders: Option<Vec<String>>,
}

pub fn state_path(app: &AppHandle) -> Result<PathBuf, String> {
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
    if state.version > STATE_VERSION {
        state.version = STATE_VERSION;
    }
    state
}

pub fn load_state(app: &AppHandle) -> PersistedState {
    let mut state = match state_path(app) {
        Ok(path) => fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default(),
        Err(_) => PersistedState::default(),
    };
    // The DB is authoritative for watched folders.
    if let Ok(conn) = open_db(app) {
        let folders = load_watched_folders(&conn);
        if !folders.is_empty() {
            state.watched_folders = Some(folders);
        }
    }
    normalize_persisted_state(state)
}

pub fn save_state(app: &AppHandle, state: &PersistedState) -> Result<(), String> {
    let path = state_path(app)?;
    let mut normalized = state.clone();
    normalized.version = STATE_VERSION;
    let bytes = serde_json::to_vec_pretty(&normalized).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| e.to_string())?;

    // Mirror the UI's watched-folder list into the DB so incremental sync sees it.
    if let Some(folders) = &state.watched_folders {
        if let Ok(conn) = open_db(app) {
            if let Err(e) = sync_watched_folders(&conn, folders) {
                eprintln!("[save_state] watched-folder sync failed: {e}");
            }
        }
    }
    Ok(())
}

/// Replace the watched_folders table with the given list.
fn sync_watched_folders(conn: &Connection, folders: &[String]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM watched_folders", [])
        .map_err(|e| e.to_string())?;
    let ts = now_ms();
    {
        let mut stmt = tx
            .prepare("INSERT OR IGNORE INTO watched_folders(path, added_at) VALUES(?1, ?2)")
            .map_err(|e| e.to_string())?;
        for folder in collapse_nested_folders(folders) {
            stmt.execute(params![folder, ts]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    wal_checkpoint_truncate(conn);
    Ok(())
}

/// Recursively collect audio file paths from a folder.
#[tauri::command]
pub async fn scan_audio_folder(path: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let audio_extensions = [
            "flac", "wav", "mp3", "m4a", "aac", "ogg", "opus", "alac", "aiff",
        ];
        let mut paths = Vec::new();
        for entry in walkdir::WalkDir::new(&path)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                    if audio_extensions.contains(&ext.to_lowercase().as_str()) {
                        paths.push(entry.path().to_string_lossy().to_string());
                    }
                }
            }
        }
        paths
    })
    .await
    .map_err(|e| e.to_string())
}

/// Run `scan_paths` synchronously, returning only lightweight summary counts.
pub fn scan_paths_summary(app: &AppHandle, paths: Vec<String>) -> ScanSummary {
    let existing_paths: HashSet<String> = open_db(app)
        .map(|conn| load_tracks_map(&conn).into_keys().collect())
        .unwrap_or_default();
    let result = scan_paths(app, paths);
    let added = result
        .tracks
        .iter()
        .filter(|t| !existing_paths.contains(&t.path))
        .count();
    let updated = result.tracks.len().saturating_sub(added);
    ScanSummary {
        imported: result.tracks.len(),
        added,
        updated,
        skipped: result.skipped,
        duplicates: result.duplicates,
    }
}

/// Async entry point: run the whole scan pipeline on a blocking thread,
/// writing directly to SQLite and returning only a lightweight summary.
pub async fn scan_library(app: AppHandle, paths: Vec<String>) -> Result<ScanSummary, String> {
    tauri::async_runtime::spawn_blocking(move || scan_paths_summary(&app, paths))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        conn
    }

    fn sample_row(path: &str) -> TrackRow {
        TrackRow {
            path: path.to_string(),
            mtime_ms: 1,
            size: 2,
            title: "t".into(),
            artist: "a".into(),
            album: "al".into(),
            album_artist: None,
            duration_ms: 3,
            codec: "FLAC".into(),
            art: "sunset".into(),
            cover_file: None,
            lrc: None,
        }
    }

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
    fn schema_is_created() {
        let conn = mem_conn();
        let tables: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table'
                 AND name IN ('tracks','watched_folders','album_covers','meta')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 4);
    }

    #[test]
    fn upsert_and_load_roundtrip() {
        let conn = mem_conn();
        conn.execute(
            "INSERT INTO tracks
               (path, mtime_ms, size, title, artist, album, album_artist,
                duration_ms, codec, art, cover_file, lrc, date_added)
             VALUES ('a.flac',1,2,'t','a','al',NULL,3,'FLAC','sunset',NULL,NULL,10)",
            [],
        )
        .unwrap();
        let map = load_tracks_map(&conn);
        assert_eq!(map.len(), 1);
        assert_eq!(map["a.flac"].album, "al");
        // Upsert same path updates, does not duplicate.
        conn.execute(
            "INSERT INTO tracks
               (path, mtime_ms, size, title, artist, album, album_artist,
                duration_ms, codec, art, cover_file, lrc, date_added)
             VALUES ('a.flac',9,9,'t2','a','al',NULL,3,'FLAC','sunset',NULL,NULL,10)
             ON CONFLICT(path) DO UPDATE SET title = excluded.title",
            [],
        )
        .unwrap();
        let map = load_tracks_map(&conn);
        assert_eq!(map.len(), 1);
        assert_eq!(map["a.flac"].title, "t2");
    }

    #[test]
    fn album_key_groups_by_name_only() {
        assert_eq!(album_key("Album", &Some("Artist".to_string())), "album");
        assert_eq!(album_key("Album", &None), "album");
        assert_eq!(album_key("  ", &None), "unknown album");
    }

    #[test]
    fn file_dedup_key_works() {
        let key = file_dedup_key(Path::new("/music/track.flac"), 1000, 2000);
        assert!(key.contains("/music/track.flac"));
        assert!(key.contains("1000"));
        assert!(key.contains("2000"));
    }

    #[test]
    fn collapse_drops_nested_folders() {
        let folders = vec![
            "/music".to_string(),
            "/music/album1".to_string(),
            "/music/album1/disc1".to_string(),
            "/other".to_string(),
            "/music".to_string(),
        ];
        let out = collapse_nested_folders(&folders);
        assert_eq!(out, vec!["/music".to_string(), "/other".to_string()]);
    }

    #[test]
    fn common_ancestor_finds_shared_dir() {
        let paths = vec![
            "/music/Album1/01.flac".to_string(),
            "/music/Album1/02.flac".to_string(),
            "/music/Album2/01.flac".to_string(),
        ];
        let anc = common_ancestor(&paths).unwrap();
        assert_eq!(anc, PathBuf::from("/music"));
    }

    #[test]
    fn gc_removes_unreferenced_covers() {
        let conn = mem_conn();
        let dir = std::env::temp_dir().join(format!("flacbox-gc-{}", std::process::id()));
        let covers = dir.join("covers");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&covers).unwrap();
        fs::write(covers.join("keep.cover"), b"ok").unwrap();
        fs::write(covers.join("drop.cover"), b"old").unwrap();
        let mut row = sample_row("a.flac");
        row.cover_file = Some(covers.join("keep.cover").to_string_lossy().to_string());
        conn.execute(
            "INSERT INTO tracks
               (path, mtime_ms, size, title, artist, album, album_artist,
                duration_ms, codec, art, cover_file, lrc, date_added)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,10)",
            params![
                row.path,
                row.mtime_ms as i64,
                row.size as i64,
                row.title,
                row.artist,
                row.album,
                row.album_artist,
                row.duration_ms as i64,
                row.codec,
                row.art,
                row.cover_file,
                row.lrc
            ],
        )
        .unwrap();
        gc_covers(&conn, &covers);
        assert!(covers.join("keep.cover").exists());
        assert!(!covers.join("drop.cover").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
