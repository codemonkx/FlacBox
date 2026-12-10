use std::{
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use notify::{event::ModifyKind, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

const AUDIO_EXTS: &[&str] = &[
    "flac", "m4a", "mp3", "wav", "ogg", "opus", "aiff", "aac", "alac",
];

pub struct SyncBatch {
    pub new_tracks: Vec<crate::library_store::ScannedTrack>,
    pub removed_paths: Vec<String>,
}

pub struct LibraryWatcher {
    folders_tx: mpsc::Sender<Vec<String>>,
}

impl LibraryWatcher {
    pub fn start(ctx: egui::Context, on_sync: mpsc::Sender<SyncBatch>) -> Self {
        let (folders_tx, folders_rx) = mpsc::channel::<Vec<String>>();

        thread::Builder::new()
            .name("flacbox-watcher".to_string())
            .spawn(move || {
                let mut current_folders: Vec<String> = Vec::new();
                let mut _watcher: Option<RecommendedWatcher> = None;
                let (fs_tx, fs_rx) = mpsc::channel::<notify::Result<Event>>();
                let mut debounce_deadline: Option<Instant> = None;

                loop {
                    // Check for updated watched folder list (non-blocking or short wait)
                    while let Ok(new_folders) = folders_rx.try_recv() {
                        if new_folders != current_folders {
                            current_folders = new_folders;
                            _watcher = build_watcher(&current_folders, fs_tx.clone());
                            if current_folders.is_empty() {
                                debounce_deadline = None;
                                while fs_rx.try_recv().is_ok() {}
                            }
                        }
                    }

                    match fs_rx.recv_timeout(Duration::from_millis(150)) {
                        Ok(Ok(ev)) => {
                            if !current_folders.is_empty() && is_relevant_event(&ev) {
                                debounce_deadline =
                                    Some(Instant::now() + Duration::from_millis(1500));
                            }
                            while let Ok(more) = fs_rx.try_recv() {
                                if let Ok(more_ev) = more {
                                    if !current_folders.is_empty() && is_relevant_event(&more_ev) {
                                        debounce_deadline =
                                            Some(Instant::now() + Duration::from_millis(1500));
                                    }
                                }
                            }
                        }
                        Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }

                    if let Some(deadline) = debounce_deadline {
                        if Instant::now() >= deadline {
                            debounce_deadline = None;
                            if let Ok(sync) = crate::library_store::incremental_sync() {
                                if !sync.new_tracks.is_empty() || !sync.removed_paths.is_empty() {
                                    let _ = on_sync.send(SyncBatch {
                                        new_tracks: sync.new_tracks,
                                        removed_paths: sync.removed_paths,
                                    });
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }
                }
            })
            .ok();

        Self { folders_tx }
    }

    pub fn set_folders(&self, folders: &[String]) {
        let _ = self.folders_tx.send(folders.to_vec());
    }
}

fn build_watcher(
    folders: &[String],
    fs_tx: mpsc::Sender<notify::Result<Event>>,
) -> Option<RecommendedWatcher> {
    if folders.is_empty() {
        return None;
    }
    let mut w = notify::recommended_watcher(move |res| {
        let _ = fs_tx.send(res);
    })
    .ok()?;

    for folder in folders {
        let p = Path::new(folder);
        if p.exists() {
            let _ = w.watch(p, RecursiveMode::Recursive);
        }
    }
    Some(w)
}

fn is_relevant_event(ev: &Event) -> bool {
    let interesting_kind = matches!(
        ev.kind,
        EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(_)) | EventKind::Remove(_)
    );
    if !interesting_kind {
        return false;
    }
    ev.paths.iter().any(|p| is_relevant_path(p, &ev.kind))
}

fn is_relevant_path(path: &Path, kind: &EventKind) -> bool {
    if path.is_dir() {
        return true;
    }
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let ext_lower = ext.to_ascii_lowercase();
        if AUDIO_EXTS.contains(&ext_lower.as_str()) {
            return true;
        }
    } else if matches!(kind, EventKind::Remove(_)) {
        // Removed directory has no extension and no longer exists on disk
        return true;
    }
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("cover.") || lower.starts_with("folder.") {
            return true;
        }
    }
    false
}

