use std::sync::mpsc;

use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};

pub enum MediaCmd {
    Play,
    Pause,
    Toggle,
    Next,
    Prev,
}

pub struct DesktopMedia {
    controls: Option<MediaControls>,
    rx: mpsc::Receiver<MediaCmd>,
}

impl DesktopMedia {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let config = PlatformConfig {
            dbus_name: "com.flacbox.player",
            display_name: "FlacBox",
            hwnd: None,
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
                    _ => None,
                };
                if let Some(cmd) = cmd {
                    let _ = tx.send(cmd);
                }
            });
        }
        Self { controls, rx }
    }

    pub fn poll_commands(&self) -> Vec<MediaCmd> {
        let mut out = Vec::new();
        while let Ok(cmd) = self.rx.try_recv() {
            out.push(cmd);
        }
        out
    }

    pub fn update(&mut self, title: Option<&str>, artist: Option<&str>, album: Option<&str>, playing: bool) {
        let Some(ctrl) = self.controls.as_mut() else {
            return;
        };
        if let Some(t) = title {
            let _ = ctrl.set_metadata(MediaMetadata {
                title: Some(t),
                artist,
                album,
                ..Default::default()
            });
            let _ = ctrl.set_playback(if playing {
                MediaPlayback::Playing { progress: None }
            } else {
                MediaPlayback::Paused { progress: None }
            });
        } else {
            let _ = ctrl.set_playback(MediaPlayback::Stopped);
        }
    }
}

