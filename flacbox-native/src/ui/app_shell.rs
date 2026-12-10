use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    path::PathBuf,
    sync::mpsc,
    thread,
    time::Duration,
};

use egui::{
    CursorIcon, Frame, Key, Margin, ResizeDirection, Stroke, ViewportCommand,
};

use crate::{
    audio::AudioEngine,
    bitperfect::OutputMode,
    desktop_media::{DesktopMedia, MediaCmd, MediaState},
    library_store::{
        build_albums, build_artists, incremental_sync, load_library, load_session,
        load_state, load_track_lrc, prune_missing_tracks, rebuild_artwork_cache,
        remove_watched_folder, save_session, save_state, scan_paths, AlbumInfo, ArtistInfo,
        PersistedState, ScannedTrack, SessionState,
    },
    library_watcher::{LibraryWatcher, SyncBatch},
};

use super::{
    album_art::{decode_original_cover_image, CoverTextureCache},
    lyrics_view::{render_lyrics_overlay, LyricsAction, LyricsViewState},
    sidebar::{render_sidebar, NavView, SidebarAction},
    transport_bar::{render_transport_bar, TransportAction},
    up_next::{render_up_next_popover, UpNextAction},
    views::{
        album_detail::render_album_detail,
        albums_grid::{render_albums_view, render_recently_added},
        lists::{render_artists_view, render_favorites_view, render_search_results, render_songs_view},
        settings::render_settings_view,
        welcome::render_welcome,
        ViewAction,
    },
};

enum IpcCmd {
    Raise,
    OpenFile(String),
}

enum BgEvent {
    Loaded {
        tracks: Vec<ScannedTrack>,
        watched_folders: Vec<String>,
        state: PersistedState,
        devices: Vec<String>,
    },
    Synced {
        new_tracks: Vec<ScannedTrack>,
        removed_paths: Vec<String>,
    },
    Imported(Vec<ScannedTrack>),
    ArtworkRebuilt(Vec<ScannedTrack>),
    ActiveLrc {
        path: String,
        lrc: Option<String>,
    },
    ActiveCover {
        path: String,
        image: Option<egui::ColorImage>,
    },
}

pub struct FlacBoxApp {
    audio: AudioEngine,
    media: DesktopMedia,
    covers: CoverTextureCache,
    active_cover_path: Option<String>,
    active_cover_texture: Option<egui::TextureHandle>,
    tracks: Vec<ScannedTrack>,
    track_index_by_path: HashMap<String, usize>,
    albums: Vec<AlbumInfo>,
    recent_albums: Vec<AlbumInfo>,
    hires_albums: Vec<AlbumInfo>,
    artists: Vec<ArtistInfo>,
    cached_album_detail_name: Option<String>,
    cached_album_detail_indices: Vec<usize>,
    active_track_lrc_path: Option<String>,
    active_track_with_lrc: Option<ScannedTrack>,
    watched_folders: Vec<String>,
    devices: Vec<String>,
    selected_device: Option<String>,
    current_path: Option<String>,
    queue: Vec<String>,
    history: Vec<String>,
    active_view: NavView,
    selected_album: Option<String>,
    album_origin_rect: Option<egui::Rect>,
    album_detail_open: bool,
    album_detail_t: f32,
    albums_scroll_y: f32,
    recently_added_scroll_y: f32,
    songs_scroll_y: f32,
    selected_artist: Option<String>,
    lyrics_open: bool,
    lyrics_transition: f32,
    lyrics_transition_from: f32,
    lyrics_transition_start: Option<std::time::Instant>,
    lyrics_transition_last_tick: Option<std::time::Instant>,
    lyrics_transition_elapsed: f32,
    pill_artwork_rect: Option<egui::Rect>,
    volume_icon_rect: Option<egui::Rect>,
    volume_popover_rect: Option<egui::Rect>,
    last_volume_scroll_time: Option<std::time::Instant>,
    lyrics_state: LyricsViewState,
    up_next_open: bool,
    search: String,
    focus_search_next: bool,
    sidebar_hover_t: f32,
    sidebar_last_active: Option<std::time::Instant>,
    sidebar_search_focused: bool,
    shuffle: bool,
    repeat: String,
    autoplay: bool,
    bit_perfect: bool,
    output_mode: OutputMode,
    use_album_gain: bool,
    importing: bool,
    was_focused: bool,
    was_playing: bool,
    library_loaded: bool,
    pending_open_files: Vec<String>,
    last_prepared_pair: Option<(String, String)>,
    persisted: PersistedState,
    watcher: LibraryWatcher,
    sync_rx: mpsc::Receiver<SyncBatch>,
    sync_toast: Option<(String, std::time::Instant)>,
    ipc_rx: mpsc::Receiver<IpcCmd>,
    bg_tx: mpsc::Sender<BgEvent>,
    bg_rx: mpsc::Receiver<BgEvent>,
}

