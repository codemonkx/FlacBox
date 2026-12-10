#[derive(Clone, Debug)]
pub enum MediaCmd {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Prev,
    SeekOffsetUs(i64),
    SetPositionUs(u64),
    SetVolume(f32),
    SetShuffle(bool),
    SetRepeat(String),
    OpenPath(String),
    Raise,
}

#[derive(Clone, Default, PartialEq)]
pub struct MediaState {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub position_ms: u64,
    pub art_path: Option<String>,
    pub playing: bool,
    pub has_track: bool,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: String,
}

#[cfg(target_os = "linux")]
mod linux_mpris {
    use std::{
        collections::HashMap,
        sync::{mpsc, Arc, Mutex},
    };

    use zbus::{
        blocking::{connection::Builder, Connection},
        interface,
        object_server::SignalEmitter,
        zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
    };

    use super::{MediaCmd, MediaState};

    #[derive(Clone, PartialEq)]
    enum NotifyEvent {
        PlaybackStatus,
        Metadata,
        Volume,
        Shuffle,
        LoopStatus,
        Seeked(i64),
    }

    struct MprisRoot {
        tx: mpsc::Sender<MediaCmd>,
        ctx: egui::Context,
    }

    #[interface(name = "org.mpris.MediaPlayer2")]
    impl MprisRoot {
        fn raise(&self) {
            let _ = self.tx.send(MediaCmd::Raise);
            self.ctx.request_repaint();
        }

        fn quit(&self) {}

        #[zbus(property)]
        fn can_quit(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn can_raise(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn has_track_list(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn identity(&self) -> &str {
            "FlacBox"
        }

        #[zbus(property)]
        fn desktop_entry(&self) -> &str {
            "flacbox"
        }

        #[zbus(property)]
        fn supported_uri_schemes(&self) -> Vec<String> {
            vec!["file".to_string()]
        }

        #[zbus(property)]
        fn supported_mime_types(&self) -> Vec<String> {
            vec![
                "audio/flac".to_string(),
                "audio/x-flac".to_string(),
                "audio/mpeg".to_string(),
                "audio/mp4".to_string(),
                "audio/ogg".to_string(),
                "audio/wav".to_string(),
                "audio/x-wav".to_string(),
                "audio/aac".to_string(),
            ]
        }
    }

    struct MprisPlayer {
        state: Arc<Mutex<MediaState>>,
        tx: mpsc::Sender<MediaCmd>,
        ctx: egui::Context,
    }

    impl MprisPlayer {
        fn send(&self, cmd: MediaCmd) {
            let _ = self.tx.send(cmd);
            self.ctx.request_repaint();
        }

        fn build_metadata(st: &MediaState) -> HashMap<String, OwnedValue> {
            let mut map = HashMap::new();
            let track_path = if st.has_track {
                "/org/mpris/MediaPlayer2/Track/1"
            } else {
                "/org/mpris/MediaPlayer2/TrackList/NoTrack"
            };
            if let Ok(op) = ObjectPath::try_from(track_path) {
                if let Ok(val) = OwnedValue::try_from(Value::from(OwnedObjectPath::from(op))) {
                    map.insert("mpris:trackid".to_string(), val);
                }
            }
            if !st.has_track {
                return map;
            }
            let length_us = (st.duration_ms as i64).saturating_mul(1000);
            if let Ok(val) = OwnedValue::try_from(Value::from(length_us)) {
                map.insert("mpris:length".to_string(), val);
            }
            if let Some(title) = st.title.as_deref() {
                if let Ok(val) = OwnedValue::try_from(Value::from(title)) {
                    map.insert("xesam:title".to_string(), val);
                }
            }
            if let Some(artist) = st.artist.as_deref() {
                let artists = vec![artist.to_string()];
                if let Ok(val) = OwnedValue::try_from(Value::from(artists)) {
                    map.insert("xesam:artist".to_string(), val);
                }
            }
            if let Some(album) = st.album.as_deref() {
                if let Ok(val) = OwnedValue::try_from(Value::from(album)) {
                    map.insert("xesam:album".to_string(), val);
                }
            }
            if let Some(art) = st.art_path.as_deref() {
                let url = if art.starts_with("file://") {
                    art.to_string()
                } else {
                    format!("file://{art}")
                };
                if let Ok(val) = OwnedValue::try_from(Value::from(url)) {
                    map.insert("mpris:artUrl".to_string(), val);
                }
            }
            map
        }

        fn playback_status_str(st: &MediaState) -> &'static str {
            if !st.has_track {
                "Stopped"
            } else if st.playing {
                "Playing"
            } else {
                "Paused"
            }
        }

        fn loop_status_str(repeat: &str) -> &'static str {
            match repeat {
                "one" => "Track",
                "all" => "Playlist",
                _ => "None",
            }
        }
    }