impl FlacBoxApp {
    #[cfg(unix)]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        audio: AudioEngine,
        ipc_listener: Option<std::os::unix::net::UnixListener>,
        initial_files: Vec<String>,
    ) -> Self {
        let (ipc_tx, ipc_rx) = mpsc::channel();
        if let Some(listener) = ipc_listener {
            let ipc_ctx = cc.egui_ctx.clone();
            thread::Builder::new()
                .name("flacbox-ipc".to_string())
                .spawn(move || {
                    for stream in listener.incoming().flatten() {
                        let reader = BufReader::new(stream);
                        for line in reader.lines().map_while(Result::ok) {
                            let trimmed = line.trim();
                            if trimmed == "RAISE" {
                                let _ = ipc_tx.send(IpcCmd::Raise);
                                ipc_ctx.request_repaint();
                            } else if let Some(path) = trimmed.strip_prefix("OPEN:") {
                                if !path.is_empty() {
                                    let _ = ipc_tx.send(IpcCmd::OpenFile(path.to_string()));
                                    ipc_ctx.request_repaint();
                                }
                            }
                        }
                    }
                })
                .ok();
        }
        Self::new_inner(cc, audio, ipc_rx, initial_files)
    }

    #[cfg(windows)]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        audio: AudioEngine,
        ipc_pipe: Option<String>,
        initial_files: Vec<String>,
    ) -> Self {
        let (ipc_tx, ipc_rx) = mpsc::channel();
        if let Some(pipe_name) = ipc_pipe {
            let ipc_ctx = cc.egui_ctx.clone();
            thread::Builder::new()
                .name("flacbox-ipc".to_string())
                .spawn(move || {
                    use std::os::windows::ffi::OsStrExt;
                    use std::os::windows::io::FromRawHandle;
                    use windows_sys::Win32::Foundation::{GetLastError, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
                    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
                    use windows_sys::Win32::System::Pipes::{
                        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe,
                        PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
                    };

                    let wide: Vec<u16> = std::ffi::OsStr::new(&pipe_name)
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect();
                    loop {
                        let handle = unsafe {
                            CreateNamedPipeW(
                                wide.as_ptr(),
                                PIPE_ACCESS_INBOUND,
                                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                                PIPE_UNLIMITED_INSTANCES,
                                4096,
                                4096,
                                0,
                                std::ptr::null(),
                            )
                        };
                        if handle == INVALID_HANDLE_VALUE {
                            break;
                        }
                        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) };
                        if connected == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
                            unsafe { windows_sys::Win32::Foundation::CloseHandle(handle) };
                            continue;
                        }
                        // Wrap in File to read lines; DisconnectNamedPipe before File drops & closes handle.
                        let file = unsafe { std::fs::File::from_raw_handle(handle as _) };
                        let reader = BufReader::new(&file);
                        for line in reader.lines().map_while(Result::ok) {
                            let trimmed = line.trim();
                            if trimmed == "RAISE" {
                                let _ = ipc_tx.send(IpcCmd::Raise);
                                ipc_ctx.request_repaint();
                            } else if let Some(path) = trimmed.strip_prefix("OPEN:") {
                                if !path.is_empty() {
                                    let _ = ipc_tx.send(IpcCmd::OpenFile(path.to_string()));
                                    ipc_ctx.request_repaint();
                                }
                            }
                        }
                        unsafe {
                            DisconnectNamedPipe(handle);
                        }
                        drop(file);
                    }
                })
                .ok();
        }
        Self::new_inner(cc, audio, ipc_rx, initial_files)
    }

    #[cfg(not(any(unix, windows)))]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        audio: AudioEngine,
        _ipc_listener: Option<()>,
        initial_files: Vec<String>,
    ) -> Self {
        let (_ipc_tx, ipc_rx) = mpsc::channel();
        Self::new_inner(cc, audio, ipc_rx, initial_files)
    }

    fn new_inner(
        cc: &eframe::CreationContext<'_>,
        audio: AudioEngine,
        ipc_rx: mpsc::Receiver<IpcCmd>,
        initial_files: Vec<String>,
    ) -> Self {
        let (bg_tx, bg_rx) = mpsc::channel();
        let (sync_tx, sync_rx) = mpsc::channel();
        let watcher = LibraryWatcher::start(cc.egui_ctx.clone(), sync_tx);
        let startup_tx = bg_tx.clone();
        let ctx = cc.egui_ctx.clone();

        thread::Builder::new()
            .name("flacbox-library-init".to_string())
            .spawn(move || {
                let lib = load_library().ok();
                let state = load_state();
                let devices = AudioEngine::list_devices().unwrap_or_default();
                if let Some(data) = lib {
                    let _ = startup_tx.send(BgEvent::Loaded {
                        tracks: data.tracks,
                        watched_folders: data.watched_folders,
                        state,
                        devices,
                    });
                    ctx.request_repaint();
                }
                if let Ok(sync) = incremental_sync() {
                    if !sync.new_tracks.is_empty() || !sync.removed_paths.is_empty() {
                        let _ = startup_tx.send(BgEvent::Synced {
                            new_tracks: sync.new_tracks,
                            removed_paths: sync.removed_paths,
                        });
                        ctx.request_repaint();
                    }
                }
            })
            .ok();

        #[cfg(windows)]
        let hwnd = {
            use raw_window_handle::HasWindowHandle;
            cc.window_handle().ok().and_then(|wh| match wh.as_raw() {
                raw_window_handle::RawWindowHandle::Win32(h) => {
                    Some(h.hwnd.get() as *mut std::ffi::c_void)
                }
                _ => None,
            })
        };
        #[cfg(not(windows))]
        let hwnd: Option<*mut std::ffi::c_void> = None;

        Self {
            audio,
            media: DesktopMedia::new(cc.egui_ctx.clone(), hwnd),
            covers: CoverTextureCache::new(120),
            active_cover_path: None,
            active_cover_texture: None,
            tracks: Vec::new(),
            track_index_by_path: HashMap::new(),
            albums: Vec::new(),
            recent_albums: Vec::new(),
            hires_albums: Vec::new(),
            artists: Vec::new(),
            cached_album_detail_name: None,
            cached_album_detail_indices: Vec::new(),
            active_track_lrc_path: None,
            active_track_with_lrc: None,
            watched_folders: Vec::new(),
            devices: Vec::new(),
            selected_device: None,
            current_path: None,
            queue: Vec::new(),
            history: Vec::new(),
            active_view: NavView::Albums,
            selected_album: None,
            album_origin_rect: None,
            album_detail_open: false,
            album_detail_t: 0.0,
            albums_scroll_y: 0.0,
            recently_added_scroll_y: 0.0,
            songs_scroll_y: 0.0,
            selected_artist: None,
            lyrics_open: false,
            lyrics_transition: 0.0,
            lyrics_transition_from: 0.0,
            lyrics_transition_start: None,
            lyrics_transition_last_tick: None,
            lyrics_transition_elapsed: 0.0,
            pill_artwork_rect: None,
            volume_icon_rect: None,
            volume_popover_rect: None,
            last_volume_scroll_time: None,
            lyrics_state: LyricsViewState::default(),
            up_next_open: false,
            search: String::new(),
            focus_search_next: false,
            sidebar_hover_t: 0.0,
            sidebar_last_active: None,
            sidebar_search_focused: false,
            shuffle: false,
            repeat: "off".to_string(),
            autoplay: true,
            bit_perfect: true,
            #[cfg(target_os = "linux")]
            output_mode: OutputMode::AlsaDirect,
            #[cfg(windows)]
            output_mode: OutputMode::WasapiExclusive,
            #[cfg(not(any(target_os = "linux", windows)))]
            output_mode: OutputMode::Shared,
            use_album_gain: false,
            importing: false,
            was_focused: true,
            was_playing: false,
            library_loaded: false,
            pending_open_files: initial_files,
            last_prepared_pair: None,
            persisted: PersistedState::default(),
            watcher,
            sync_rx,
            sync_toast: None,
            ipc_rx,
            bg_tx,
            bg_rx,
        }
    }

    fn rebuild_indexes(&mut self) {
        self.track_index_by_path = self
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.path.clone(), i))
            .collect();
        let mut recent = build_albums(&self.tracks);
        let mut sorted_albums = recent.clone();
        sorted_albums.sort_by(|a, b| {
            a.title
                .trim()
                .to_lowercase()
                .cmp(&b.title.trim().to_lowercase())
                .then_with(|| {
                    a.artist
                        .trim()
                        .to_lowercase()
                        .cmp(&b.artist.trim().to_lowercase())
                })
        });
        recent.truncate(20);
        self.recent_albums = recent;
        self.hires_albums = sorted_albums.iter().filter(|a| a.is_hires).cloned().collect();
        self.albums = sorted_albums;
        self.artists = build_artists(&self.tracks);
        if let Some(album_name) = self.cached_album_detail_name.as_deref() {
            self.cached_album_detail_indices = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.album == album_name)
                .map(|(i, _)| i)
                .collect();
        } else {
            self.cached_album_detail_indices.clear();
        }
        self.active_track_lrc_path = None;
        self.active_track_with_lrc = None;
    }

    fn track_by_path(&self, path: &str) -> Option<&ScannedTrack> {
        let idx = *self.track_index_by_path.get(path)?;
        self.tracks.get(idx)
    }

    fn current_track(&self) -> Option<&ScannedTrack> {
        let path = self.current_path.as_deref()?;
        self.track_by_path(path)
    }

    fn play_path(&mut self, path: &str, autoplay: bool) {
        self.play_path_internal(path, autoplay, true);
    }

    fn play_path_internal(&mut self, path: &str, autoplay: bool, record_history: bool) {
        if record_history {
            if let Some(prev) = self.current_path.take() {
                if prev != path {
                    self.history.insert(0, prev);
                    self.history.truncate(30);
                }
            }
        }
        self.current_path = Some(path.to_string());
        self.last_prepared_pair = None;
        let _ = self.audio.open(path.to_string(), Some(0), autoplay);
        self.persisted.last_path = Some(path.to_string());
        self.sync_media_metadata(autoplay);
    }

    fn sync_media_metadata(&mut self, playing: bool) {
        let snap = self.audio.snapshot();
        let track = self.current_track().cloned();
        let next = if let Some(t) = track {
            MediaState {
                title: Some(t.title),
                artist: Some(t.artist),
                album: Some(t.album),
                duration_ms: snap.duration_ms.unwrap_or(t.duration_ms),
                position_ms: snap.position_ms,
                art_path: t.cover_file,
                playing,
                has_track: true,
                volume: snap.volume,
                shuffle: self.shuffle,
                repeat: self.repeat.clone(),
            }
        } else if let Some(path) = self.current_path.as_deref() {
            let fallback_title = std::path::Path::new(path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("FlacBox")
                .to_string();
            MediaState {
                title: Some(fallback_title),
                artist: None,
                album: None,
                duration_ms: snap.duration_ms.unwrap_or(0),
                position_ms: snap.position_ms,
                art_path: None,
                playing,
                has_track: true,
                volume: snap.volume,
                shuffle: self.shuffle,
                repeat: self.repeat.clone(),
            }
        } else {
            MediaState {
                volume: snap.volume,
                shuffle: self.shuffle,
                repeat: self.repeat.clone(),
                ..Default::default()
            }
        };
        self.media.update(next);
    }

    fn current_session_state(&self, position_ms: u64) -> SessionState {
        let snap = self.audio.snapshot();
        SessionState {
            last_path: self.current_path.clone(),
            position_ms,
            queue: self.queue.clone(),
            shuffle: self.shuffle,
            repeat: self.repeat.clone(),
            volume: snap.volume,
        }
    }

    fn save_session_async(&self, position_ms: u64) {
        let session = self.current_session_state(position_ms);
        thread::spawn(move || {
            let _ = save_session(&session);
        });
    }

    fn open_external_file(&mut self, path: &str) {
        if !self.tracks.iter().any(|t| t.path == path) {
            let pb = PathBuf::from(path);
            let tx = self.bg_tx.clone();
            thread::Builder::new()
                .name("flacbox-cli-scan".to_string())
                .spawn(move || {
                    if let Ok(scanned) = scan_paths(&[pb]) {
                        if !scanned.is_empty() {
                            let _ = tx.send(BgEvent::Imported(scanned));
                        }
                    }
                })
                .ok();
        }
        self.play_path(path, true);
    }

    fn poll_ipc(&mut self, ctx: &egui::Context) {
        let mut raised = false;
        let mut files = Vec::new();
        for i in 0..32 {
            match self.ipc_rx.try_recv() {
                Ok(IpcCmd::Raise) => raised = true,
                Ok(IpcCmd::OpenFile(p)) => files.push(p),
                Err(_) => break,
            }
            if i == 31 {
                ctx.request_repaint();
            }
        }
        if self.library_loaded && !self.pending_open_files.is_empty() {
            files.extend(std::mem::take(&mut self.pending_open_files));
        }
        if raised {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        if let Some(first) = files.first().cloned() {
            for extra in files.into_iter().skip(1) {
                if !self.queue.contains(&extra) {
                    self.queue.push(extra);
                }
            }
            self.open_external_file(&first);
        }
    }

    fn toggle_play_or_start(&mut self) {
        if self.current_path.is_none() {
            if let Some(first) = self.tracks.first() {
                let path = first.path.clone();
                self.play_path(&path, true);
            }
        } else {
            let s = self.audio.toggle();
            self.sync_media_metadata(s.playing);
        }
    }

    fn open_album_detail(&mut self, album: String, origin_rect: Option<egui::Rect>) {
        if self.cached_album_detail_name.as_deref() != Some(album.as_str()) {
            self.cached_album_detail_indices = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.album == album)
                .map(|(i, _)| i)
                .collect();
            self.cached_album_detail_name = Some(album.clone());
        }
        self.selected_album = Some(album);
        self.album_origin_rect = origin_rect;
        self.album_detail_open = true;
    }

    fn close_album_detail(&mut self) {
        self.album_detail_open = false;
    }

    fn tick_album_detail_transition(&mut self, ctx: &egui::Context) {
        let target = if self.album_detail_open { 1.0 } else { 0.0 };
        if (self.album_detail_t - target).abs() > 0.001 {
            let dt = ctx.input(|i| i.unstable_dt).min(1.0 / 60.0);
            if self.album_detail_open {
                self.album_detail_t = (self.album_detail_t + dt / 0.30).min(1.0);
            } else {
                self.album_detail_t = (self.album_detail_t - dt / 0.26).max(0.0);
            }
            ctx.request_repaint();
        } else {
            self.album_detail_t = target;
        }
        if !self.album_detail_open && self.album_detail_t <= 0.001 {
            self.album_detail_t = 0.0;
            self.selected_album = None;
            self.album_origin_rect = None;
        }
    }

    fn set_lyrics_open(&mut self, open: bool) {
        if self.lyrics_open != open {
            self.lyrics_open = open;
            self.lyrics_transition_from = self.lyrics_transition;
            self.lyrics_transition_start = Some(std::time::Instant::now());
            self.lyrics_transition_last_tick = Some(std::time::Instant::now());
            self.lyrics_transition_elapsed = 0.0;
        }
    }

    fn tick_lyrics_transition(&mut self, ctx: &egui::Context) {
        let target = if self.lyrics_open { 1.0 } else { 0.0 };
        if self.lyrics_transition_start.is_some() {
            let opening = target > 0.5;
            let duration = if opening { 0.36 } else { 0.30 };
            let now = std::time::Instant::now();
            let dt = self
                .lyrics_transition_last_tick
                .map(|prev| now.duration_since(prev).as_secs_f32().min(1.0 / 60.0))
                .unwrap_or(0.0);
            self.lyrics_transition_last_tick = Some(now);
            self.lyrics_transition_elapsed += dt;
            let raw = (self.lyrics_transition_elapsed / duration).clamp(0.0, 1.0);
            let ease = if opening {
                if raw >= 1.0 {
                    1.0
                } else {
                    1.0 - (-4.6 * raw).exp()
                        * (raw * std::f32::consts::PI * 1.35).cos()
                        * (1.0 - raw)
                }
            } else {
                1.0 - (1.0 - raw).powi(3)
            };
            self.lyrics_transition =
                self.lyrics_transition_from + (target - self.lyrics_transition_from) * ease;
            if raw < 1.0 {
                ctx.request_repaint();
            } else {
                self.lyrics_transition = target;
                self.lyrics_transition_start = None;
                self.lyrics_transition_last_tick = None;
            }
        } else {
            self.lyrics_transition = target;
        }
    }

    fn next_track_path(&self) -> Option<String> {
        if self.repeat == "one" {
            return self.current_path.clone();
        }
        if let Some(next) = self.queue.first() {
            return Some(next.clone());
        }
        let cur = self.current_path.as_deref()?;
        let pos = self.tracks.iter().position(|t| t.path == cur)?;
        if pos + 1 < self.tracks.len() {
            Some(self.tracks[pos + 1].path.clone())
        } else if (self.repeat == "all" || self.autoplay) && !self.tracks.is_empty() {
            Some(self.tracks[0].path.clone())
        } else {
            None
        }
    }

    fn play_next(&mut self) {
        self.lyrics_state.set_skip_direction(1);
        if self.repeat == "one" {
            if let Some(path) = self.current_path.clone() {
                self.play_path(&path, true);
                return;
            }
        }
        if !self.queue.is_empty() {
            let next = self.queue.remove(0);
            self.play_path(&next, true);
            return;
        }
        if self.tracks.is_empty() {
            return;
        }
        let next_idx = if let Some(cur) = self.current_path.as_deref() {
            let pos = self.tracks.iter().position(|t| t.path == cur).unwrap_or(0);
            if pos + 1 < self.tracks.len() {
                Some(pos + 1)
            } else if self.repeat == "all" || self.autoplay {
                Some(0)
            } else {
                None
            }
        } else {
            Some(0)
        };
        if let Some(idx) = next_idx {
            let path = self.tracks[idx].path.clone();
            self.play_path(&path, true);
        }
    }

    fn play_prev(&mut self) {
        self.lyrics_state.set_skip_direction(-1);
        let snap = self.audio.snapshot();
        if snap.position_ms > 3_000 {
            let _ = self.audio.seek(0);
            return;
        }
        if self.shuffle && !self.history.is_empty() {
            let prev = self.history.remove(0);
            self.play_path_internal(&prev, true, false);
            return;
        }
        if let Some(cur) = self.current_path.as_deref() {
            if let Some(pos) = self.tracks.iter().position(|t| t.path == cur) {
                let prev_idx = if pos > 0 {
                    Some(pos - 1)
                } else if self.repeat == "all" && !self.tracks.is_empty() {
                    Some(self.tracks.len() - 1)
                } else {
                    None
                };
                if let Some(idx) = prev_idx {
                    let path = self.tracks[idx].path.clone();
                    self.play_path_internal(&path, true, false);
                } else {
                    let _ = self.audio.seek(0);
                }
            }
        }
    }

    fn trigger_import(&mut self, ctx: &egui::Context, folder: bool) {
        if self.importing {
            return;
        }
        let paths: Vec<PathBuf> = if folder {
            rfd::FileDialog::new()
                .pick_folder()
                .into_iter()
                .collect()
        } else {
            rfd::FileDialog::new()
                .add_filter(
                    "Audio",
                    &["flac", "wav", "mp3", "m4a", "aac", "ogg", "opus", "alac", "aiff"],
                )
                .pick_files()
                .unwrap_or_default()
        };
        if paths.is_empty() {
            return;
        }
        if folder {
            let mut added_folder = false;
            for p in &paths {
                let s = p.to_string_lossy().to_string();
                if !self.watched_folders.contains(&s) {
                    self.watched_folders.push(s);
                    added_folder = true;
                }
            }
            if added_folder {
                self.watcher.set_folders(&self.watched_folders);
            }
        }
        self.importing = true;
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("flacbox-import".to_string())
            .spawn(move || {
                let scanned = scan_paths(&paths).unwrap_or_default();
                let _ = tx.send(BgEvent::Imported(scanned));
                ctx.request_repaint();
            })
            .ok();
    }

    fn trigger_rescan(&mut self, ctx: &egui::Context) {
        if self.importing {
            return;
        }
        self.importing = true;
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("flacbox-rescan".to_string())
            .spawn(move || {
                if let Ok(sync) = incremental_sync() {
                    let _ = tx.send(BgEvent::Synced {
                        new_tracks: sync.new_tracks,
                        removed_paths: sync.removed_paths,
                    });
                }
                let _ = tx.send(BgEvent::Imported(Vec::new()));
                ctx.request_repaint();
            })
            .ok();
    }

    fn trigger_rebuild_artwork(&mut self, ctx: &egui::Context) {
        if self.importing {
            return;
        }
        self.importing = true;
        self.covers.invalidate();
        self.active_cover_path = None;
        self.active_cover_texture = None;
        for track in &mut self.tracks {
            track.cover_file = None;
        }
        self.rebuild_indexes();
        ctx.request_repaint();

        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("flacbox-rebuild-artwork".to_string())
            .spawn(move || {
                match rebuild_artwork_cache() {
                    Ok(tracks) => {
                        let _ = tx.send(BgEvent::ArtworkRebuilt(tracks));
                    }
                    Err(_) => {
                        let _ = tx.send(BgEvent::Imported(Vec::new()));
                    }
                }
                ctx.request_repaint();
            })
            .ok();
    }

    fn sync_active_cover(&mut self, ctx: &egui::Context) {
        if self.active_cover_path == self.current_path {
            return;
        }
        self.active_cover_path = self.current_path.clone();
        self.active_cover_texture = None;
        self.active_track_lrc_path = self.current_path.clone();
        self.active_track_with_lrc = None;
        self.lyrics_state.on_track_changed();
        let Some(path) = self.current_path.clone() else {
            return;
        };
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("flacbox-fullres-cover".to_string())
            .spawn(move || {
                let lrc = load_track_lrc(&path);
                let _ = tx.send(BgEvent::ActiveLrc {
                    path: path.clone(),
                    lrc,
                });
                ctx.request_repaint();
                let image = decode_original_cover_image(&path);
                let _ = tx.send(BgEvent::ActiveCover { path, image });
                ctx.request_repaint();
            })
            .ok();
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        for i in 0..64 {
            let Ok(ev) = self.bg_rx.try_recv() else {
                break;
            };
            if i == 63 {
                ctx.request_repaint();
            }
            match ev {
                BgEvent::Loaded {
                    tracks,
                    watched_folders,
                    state,
                    devices,
                } => {
                    self.tracks = tracks;
                    self.watched_folders = watched_folders;
                    self.watcher.set_folders(&self.watched_folders);
                    self.devices = devices;
                    self.library_loaded = true;
                    self.rebuild_indexes();
                    if let Some(vol) = state.volume {
                        let _ = self.audio.set_volume(vol);
                    }
                    if let Some(sh) = state.shuffle {
                        self.shuffle = sh;
                    }
                    if let Some(rep) = state.repeat.as_deref() {
                        self.repeat = rep.to_string();
                    }
                    if let Some(ap) = state.autoplay {
                        self.autoplay = ap;
                    }
                    if let Some(dev) = state.output_device.as_ref() {
                        self.selected_device = Some(dev.clone());
                        let _ = self.audio.set_device(Some(dev.clone()));
                    }
                    if let Some(session) = load_session() {
                        self.shuffle = session.shuffle;
                        self.repeat = session.repeat;
                        let _ = self.audio.set_volume(session.volume.clamp(0.0, 1.0));
                        self.queue = session
                            .queue
                            .into_iter()
                            .filter(|p| std::path::Path::new(p).is_file())
                            .collect();
                        if self.pending_open_files.is_empty() {
                            if let Some(last) = session.last_path.as_deref() {
                                if std::path::Path::new(last).is_file() {
                                    self.current_path = Some(last.to_string());
                                    let _ = self.audio.open(
                                        last.to_string(),
                                        Some(session.position_ms),
                                        false,
                                    );
                                    self.sync_media_metadata(false);
                                }
                            }
                        }
                    } else if self.pending_open_files.is_empty() {
                        if let Some(last) = state.last_path.as_deref() {
                            if self.tracks.iter().any(|t| t.path == last) {
                                self.current_path = Some(last.to_string());
                                let _ = self.audio.open(last.to_string(), Some(0), false);
                                self.sync_media_metadata(false);
                            }
                        } else if let Some(first) = self.tracks.first() {
                            self.current_path = Some(first.path.clone());
                        }
                    }
                    self.persisted = state;
                    if self.tracks.is_empty() && self.watched_folders.is_empty() {
                        self.shuffle = false;
                        self.repeat = "off".to_string();
                    }
                }
                BgEvent::Synced {
                    new_tracks,
                    removed_paths,
                } => {
                    if !removed_paths.is_empty() {
                        let removed_set: std::collections::HashSet<&str> =
                            removed_paths.iter().map(String::as_str).collect();
                        self.tracks
                            .retain(|t| !removed_set.contains(t.path.as_str()));
                        self.queue.retain(|p| !removed_set.contains(p.as_str()));
                        self.history.retain(|p| !removed_set.contains(p.as_str()));
                    }
                    for nt in new_tracks {
                        if !self.tracks.iter().any(|t| t.path == nt.path) {
                            self.tracks.insert(0, nt);
                        }
                    }
                    self.rebuild_indexes();
                    if let Some(sel_album) = self.selected_album.as_deref() {
                        if !self.albums.iter().any(|a| a.title == sel_album) {
                            self.selected_album = None;
                            self.album_origin_rect = None;
                            self.album_detail_open = false;
                            self.album_detail_t = 0.0;
                            self.cached_album_detail_name = None;
                            self.cached_album_detail_indices.clear();
                        }
                    }
                    if let Some(sel_artist) = self.selected_artist.as_deref() {
                        if !self.artists.iter().any(|a| a.name == sel_artist) {
                            self.selected_artist = None;
                        }
                    }
                }
                BgEvent::Imported(scanned) => {
                    self.importing = false;
                    for t in scanned {
                        if !self.tracks.iter().any(|e| e.path == t.path) {
                            self.tracks.insert(0, t);
                        }
                    }
                    self.rebuild_indexes();
                }
                BgEvent::ArtworkRebuilt(tracks) => {
                    self.importing = false;
                    self.tracks = tracks;
                    self.covers.invalidate();
                    self.active_cover_path = None;
                    self.active_cover_texture = None;
                    self.rebuild_indexes();
                    ctx.request_repaint();
                }
                BgEvent::ActiveLrc { path, lrc } => {
                    if self.current_path.as_deref() == Some(path.as_str()) {
                        self.active_track_lrc_path = Some(path.clone());
                        self.active_track_with_lrc = self.track_by_path(&path).cloned().map(|mut t| {
                            t.lrc = lrc;
                            t
                        });
                    }
                }
                BgEvent::ActiveCover { path, image } => {
                    if self.current_path.as_deref() == Some(path.as_str()) {
                        self.active_cover_texture = image.map(|img| {
                            ctx.load_texture(
                                format!("active-cover:{path}"),
                                img,
                                egui::TextureOptions::LINEAR,
                            )
                        });
                    }
                }
            }
        }
        for i in 0..64 {
            let Ok(batch) = self.sync_rx.try_recv() else {
                break;
            };
            if i == 63 {
                ctx.request_repaint();
            }
            let mut added = 0usize;
            let mut removed = 0usize;
            if !batch.removed_paths.is_empty() {
                let before = self.tracks.len();
                self.tracks
                    .retain(|t| !batch.removed_paths.contains(&t.path));
                removed = before.saturating_sub(self.tracks.len());
            }
            for nt in batch.new_tracks {
                if !self.tracks.iter().any(|t| t.path == nt.path) {
                    self.tracks.insert(0, nt);
                    added += 1;
                }
            }
            if added > 0 || removed > 0 {
                self.rebuild_indexes();
                let msg = match (added, removed) {
                    (a, 0) => format!("Library synced · +{a} track{}", if a == 1 { "" } else { "s" }),
                    (0, r) => format!("Library synced · -{r} track{}", if r == 1 { "" } else { "s" }),
                    (a, r) => format!("Library synced · +{a} / -{r} tracks"),
                };
                self.sync_toast = Some((msg, std::time::Instant::now()));
                ctx.request_repaint();
            }
        }
    }

    fn poll_media_keys(&mut self, ctx: &egui::Context) {
        let cmds = self.media.poll_commands();
        for cmd in cmds {
            match cmd {
                MediaCmd::Play => {
                    let snap = self.audio.snapshot();
                    if !snap.playing {
                        self.toggle_play_or_start();
                    }
                }
                MediaCmd::Pause => {
                    let snap = self.audio.snapshot();
                    if snap.playing {
                        let _ = self.audio.pause();
                        self.sync_media_metadata(false);
                        self.save_session_async(snap.position_ms);
                    }
                }
                MediaCmd::Toggle => self.toggle_play_or_start(),
                MediaCmd::Stop => {
                    let _ = self.audio.pause();
                    let _ = self.audio.seek(0);
                    self.sync_media_metadata(false);
                    self.save_session_async(0);
                }
                MediaCmd::Next => self.play_next(),
                MediaCmd::Prev => self.play_prev(),
                MediaCmd::SeekOffsetUs(offset_us) => {
                    let snap = self.audio.snapshot();
                    let target_ms =
                        (snap.position_ms as i64 + offset_us / 1000).max(0) as u64;
                    let _ = self.audio.seek(target_ms);
                    self.media.notify_seeked(target_ms);
                }
                MediaCmd::SetPositionUs(pos_us) => {
                    let pos_ms = pos_us / 1000;
                    let _ = self.audio.seek(pos_ms);
                    self.media.notify_seeked(pos_ms);
                }
                MediaCmd::SetVolume(v) => {
                    let _ = self.audio.set_volume(v);
                    self.persisted.volume = Some(v);
                }
                MediaCmd::SetShuffle(s) => self.shuffle = s,
                MediaCmd::SetRepeat(r) => self.repeat = r,
                MediaCmd::OpenPath(p) => self.open_external_file(&p),
                MediaCmd::Raise => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Extra1)) {
            if self.lyrics_open {
                self.set_lyrics_open(false);
            } else if self.up_next_open {
                self.up_next_open = false;
            } else if self.album_detail_open {
                self.close_album_detail();
            }
        }

        let typing_in_input = ctx.wants_keyboard_input();
        let focus_search = ctx.input(|i| {
            (i.modifiers.ctrl && i.key_pressed(Key::F))
                || (!typing_in_input && i.key_pressed(Key::Slash))
        });
        if focus_search {
            self.focus_search_next = true;
            self.sidebar_search_focused = true;
            ctx.request_repaint();
            return;
        }
        if typing_in_input {
            return;
        }
        ctx.input(|i| {
            if i.key_pressed(Key::Space) {
                self.toggle_play_or_start();
            } else if i.key_pressed(Key::N) {
                self.play_next();
            } else if i.key_pressed(Key::P) {
                self.play_prev();
            } else if i.key_pressed(Key::C) {
                self.set_lyrics_open(!self.lyrics_open);
            } else if i.key_pressed(Key::Q) {
                self.up_next_open = !self.up_next_open;
            } else if i.key_pressed(Key::Escape) {
                if self.up_next_open {
                    self.up_next_open = false;
                } else if self.lyrics_open {
                    self.set_lyrics_open(false);
                } else if self.album_detail_open {
                    self.close_album_detail();
                }
            } else if i.key_pressed(Key::ArrowRight) {
                let snap = self.audio.snapshot();
                let _ = self.audio.seek(snap.position_ms.saturating_add(5_000));
            } else if i.key_pressed(Key::ArrowLeft) {
                let snap = self.audio.snapshot();
                let _ = self.audio.seek(snap.position_ms.saturating_sub(5_000));
            }
        });
    }

    fn handle_edge_resize(&self, ctx: &egui::Context, focus_stable: bool) {
        if !focus_stable {
            return;
        }
        let screen = ctx.screen_rect();
        let border = 5.0;
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let pressed = ctx.input(|i| i.pointer.primary_pressed());

        let Some(pos) = pointer else {
            return;
        };

        let left = (pos.x - screen.min.x).abs() <= border;
        let right = (screen.max.x - pos.x).abs() <= border;
        let top = (pos.y - screen.min.y).abs() <= border;
        let bottom = (screen.max.y - pos.y).abs() <= border;

        let dir = match (left, right, top, bottom) {
            (true, _, true, _) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe)),
            (_, true, true, _) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw)),
            (true, _, _, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw)),
            (_, true, _, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe)),
            (true, _, _, _) => Some((ResizeDirection::West, CursorIcon::ResizeHorizontal)),
            (_, true, _, _) => Some((ResizeDirection::East, CursorIcon::ResizeHorizontal)),
            (_, _, true, _) => Some((ResizeDirection::North, CursorIcon::ResizeVertical)),
            (_, _, _, true) => Some((ResizeDirection::South, CursorIcon::ResizeVertical)),
            _ => None,
        };

        if let Some((resize_dir, cursor)) = dir {
            ctx.set_cursor_icon(cursor);
            if pressed {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
            }
        }
    }
}