    #[interface(name = "org.mpris.MediaPlayer2.Player")]
    impl MprisPlayer {
        fn next(&self) {
            self.send(MediaCmd::Next);
        }

        fn previous(&self) {
            self.send(MediaCmd::Prev);
        }

        fn pause(&self) {
            self.send(MediaCmd::Pause);
        }

        fn play_pause(&self) {
            self.send(MediaCmd::Toggle);
        }

        fn stop(&self) {
            self.send(MediaCmd::Stop);
        }

        fn play(&self) {
            self.send(MediaCmd::Play);
        }

        fn seek(&self, offset: i64) {
            self.send(MediaCmd::SeekOffsetUs(offset));
        }

        fn set_position(&self, _track_id: ObjectPath<'_>, position: i64) {
            if position >= 0 {
                self.send(MediaCmd::SetPositionUs(position as u64));
            }
        }

        fn open_uri(&self, uri: &str) {
            let path = uri.strip_prefix("file://").unwrap_or(uri);
            if !path.is_empty() {
                self.send(MediaCmd::OpenPath(path.to_string()));
            }
        }

        #[zbus(signal)]
        async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

        #[zbus(property)]
        fn playback_status(&self) -> String {
            let st = self.state.lock().unwrap_or_else(|p| p.into_inner());
            Self::playback_status_str(&st).to_string()
        }

        #[zbus(property)]
        fn loop_status(&self) -> String {
            let st = self.state.lock().unwrap_or_else(|p| p.into_inner());
            Self::loop_status_str(&st.repeat).to_string()
        }

        #[zbus(property)]
        fn set_loop_status(&self, status: &str) {
            let mapped = match status {
                "Track" => "one",
                "Playlist" => "all",
                _ => "off",
            };
            self.send(MediaCmd::SetRepeat(mapped.to_string()));
        }

        #[zbus(property)]
        fn rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn set_rate(&self, _rate: f64) {}

        #[zbus(property)]
        fn shuffle(&self) -> bool {
            let st = self.state.lock().unwrap_or_else(|p| p.into_inner());
            st.shuffle
        }

        #[zbus(property)]
        fn set_shuffle(&self, shuffle: bool) {
            self.send(MediaCmd::SetShuffle(shuffle));
        }

        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, OwnedValue> {
            let st = self.state.lock().unwrap_or_else(|p| p.into_inner());
            Self::build_metadata(&st)
        }

        #[zbus(property)]
        fn volume(&self) -> f64 {
            let st = self.state.lock().unwrap_or_else(|p| p.into_inner());
            st.volume.clamp(0.0, 1.0) as f64
        }

        #[zbus(property)]
        fn set_volume(&self, volume: f64) {
            self.send(MediaCmd::SetVolume(volume.clamp(0.0, 1.0) as f32));
        }

        #[zbus(property)]
        fn position(&self) -> i64 {
            let st = self.state.lock().unwrap_or_else(|p| p.into_inner());
            (st.position_ms as i64).saturating_mul(1000)
        }

        #[zbus(property)]
        fn minimum_rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn maximum_rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn can_go_next(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_go_previous(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_play(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_pause(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_seek(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_control(&self) -> bool {
            true
        }
    }

    pub struct DesktopMedia {
        state: Arc<Mutex<MediaState>>,
        last_sent: MediaState,
        notify_tx: mpsc::Sender<NotifyEvent>,
        rx: mpsc::Receiver<MediaCmd>,
    }

    impl DesktopMedia {
        pub fn new(ctx: egui::Context, _hwnd: Option<*mut std::ffi::c_void>) -> Self {
            let (cmd_tx, rx) = mpsc::channel();
            let (notify_tx, notify_rx) = mpsc::channel::<NotifyEvent>();
            let state = Arc::new(Mutex::new(MediaState {
                volume: 1.0,
                repeat: "off".to_string(),
                ..Default::default()
            }));
            let state_clone = Arc::clone(&state);

            std::thread::Builder::new()
                .name("flacbox-mpris".to_string())
                .spawn(move || {
                    let root = MprisRoot {
                        tx: cmd_tx.clone(),
                        ctx: ctx.clone(),
                    };
                    let player = MprisPlayer {
                        state: Arc::clone(&state_clone),
                        tx: cmd_tx,
                        ctx,
                    };
                    let conn: Connection = match Builder::session()
                        .and_then(|b| b.name("org.mpris.MediaPlayer2.flacbox"))
                        .and_then(|b| b.serve_at("/org/mpris/MediaPlayer2", root))
                        .and_then(|b| b.serve_at("/org/mpris/MediaPlayer2", player))
                        .and_then(|b| b.build())
                    {
                        Ok(c) => c,
                        Err(err) => {
                            eprintln!("MPRIS2 D-Bus init skipped: {err}");
                            return;
                        }
                    };

                    let obj_server = conn.object_server();
                    let Ok(iface_ref) =
                        obj_server.interface::<_, MprisPlayer>("/org/mpris/MediaPlayer2")
                    else {
                        return;
                    };

                    while let Ok(ev) = notify_rx.recv() {
                        let iface = iface_ref.get();
                        let emitter = iface_ref.signal_emitter();
                        let fut = async {
                            match ev {
                                NotifyEvent::PlaybackStatus => {
                                    let _ = iface.playback_status_changed(emitter).await;
                                }
                                NotifyEvent::Metadata => {
                                    let _ = iface.metadata_changed(emitter).await;
                                }
                                NotifyEvent::Volume => {
                                    let _ = iface.volume_changed(emitter).await;
                                }
                                NotifyEvent::Shuffle => {
                                    let _ = iface.shuffle_changed(emitter).await;
                                }
                                NotifyEvent::LoopStatus => {
                                    let _ = iface.loop_status_changed(emitter).await;
                                }
                                NotifyEvent::Seeked(pos_us) => {
                                    let _ = MprisPlayer::seeked(emitter, pos_us).await;
                                }
                            }
                        };
                        zbus::block_on(fut);
                    }
                })
                .ok();

            Self {
                state,
                last_sent: MediaState::default(),
                notify_tx,
                rx,
            }
        }

        pub fn poll_commands(&self) -> Vec<MediaCmd> {
            let mut out = Vec::new();
            for _ in 0..32 {
                match self.rx.try_recv() {
                    Ok(cmd) => out.push(cmd),
                    Err(_) => break,
                }
            }
            out
        }

        pub fn notify_seeked(&self, position_ms: u64) {
            let _ = self
                .notify_tx
                .send(NotifyEvent::Seeked((position_ms as i64).saturating_mul(1000)));
        }

        pub fn update(&mut self, next: MediaState) {
            let status_changed = next.playing != self.last_sent.playing
                || next.has_track != self.last_sent.has_track;
            let meta_changed = next.title != self.last_sent.title
                || next.artist != self.last_sent.artist
                || next.album != self.last_sent.album
                || next.duration_ms != self.last_sent.duration_ms
                || next.art_path != self.last_sent.art_path
                || next.has_track != self.last_sent.has_track;
            let vol_changed = (next.volume - self.last_sent.volume).abs() > 0.005;
            let shuffle_changed = next.shuffle != self.last_sent.shuffle;
            let repeat_changed = next.repeat != self.last_sent.repeat;
            let pos_changed = next.position_ms.abs_diff(self.last_sent.position_ms) >= 250;

            if !status_changed
                && !meta_changed
                && !vol_changed
                && !shuffle_changed
                && !repeat_changed
                && !pos_changed
            {
                return;
            }

            if let Ok(mut guard) = self.state.try_lock() {
                *guard = next.clone();
            }

            if status_changed {
                let _ = self.notify_tx.send(NotifyEvent::PlaybackStatus);
            }
            if meta_changed {
                let _ = self.notify_tx.send(NotifyEvent::Metadata);
            }
            if vol_changed {
                let _ = self.notify_tx.send(NotifyEvent::Volume);
            }
            if shuffle_changed {
                let _ = self.notify_tx.send(NotifyEvent::Shuffle);
            }
            if repeat_changed {
                let _ = self.notify_tx.send(NotifyEvent::LoopStatus);
            }

            self.last_sent = next;
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod fallback_media {
    use std::{sync::mpsc, time::Duration};

    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig, SeekDirection,
    };

    use super::{MediaCmd, MediaState};

    pub struct DesktopMedia {
        controls: Option<MediaControls>,
        rx: mpsc::Receiver<MediaCmd>,
        last_sent: MediaState,
    }

    impl DesktopMedia {
        pub fn new(ctx: egui::Context, hwnd: Option<*mut std::ffi::c_void>) -> Self {
            let (tx, rx) = mpsc::channel();
            let config = PlatformConfig {
                dbus_name: "com.flacbox.player",
                display_name: "FlacBox",
                hwnd,
            };
            let mut controls = MediaControls::new(config).ok();
            if let Some(ctrl) = controls.as_mut() {
                let _ = ctrl.attach(move |event: MediaControlEvent| {
                    let cmd = match event {
                        MediaControlEvent::Play => Some(MediaCmd::Play),
                        MediaControlEvent::Pause => Some(MediaCmd::Pause),
                        MediaControlEvent::Toggle => Some(MediaCmd::Toggle),
                        MediaControlEvent::Next => Some(MediaCmd::Next),
                        MediaControlEvent::Previous => Some(MediaCmd::Prev),
                        MediaControlEvent::Stop => Some(MediaCmd::Stop),
                        MediaControlEvent::Raise => Some(MediaCmd::Raise),
                        MediaControlEvent::OpenUri(uri) => {
                            let path = uri.strip_prefix("file://").unwrap_or(&uri);
                            Some(MediaCmd::OpenPath(path.to_string()))
                        }
                        MediaControlEvent::SetPosition(MediaPosition(pos)) => {
                            Some(MediaCmd::SetPositionUs(pos.as_micros() as u64))
                        }
                        MediaControlEvent::SeekBy(dir, dur) => {
                            let us = dur.as_micros() as i64;
                            Some(MediaCmd::SeekOffsetUs(match dir {
                                SeekDirection::Forward => us,
                                SeekDirection::Backward => -us,
                            }))
                        }
                        _ => None,
                    };
                    if let Some(cmd) = cmd {
                        let _ = tx.send(cmd);
                        ctx.request_repaint();
                    }
                });
            }
            Self {
                controls,
                rx,
                last_sent: MediaState::default(),
            }
        }

        pub fn poll_commands(&self) -> Vec<MediaCmd> {
            let mut out = Vec::new();
            while let Ok(cmd) = self.rx.try_recv() {
                out.push(cmd);
            }
            out
        }

        pub fn notify_seeked(&self, _position_ms: u64) {}

        pub fn update(&mut self, next: MediaState) {
            let meta_changed = next.title != self.last_sent.title
                || next.artist != self.last_sent.artist
                || next.album != self.last_sent.album
                || next.duration_ms != self.last_sent.duration_ms
                || next.art_path != self.last_sent.art_path
                || next.has_track != self.last_sent.has_track;
            let state_changed =
                next.playing != self.last_sent.playing || next.has_track != self.last_sent.has_track;
            let pos_jumped = next.position_ms.abs_diff(self.last_sent.position_ms) >= 1_000;
            if !meta_changed && !state_changed && !pos_jumped {
                return;
            }
            self.last_sent = next.clone();
            let Some(ctrl) = self.controls.as_mut() else {
                return;
            };
            if let Some(t) = next.title.as_deref() {
                let cover_url = next.art_path.as_deref().map(|art| {
                    if art.starts_with("file://") {
                        art.to_string()
                    } else {
                        format!("file:///{}", art.replace('\\', "/").trim_start_matches('/'))
                    }
                });
                if meta_changed {
                    let _ = ctrl.set_metadata(MediaMetadata {
                        title: Some(t),
                        artist: next.artist.as_deref(),
                        album: next.album.as_deref(),
                        cover_url: cover_url.as_deref(),
                        duration: (next.duration_ms > 0)
                            .then(|| Duration::from_millis(next.duration_ms)),
                    });
                }
                let progress = Some(MediaPosition(Duration::from_millis(next.position_ms)));
                let _ = ctrl.set_playback(if next.playing {
                    MediaPlayback::Playing { progress }
                } else {
                    MediaPlayback::Paused { progress }
                });
            } else {
                let _ = ctrl.set_playback(MediaPlayback::Stopped);
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux_mpris::DesktopMedia;

#[cfg(not(target_os = "linux"))]
pub use fallback_media::DesktopMedia;