impl eframe::App for FlacBoxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let is_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if is_minimized {
            self.poll_background(ctx);
            self.poll_ipc(ctx);
            self.poll_media_keys(ctx);
            let mut snap = self.audio.snapshot();
            if let Some(new_path) = self.audio.take_gapless_transition() {
                if let Some(prev) = self.current_path.take() {
                    if prev != new_path {
                        self.history.insert(0, prev);
                        self.history.truncate(30);
                    }
                }
                if self.queue.first().is_some_and(|q| q == &new_path) {
                    self.queue.remove(0);
                }
                self.current_path = Some(new_path.clone());
                self.persisted.last_path = Some(new_path);
                self.last_prepared_pair = None;
                snap = self.audio.snapshot();
            }
            if snap.playing {
                let dur = snap
                    .duration_ms
                    .or_else(|| self.current_track().map(|t| t.duration_ms))
                    .unwrap_or(0);
                if dur > 0 && dur.saturating_sub(snap.position_ms) <= 3_000 {
                    if let (Some(cur), Some(next_p)) =
                        (self.current_path.clone(), self.next_track_path())
                    {
                        if self.last_prepared_pair.as_ref() != Some(&(cur.clone(), next_p.clone())) {
                            self.audio.prepare_next(Some(next_p.clone()));
                            self.last_prepared_pair = Some((cur, next_p));
                        }
                    }
                }
            }
            self.sync_media_metadata(snap.playing);
            if snap.ended {
                self.play_next();
            }
            ctx.request_repaint_after(Duration::from_millis(if snap.playing { 100 } else { 500 }));
            return;
        }

        let mut wheel_vol_delta = 0.0_f32;
        let vol_hit_icon = self.volume_icon_rect.map(|r| r.expand(4.0));
        let vol_hit_pop = self.volume_popover_rect;
        ctx.input_mut(|i| {
            let hover_vol = i.pointer.latest_pos().is_some_and(|p| {
                vol_hit_icon.is_some_and(|r| r.contains(p))
                    || vol_hit_pop.is_some_and(|r| r.contains(p))
            });
            if hover_vol {
                let mut consumed = false;
                for ev in &mut i.events {
                    if let egui::Event::MouseWheel { delta, .. } = ev {
                        if delta.y.abs() > 0.001 {
                            wheel_vol_delta += if delta.y > 0.0 { 0.05 } else { -0.05 };
                            *delta = egui::Vec2::ZERO;
                            consumed = true;
                        }
                    }
                }
                if !consumed && i.raw_scroll_delta.y.abs() > 0.001 {
                    wheel_vol_delta += if i.raw_scroll_delta.y > 0.0 { 0.05 } else { -0.05 };
                    consumed = true;
                }
                if consumed {
                    i.raw_scroll_delta = egui::Vec2::ZERO;
                    i.smooth_scroll_delta = egui::Vec2::ZERO;
                }
            } else if !i.modifiers.ctrl {
                i.raw_scroll_delta *= 2.8;
                i.smooth_scroll_delta *= 2.8;
                for ev in &mut i.events {
                    if let egui::Event::MouseWheel {
                        delta, modifiers, ..
                    } = ev
                    {
                        if !modifiers.ctrl {
                            delta.x *= 2.8;
                            delta.y *= 2.8;
                        }
                    }
                }
            }
        });
        if wheel_vol_delta.abs() > 0.001 {
            let cur_vol = self.audio.snapshot().volume;
            let new_vol = (cur_vol + wheel_vol_delta).clamp(0.0, 1.0);
            let _ = self.audio.set_volume(new_vol);
            self.persisted.volume = Some(new_vol);
            self.last_volume_scroll_time = Some(std::time::Instant::now());
            ctx.request_repaint();
        }

        let (is_focused, focus_event) = ctx.input(|i| {
            let ev = i
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(_)));
            (i.focused, ev)
        });
        let focus_stable = self.was_focused && is_focused;
        if is_focused != self.was_focused || focus_event {
            self.up_next_open = false;
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::new("floating_pill_vol_open"), false);
            });
            ctx.stop_dragging();
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(false));
            ctx.request_repaint();
        }

        self.covers.poll_uploads(ctx, !self.importing);
        self.poll_background(ctx);
        self.poll_ipc(ctx);
        self.sync_active_cover(ctx);
        self.poll_media_keys(ctx);
        self.handle_shortcuts(ctx);
        self.tick_lyrics_transition(ctx);
        self.tick_album_detail_transition(ctx);
        self.handle_edge_resize(ctx, focus_stable);

        let mut snap = self.audio.snapshot();
        if let Some(new_path) = self.audio.take_gapless_transition() {
            if let Some(prev) = self.current_path.take() {
                if prev != new_path {
                    self.history.insert(0, prev);
                    self.history.truncate(30);
                }
            }
            if self.queue.first().is_some_and(|q| q == &new_path) {
                self.queue.remove(0);
            }
            self.current_path = Some(new_path.clone());
            self.persisted.last_path = Some(new_path);
            self.last_prepared_pair = None;
            self.sync_active_cover(ctx);
            snap = self.audio.snapshot();
        }
        if snap.playing {
            let dur = snap
                .duration_ms
                .or_else(|| self.current_track().map(|t| t.duration_ms))
                .unwrap_or(0);
            if dur > 0 && dur.saturating_sub(snap.position_ms) <= 3_000 {
                if let (Some(cur), Some(next_p)) =
                    (self.current_path.clone(), self.next_track_path())
                {
                    if self.last_prepared_pair.as_ref() != Some(&(cur.clone(), next_p.clone())) {
                        self.audio.prepare_next(Some(next_p.clone()));
                        self.last_prepared_pair = Some((cur, next_p));
                    }
                }
            }
        }
        if self.was_playing && !snap.playing {
            self.save_session_async(snap.position_ms);
        }
        self.was_playing = snap.playing;
        self.sync_media_metadata(snap.playing);
        if snap.ended {
            self.play_next();
        }
        if snap.playing {
            let interval_ms = if self.lyrics_open || self.lyrics_transition > 0.001 {
                33
            } else {
                100
            };
            ctx.request_repaint_after(Duration::from_millis(interval_ms));
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        let mut sidebar_action = None;
        let mut transport_action = None;
        let mut view_action = None;

        // Edge-hover & search-focus state machine for auto-hiding floating glass sidebar
        let screen = ctx.screen_rect();
        let card_y = 24.0;
        let card_h = (screen.height() - 120.0).max(260.0);
        let pointer_pos = ctx.input(|i| i.pointer.latest_pos());
        let in_zone = pointer_pos.is_some_and(|pos| {
            pos.x <= 18.0
                || (self.sidebar_hover_t > 0.01
                    && pos.x <= 246.0
                    && pos.y >= card_y
                    && pos.y <= card_y + card_h)
        });
        let now = std::time::Instant::now();
        if in_zone || self.sidebar_search_focused {
            self.sidebar_last_active = Some(now);
        }
        let target_open = self.sidebar_search_focused
            || in_zone
            || self
                .sidebar_last_active
                .is_some_and(|t0| now.duration_since(t0) < Duration::from_millis(240));
        if !in_zone && !self.sidebar_search_focused && target_open {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if !target_open {
            self.sidebar_last_active = None;
        }
        let sidebar_t = ctx.animate_bool_with_time(
            egui::Id::new("floating_sidebar_anim"),
            target_open,
            if target_open { 0.36 } else { 0.22 },
        );
        self.sidebar_hover_t = sidebar_t;

        // 1. Full-Bleed CentralPanel spanning 100% of viewport width/height with zero outer border
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(egui::Color32::from_rgb(24, 24, 28))
                    .inner_margin(Margin::ZERO)
                    .outer_margin(Margin::ZERO)
                    .stroke(Stroke::NONE),
            )
            .show(ctx, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                let padded_rect = egui::Rect::from_min_max(
                    egui::pos2(full_rect.min.x + 20.0, full_rect.min.y + 14.0),
                    egui::pos2(full_rect.max.x - 20.0, full_rect.max.y),
                );
                if self.tracks.is_empty() && self.active_view != NavView::Settings {
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(padded_rect), |ui| {
                        view_action = render_welcome(ui);
                    });
                } else {
                    let cur_path = self.current_path.as_deref();
                    let t = self.album_detail_t.clamp(0.0, 1.0);
                    let eased = if self.album_detail_open {
                        1.0 - (1.0 - t).powi(3)
                    } else if t < 0.5 {
                        4.0 * t * t * t
                    } else {
                        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                    };
                    let dialog_active = self.selected_album.is_some()
                        && (self.album_detail_open || self.album_detail_t > 0.001);
                    let grid_alpha = (1.0 - (eased / 0.65).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                    let hidden_album = if self.album_detail_t > 0.01 {
                        self.selected_album.as_deref()
                    } else {
                        None
                    };
                    let lock_scroll = self.album_detail_t > 0.001;
                    let active_album = cur_path
                        .and_then(|p| self.track_by_path(p))
                        .map(|t| t.album.clone());
                    let active_album_ref = active_album.as_deref();
                    let panel_rect = padded_rect;
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(padded_rect), |ui| {
                        view_action = match self.active_view {
                        NavView::Recent => {
                            if dialog_active {
                                if grid_alpha > 0.005 {
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new().max_rect(panel_rect),
                                        |ui| {
                                            ui.disable();
                                            ui.set_opacity(grid_alpha);
                                            let _ = render_recently_added(
                                                ui,
                                                ctx,
                                                &self.tracks,
                                                &self.recent_albums,
                                                cur_path,
                                                active_album_ref,
                                                snap.playing,
                                                hidden_album,
                                                &mut self.recently_added_scroll_y,
                                                lock_scroll,
                                                &mut self.covers,
                                            );
                                        },
                                    );
                                }
                                None
                            } else {
                                render_recently_added(
                                    ui,
                                    ctx,
                                    &self.tracks,
                                    &self.recent_albums,
                                    cur_path,
                                    active_album_ref,
                                    snap.playing,
                                    None,
                                    &mut self.recently_added_scroll_y,
                                    lock_scroll,
                                    &mut self.covers,
                                )
                            }
                        }
                        NavView::Albums => {
                            if dialog_active {
                                if grid_alpha > 0.005 {
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new().max_rect(panel_rect),
                                        |ui| {
                                            ui.disable();
                                            ui.set_opacity(grid_alpha);
                                            let _ = render_albums_view(
                                                ui,
                                                ctx,
                                                &self.albums,
                                                active_album_ref,
                                                snap.playing,
                                                hidden_album,
                                                &mut self.albums_scroll_y,
                                                lock_scroll,
                                                &mut self.covers,
                                            );
                                        },
                                    );
                                }
                                None
                            } else {
                                render_albums_view(
                                    ui,
                                    ctx,
                                    &self.albums,
                                    active_album_ref,
                                    snap.playing,
                                    None,
                                    &mut self.albums_scroll_y,
                                    lock_scroll,
                                    &mut self.covers,
                                )
                            }
                        }
                        NavView::HiRes => {
                            if dialog_active {
                                if grid_alpha > 0.005 {
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new().max_rect(panel_rect),
                                        |ui| {
                                            ui.disable();
                                            ui.set_opacity(grid_alpha);
                                            let _ = render_albums_view(
                                                ui,
                                                ctx,
                                                &self.hires_albums,
                                                active_album_ref,
                                                snap.playing,
                                                hidden_album,
                                                &mut self.albums_scroll_y,
                                                lock_scroll,
                                                &mut self.covers,
                                            );
                                        },
                                    );
                                }
                                None
                            } else {
                                render_albums_view(
                                    ui,
                                    ctx,
                                    &self.hires_albums,
                                    active_album_ref,
                                    snap.playing,
                                    None,
                                    &mut self.albums_scroll_y,
                                    lock_scroll,
                                    &mut self.covers,
                                )
                            }
                        }
                        NavView::Favorites => {
                            let fav_tracks: Vec<ScannedTrack> = Vec::new();
                            render_favorites_view(
                                ui,
                                ctx,
                                &fav_tracks,
                                cur_path,
                                &mut self.covers,
                            )
                        }
                        NavView::Artists => render_artists_view(
                            ui,
                            ctx,
                            &self.artists,
                            &self.tracks,
                            self.selected_artist.as_deref(),
                            cur_path,
                            &mut self.covers,
                        ),
                        NavView::Songs => render_songs_view(
                            ui,
                            ctx,
                            &self.tracks,
                            cur_path,
                            snap.playing,
                            &mut self.songs_scroll_y,
                            &mut self.covers,
                        ),
                        NavView::SearchResults => render_search_results(
                            ui,
                            ctx,
                            &self.search,
                            &self.tracks,
                            &self.albums,
                            cur_path,
                            &mut self.covers,
                        ),
                        NavView::Settings => render_settings_view(
                            ui,
                            &snap,
                            self.bit_perfect,
                            self.output_mode,
                            self.use_album_gain,
                            self.selected_device.as_deref(),
                            &self.devices,
                            &self.watched_folders,
                            self.tracks.len(),
                            self.albums.len(),
                        ),
                    };
                    });

                    if dialog_active {
                        if let Some(album_name) = self.selected_album.as_deref() {
                            if let Some(album) = self.albums.iter().find(|a| a.title == album_name)
                            {
                                let album_tracks: Vec<&ScannedTrack> = self
                                    .cached_album_detail_indices
                                    .iter()
                                    .filter_map(|&idx| self.tracks.get(idx))
                                    .collect();
                                let mut detail_act = None;
                                ui.allocate_new_ui(
                                    egui::UiBuilder::new().max_rect(full_rect),
                                    |ui| {
                                        detail_act = render_album_detail(
                                            ui,
                                            ctx,
                                            album,
                                            &album_tracks,
                                            cur_path,
                                            self.album_origin_rect,
                                            eased,
                                            &mut self.covers,
                                        );
                                    },
                                );
                                if detail_act.is_some() {
                                    view_action = detail_act;
                                }
                            }
                        }
                    }
                }
            });

        // 2. Bottom-Center Floating Pill across full viewport width
        if !self.lyrics_open || self.lyrics_transition < 0.995 {
            let screen = ctx.screen_rect();
            let content_rect = screen;

            let current = self.current_path.as_deref().and_then(|p| {
                self.track_index_by_path
                    .get(p)
                    .and_then(|&idx| self.tracks.get(idx))
            });
            transport_action = render_transport_bar(
                ctx,
                content_rect,
                current,
                &snap,
                self.shuffle,
                &self.repeat,
                self.lyrics_open,
                self.lyrics_transition,
                self.up_next_open,
                self.active_cover_texture.as_ref(),
                &mut self.covers,
                &mut self.pill_artwork_rect,
                &mut self.volume_icon_rect,
                &mut self.volume_popover_rect,
                self.last_volume_scroll_time,
            );
        }

        // 4. Full-Screen LyricsView Overlay (Order::Foreground)
        let up_next_track = self.queue.first().and_then(|p| {
            self.track_index_by_path
                .get(p)
                .and_then(|&idx| self.tracks.get(idx))
        });
        let current_for_lyrics = self.current_path.as_deref().and_then(|p| {
            self.track_index_by_path
                .get(p)
                .and_then(|&idx| self.tracks.get(idx))
        });
        let lyrics_current = if self.active_track_lrc_path == self.current_path {
            self.active_track_with_lrc
                .as_ref()
                .or(current_for_lyrics)
        } else {
            current_for_lyrics
        };
        let lyrics_action = render_lyrics_overlay(
            ctx,
            self.lyrics_open,
            self.lyrics_transition,
            self.pill_artwork_rect,
            &mut self.lyrics_state,
            lyrics_current,
            up_next_track,
            &snap,
            self.shuffle,
            &self.repeat,
            self.up_next_open,
            self.active_cover_texture.as_ref(),
            &mut self.covers,
        );

        // 5. Floating UpNextDrawer Popover (Order::Tooltip, above LyricsView & CentralPanel)
        let current_for_queue = self.current_path.as_deref().and_then(|p| {
            self.track_index_by_path
                .get(p)
                .and_then(|&idx| self.tracks.get(idx))
        });
        let up_next_action = render_up_next_popover(
            ctx,
            self.up_next_open,
            current_for_queue,
            &self.queue,
            &self.history,
            &self.tracks,
            self.autoplay,
            &mut self.covers,
        );

        // 5b. Auto-Hiding Floating Curved Glass Sidebar Overlay (Order::Foreground)
        if sidebar_t > 0.001 {
            let screen = ctx.screen_rect();
            let eased = if target_open {
                1.0 - (1.0 - sidebar_t).powi(5)
            } else {
                sidebar_t.powi(3)
            }
            .clamp(0.0, 1.0);
            let animated_x = -240.0 + (16.0 - (-240.0)) * eased;
            let card_y = 24.0;
            let card_w = 216.0;
            let card_h = (screen.height() - 120.0).max(260.0);

            let hires_count = self.hires_albums.len();
            egui::Area::new(egui::Id::new("floating_glass_sidebar"))
                .order(egui::Order::Foreground)
                .movable(false)
                .constrain(false)
                .current_pos(egui::pos2(animated_x, card_y))
                .show(ctx, |ui| {
                    ui.set_clip_rect(screen);
                    Frame::new()
                        .fill(egui::Color32::from_rgba_unmultiplied(22, 22, 27, 244))
                        .stroke(Stroke::new(1.0_f32, egui::Color32::from_white_alpha(26)))
                        .corner_radius(egui::CornerRadius::same(22))
                        .shadow(egui::Shadow {
                            offset: [0, 8],
                            blur: 24,
                            spread: 0,
                            color: egui::Color32::from_black_alpha(145),
                        })
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width(card_w - 28.0);
                            ui.set_height(card_h - 28.0);
                            let focus_req = std::mem::take(&mut self.focus_search_next);
                            let (act, focused) = render_sidebar(
                                ui,
                                self.active_view,
                                &mut self.search,
                                focus_req,
                                self.albums.len(),
                                self.tracks.len(),
                                self.artists.len(),
                                hires_count,
                                0,
                            );
                            sidebar_action = act;
                            self.sidebar_search_focused = focused;
                        });
                });
        } else {
            self.sidebar_search_focused = false;
        }

        // 6. Single Global Fixed Traffic-Light Overlay (anchored top-right at y = 26px across all views)
        let screen = ctx.screen_rect();
        if let Some((msg, started)) = self.sync_toast.clone() {
            let elapsed = started.elapsed().as_secs_f32();
            if elapsed >= 3.0 {
                self.sync_toast = None;
            } else {
                let alpha = if elapsed < 0.2 {
                    (elapsed / 0.2).clamp(0.0, 1.0)
                } else if elapsed > 2.55 {
                    ((3.0 - elapsed) / 0.45).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                ctx.request_repaint_after(Duration::from_millis(16));
                let toast_w = (msg.chars().count() as f32 * 6.5 + 34.0).clamp(160.0, 290.0);
                let toast_h = 28.0_f32;
                let toast_rect = egui::Rect::from_min_size(
                    egui::Pos2::new(screen.max.x - 92.0 - toast_w, screen.min.y + 17.0),
                    egui::vec2(toast_w, toast_h),
                );
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("library_sync_toast"),
                ));
                painter.rect_filled(
                    toast_rect,
                    egui::CornerRadius::same(14),
                    egui::Color32::from_rgba_unmultiplied(24, 24, 30, (236.0 * alpha).round() as u8),
                );
                painter.rect_stroke(
                    toast_rect,
                    egui::CornerRadius::same(14),
                    Stroke::new(
                        1.0_f32,
                        egui::Color32::from_white_alpha((32.0 * alpha).round() as u8),
                    ),
                    egui::StrokeKind::Inside,
                );
                painter.circle_filled(
                    egui::Pos2::new(toast_rect.min.x + 13.0, toast_rect.center().y),
                    3.2,
                    egui::Color32::from_rgba_unmultiplied(52, 211, 153, (255.0 * alpha).round() as u8),
                );
                painter.text(
                    egui::Pos2::new(toast_rect.min.x + 23.0, toast_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &msg,
                    egui::FontId::proportional(11.5),
                    egui::Color32::from_white_alpha((240.0 * alpha).round() as u8),
                );
            }
        }
        let wc_area = egui::Area::new(egui::Id::new("global_window_controls"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::Pos2::new(screen.max.x - 74.0, screen.min.y + 20.0))
            .show(ctx, |ui| {
                super::window_controls::render_window_controls(ui, ctx);
            });
        let mut top_button_rects = vec![wc_area.response.rect.expand(4.0)];
        if self.lyrics_open {
            // Exclude ‹ Library pill (left) from top-bar drag
            top_button_rects.push(egui::Rect::from_min_max(
                egui::Pos2::new(screen.min.x + 24.0, screen.min.y + 8.0),
                egui::Pos2::new(screen.min.x + 132.0, screen.min.y + 44.0),
            ));
        }

        // Top 36px Window-Chrome Drag & Double-Click across all views
        let top_strip = egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), 36.0));
        let (should_drag, should_toggle_max) = ctx.input(|i| {
            let pos = i.pointer.interact_pos();
            let in_empty_top = pos.is_some_and(|p| {
                top_strip.contains(p) && !top_button_rects.iter().any(|r| r.contains(p))
            });
            let origin_in_empty_top = i.pointer.press_origin().is_some_and(|orig| {
                top_strip.contains(orig) && !top_button_rects.iter().any(|r| r.contains(orig))
            });
            let drag = in_empty_top
                && origin_in_empty_top
                && i.pointer.primary_down()
                && i.pointer.delta().length_sq() > 0.5;
            let dbl =
                in_empty_top && i.pointer.button_double_clicked(egui::PointerButton::Primary);
            (drag, dbl)
        });
        if should_toggle_max && focus_stable {
            let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
        } else if should_drag && focus_stable {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        self.was_focused = is_focused;

        if let Some(act) = sidebar_action {
            match act {
                SidebarAction::Navigate(v) => {
                    if !matches!(v, NavView::Albums | NavView::Recent | NavView::HiRes) {
                        self.selected_album = None;
                        self.album_origin_rect = None;
                        self.album_detail_open = false;
                        self.album_detail_t = 0.0;
                    }
                    self.active_view = v;
                }
                SidebarAction::ShuffleLibrary => {
                    if !self.tracks.is_empty() {
                        self.shuffle = true;
                        let mut paths: Vec<String> =
                            self.tracks.iter().map(|t| t.path.clone()).collect();
                        let nanos = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.subsec_nanos() as usize)
                            .unwrap_or(0);
                        let start_idx = nanos % paths.len();
                        let first = paths.swap_remove(start_idx);
                        self.queue = paths;
                        self.play_path(&first, true);
                    }
                }
            }
        }

        if let Some(act) = transport_action {
            match act {
                TransportAction::TogglePlay => self.toggle_play_or_start(),
                TransportAction::Prev => self.play_prev(),
                TransportAction::Next => self.play_next(),
                TransportAction::ToggleShuffle => self.shuffle = !self.shuffle,
                TransportAction::CycleRepeat => {
                    self.repeat = match self.repeat.as_str() {
                        "off" => "all",
                        "all" => "one",
                        _ => "off",
                    }
                    .to_string();
                }
                TransportAction::SeekMs(ms) => {
                    let _ = self.audio.seek(ms);
                }
                TransportAction::SetVolume(v) => {
                    let _ = self.audio.set_volume(v);
                    self.persisted.volume = Some(v);
                }
                TransportAction::ToggleLyrics => self.set_lyrics_open(!self.lyrics_open),
                TransportAction::ToggleQueue => self.up_next_open = !self.up_next_open,
            }
        }

        if let Some(act) = lyrics_action {
            match act {
                LyricsAction::Close => self.set_lyrics_open(false),
                LyricsAction::TogglePlay => self.toggle_play_or_start(),
                LyricsAction::Prev => self.play_prev(),
                LyricsAction::Next => self.play_next(),
                LyricsAction::ToggleShuffle => self.shuffle = !self.shuffle,
                LyricsAction::CycleRepeat => {
                    self.repeat = match self.repeat.as_str() {
                        "off" => "all",
                        "all" => "one",
                        _ => "off",
                    }
                    .to_string();
                }
                LyricsAction::SeekMs(ms) => {
                    let _ = self.audio.seek(ms);
                }
                LyricsAction::SetVolume(v) => {
                    let _ = self.audio.set_volume(v);
                    self.persisted.volume = Some(v);
                }
                LyricsAction::ToggleQueue => self.up_next_open = !self.up_next_open,
            }
        }

        if let Some(act) = up_next_action {
            match act {
                UpNextAction::Close => self.up_next_open = false,
                UpNextAction::ClearQueue => self.queue.clear(),
                UpNextAction::ToggleAutoplay => {
                    self.autoplay = !self.autoplay;
                    self.persisted.autoplay = Some(self.autoplay);
                    let _ = save_state(&self.persisted);
                }
                UpNextAction::JumpToQueueIndex(idx) => {
                    if idx < self.queue.len() {
                        let path = self.queue.remove(idx);
                        self.play_path(&path, true);
                    }
                }
                UpNextAction::MoveQueueItem { from, to } => {
                    if from < self.queue.len() && to < self.queue.len() {
                        let item = self.queue.remove(from);
                        self.queue.insert(to, item);
                    }
                }
                UpNextAction::RemoveQueueIndex(idx) => {
                    if idx < self.queue.len() {
                        self.queue.remove(idx);
                    }
                }
                UpNextAction::PlayHistoryPath(path) => self.play_path(&path, true),
            }
        }

        if let Some(act) = view_action {
            match act {
                ViewAction::PlayTrack(path) => self.play_path(&path, true),
                ViewAction::PlaySongAt(idx) => {
                    if let Some(track) = self.tracks.get(idx).cloned() {
                        self.queue = self.tracks[idx + 1..]
                            .iter()
                            .map(|t| t.path.clone())
                            .collect();
                        self.play_path(&track.path, true);
                    }
                }
                ViewAction::PlayNextTrack(path) => {
                    self.queue.retain(|p| p != &path);
                    self.queue.insert(0, path);
                }
                ViewAction::AddToQueueTrack(path) => {
                    self.queue.push(path);
                }
                ViewAction::PlayAll { shuffle } => {
                    let all_paths: Vec<String> =
                        self.tracks.iter().map(|t| t.path.clone()).collect();
                    if let Some(first) = all_paths.first().cloned() {
                        self.shuffle = shuffle;
                        self.queue = all_paths.into_iter().skip(1).collect();
                        self.play_path(&first, true);
                    }
                }
                ViewAction::PlayAlbum { album, shuffle } => {
                    let album_tracks: Vec<String> = self
                        .tracks
                        .iter()
                        .filter(|t| t.album.trim().eq_ignore_ascii_case(album.trim()))
                        .map(|t| t.path.clone())
                        .collect();
                    if let Some(first) = album_tracks.first().cloned() {
                        self.shuffle = shuffle;
                        self.queue = album_tracks.into_iter().skip(1).collect();
                        self.play_path(&first, true);
                    }
                }
                ViewAction::PlayNextAlbum(album) => {
                    let album_tracks: Vec<String> = self
                        .tracks
                        .iter()
                        .filter(|t| t.album.trim().eq_ignore_ascii_case(album.trim()))
                        .map(|t| t.path.clone())
                        .collect();
                    for path in album_tracks.into_iter().rev() {
                        self.queue.insert(0, path);
                    }
                }
                ViewAction::AddToQueueAlbum(album) => {
                    let album_tracks: Vec<String> = self
                        .tracks
                        .iter()
                        .filter(|t| t.album.trim().eq_ignore_ascii_case(album.trim()))
                        .map(|t| t.path.clone())
                        .collect();
                    self.queue.extend(album_tracks);
                }
                ViewAction::GoToAlbum(album) => {
                    self.active_view = NavView::Albums;
                    self.open_album_detail(album, None);
                }
                ViewAction::OpenAlbum { album, origin_rect } => {
                    self.open_album_detail(album, origin_rect);
                }
                ViewAction::BackToAlbums => self.close_album_detail(),
                ViewAction::ImportFiles => self.trigger_import(ctx, false),
                ViewAction::ImportFolder => self.trigger_import(ctx, true),
                ViewAction::ClearSearch => {
                    self.search.clear();
                    self.active_view = NavView::Recent;
                }
                ViewAction::SelectArtist(artist) => self.selected_artist = Some(artist),
                ViewAction::SetBitPerfect { enabled, mode } => {
                    self.bit_perfect = enabled;
                    if let Some(m) = mode {
                        self.output_mode = m;
                    } else if enabled && self.output_mode == OutputMode::Shared {
                        #[cfg(target_os = "linux")]
                        {
                            self.output_mode = OutputMode::PipeWireRateMatched;
                        }
                        #[cfg(windows)]
                        {
                            self.output_mode = OutputMode::WasapiExclusive;
                        }
                    } else if !enabled {
                        self.output_mode = OutputMode::Shared;
                    }
                    let _ = self.audio.set_bit_perfect(enabled, Some(self.output_mode));
                }
                ViewAction::SetOutputDevice(dev) => {
                    self.selected_device = dev.clone();
                    let _ = self.audio.set_device(dev.clone());
                    self.persisted.output_device = dev;
                    let _ = save_state(&self.persisted);
                }
                ViewAction::SetReplayGainAlbum(rg) => {
                    self.use_album_gain = rg;
                    let _ = self.audio.set_replay_gain_mode(rg);
                }
                ViewAction::RemoveWatchedFolder(folder) => {
                    let removed = remove_watched_folder(&folder).unwrap_or_default();
                    self.watched_folders.retain(|f| f != &folder);
                    self.watcher.set_folders(&self.watched_folders);
                    if self.watched_folders.is_empty() {
                        self.tracks.clear();
                        self.queue.clear();
                        self.history.clear();
                        self.current_path = None;
                        self.shuffle = false;
                        self.repeat = "off".to_string();
                        self.persisted.shuffle = Some(false);
                        self.persisted.repeat = Some("off".to_string());
                        let _ = save_state(&self.persisted);
                        let _ = save_session(&self.current_session_state(0));
                    } else if !removed.is_empty() {
                        let removed_set: std::collections::HashSet<&str> =
                            removed.iter().map(String::as_str).collect();
                        self.tracks
                            .retain(|t| !removed_set.contains(t.path.as_str()));
                        self.queue.retain(|p| !removed_set.contains(p.as_str()));
                        self.history.retain(|p| !removed_set.contains(p.as_str()));
                    }
                    self.rebuild_indexes();
                    if let Some(sel_album) = self.selected_album.as_deref() {
                        if !self.albums.iter().any(|a| a.title == sel_album) {
                            self.selected_album = None;
                            self.album_origin_rect = None;
                            self.album_detail_open = false;
                            self.album_detail_t = 0.0;
                            self.cached_album_detail_name = None;
                            self.cached_album_detail_indices.clear();
                        }
                    }
                    if let Some(sel_artist) = self.selected_artist.as_deref() {
                        if !self.artists.iter().any(|a| a.name == sel_artist) {
                            self.selected_artist = None;
                        }
                    }
                }
                ViewAction::RescanLibrary => self.trigger_rescan(ctx),
                ViewAction::PruneMissingTracks => {
                    if let Ok(missing) = prune_missing_tracks() {
                        self.tracks.retain(|t| !missing.contains(&t.path));
                        self.rebuild_indexes();
                    }
                }
                ViewAction::ClearCoverCache => self.trigger_rebuild_artwork(ctx),
            }
        }

        let scroll_or_drag_active = ctx.input(|i| {
            i.smooth_scroll_delta.length_sq() > 0.01
                || i.raw_scroll_delta.length_sq() > 0.01
                || i.pointer.any_down()
        }) || ctx.dragged_id().is_some();
        let toast_active = self
            .sync_toast
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed().as_secs_f32() < 3.5);
        let vol_hud_active = self
            .last_volume_scroll_time
            .is_some_and(|t| t.elapsed().as_secs_f32() < 1.5);
        let album_target = if self.album_detail_open { 1.0 } else { 0.0 };
        if (self.album_detail_t - album_target).abs() > 0.001
            || scroll_or_drag_active
            || toast_active
            || vol_hud_active
        {
            ctx.request_repaint();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let snap = self.audio.snapshot();
        let session = self.current_session_state(snap.position_ms);
        let _ = save_session(&session);
        #[cfg(unix)]
        {
            let _ = std::fs::remove_file(crate::ipc_socket_path());
        }
    }
}
