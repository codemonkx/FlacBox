import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Track, ViewId } from "../types";

type RepeatMode = "off" | "all" | "one";
import { Sidebar } from "./Sidebar";
import { TopTransportBar } from "./TopTransportBar";
import { UpNextDrawer } from "./UpNextDrawer";
import { RecentlyAdded } from "../views/RecentlyAdded";
import { AlbumDetail } from "../views/AlbumDetail";
import { SongsView } from "../views/SongsView";
import { ArtistsView } from "../views/ArtistsView";
import { NowPlayingView } from "../views/NowPlayingView";
import { AlbumsView } from "../views/AlbumsView";
import { SettingsView } from "../views/SettingsView";
import { isTauri } from "../lib/window";
import {
  audioOpen,
  audioPause,
  audioSeek,
  audioSetVolume,
  audioSnapshot,
  audioToggle,
} from "../lib/audio";
import {
  buildAlbums,
  formatDuration,
  loadPersistedState,
  pickAudioFiles,
  savePersistedState,
  scanPaths,
} from "../lib/library";

export function AppShell() {
  const [view, setView] = useState<ViewId>("recent");
  const [tracks, setTracks] = useState<Track[]>([]);
  const [currentId, setCurrentId] = useState<string | null>(null);
  const [queue, setQueue] = useState<Track[]>([]);
  const [history, setHistory] = useState<Track[]>([]);
  const [playing, setPlaying] = useState(false);
  const [positionMs, setPositionMs] = useState(0);
  const [durationMs, setDurationMs] = useState(0);
  const [volume, setVolume] = useState(0.7);
  const [queueOpen, setQueueOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [shuffle, setShuffle] = useState(false);
  const [repeat, setRepeat] = useState<RepeatMode>("off");
  const [autoplay, setAutoplay] = useState(true);
  const [search, setSearch] = useState("");
  const [selectedAlbumId, setSelectedAlbumId] = useState<string | null>(null);
  const tracksRef = useRef<Track[]>([]);
  const queueRef = useRef<Track[]>([]);
  const currentRef = useRef<Track | null>(null);
  const playingRef = useRef(false);
  const generationRef = useRef(0);
  const handledEndRef = useRef<number | null>(null);

  useEffect(() => { tracksRef.current = tracks; }, [tracks]);
  useEffect(() => { queueRef.current = queue; }, [queue]);
  useEffect(() => { playingRef.current = playing; }, [playing]);

  const current = useMemo(
    () => tracks.find((t) => t.id === currentId) ?? queue.find((t) => t.id === currentId) ?? null,
    [tracks, queue, currentId],
  );
  useEffect(() => { currentRef.current = current; }, [current]);

  const albums = useMemo(() => buildAlbums(tracks), [tracks]);
  const filteredTracks = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return tracks;
    return tracks.filter((t) =>
      [t.title, t.artist, t.album, t.codec, t.path ?? ""].some((v) => v.toLowerCase().includes(q)),
    );
  }, [tracks, search]);

  const persist = useCallback(async (next: {
    volume?: number;
    lastPath?: string | null;
    queuePaths?: string[];
    tracks?: Track[];
    shuffle?: boolean;
    repeat?: RepeatMode;
    autoplay?: boolean;
  }) => {
    try {
      await savePersistedState({
        volume: next.volume,
        lastPath: next.lastPath,
        queuePaths: next.queuePaths,
        shuffle: next.shuffle,
        repeat: next.repeat,
        autoplay: next.autoplay,
        tracks: next.tracks?.map((t) => ({
          id: t.id,
          path: t.path ?? t.id,
          title: t.title,
          artist: t.artist,
          album: t.album,
          durationMs: t.durationMs ?? 0,
          codec: t.codec,
          art: t.art,
          coverDataUrl: null,
        })),
      });
    } catch (e) {
      console.error(e);
    }
  }, []);

  const applySnapshot = useCallback((snap: Awaited<ReturnType<typeof audioSnapshot>> | null) => {
    if (!snap) return;
    if (snap.generation !== 0 && generationRef.current !== 0 && snap.generation !== generationRef.current) {
      return;
    }
    setPlaying(snap.playing);
    setPositionMs(snap.positionMs ?? 0);
    if (snap.durationMs != null) setDurationMs(snap.durationMs);
    if (typeof snap.volume === "number") setVolume(snap.volume);
    if (snap.error) setError(snap.error);
  }, []);

  const playTrack = useCallback(async (track: Track, opts?: { autoplay?: boolean; pushHistory?: boolean }) => {
    const autoplay = opts?.autoplay ?? true;
    const pushHistory = opts?.pushHistory ?? true;
    if (pushHistory && currentRef.current && currentRef.current.id !== track.id) {
      setHistory((h) => [currentRef.current as Track, ...h].slice(0, 20));
    }
    handledEndRef.current = null;
    setCurrentId(track.id);
    setDurationMs(track.durationMs ?? 0);
    setPositionMs(0);
    setError(null);
    if (track.path) {
      try {
        const snap = await audioOpen(track.path, 0, autoplay);
        if (snap?.generation) generationRef.current = snap.generation;
        applySnapshot(snap);
        if (!autoplay) {
          const paused = await audioPause();
          applySnapshot(paused);
        }
      } catch (e) {
        setError(String(e));
        setPlaying(false);
      }
    } else {
      setPlaying(autoplay);
    }
  }, [applySnapshot]);

  const pickFromList = useCallback((list: Track[], current: Track | null, dir: 1 | -1) => {
    if (list.length === 0) return null;
    if (shuffle) {
      if (list.length === 1) return list[0];
      let next = current;
      let guard = 0;
      while ((!next || next.id === current?.id) && guard < 8) {
        next = list[Math.floor(Math.random() * list.length)];
        guard += 1;
      }
      return next ?? list[0];
    }
    if (!current) return dir === 1 ? list[0] : list[list.length - 1];
    const idx = list.findIndex((t) => t.id === current.id);
    if (idx === -1) return dir === 1 ? list[0] : list[list.length - 1];
    const nextIdx = idx + dir;
    if (nextIdx < 0 || nextIdx >= list.length) return null;
    return list[nextIdx];
  }, [shuffle]);

  const playNext = useCallback(async (opts?: { fromEnded?: boolean }) => {
    const fromEnded = opts?.fromEnded ?? false;
    const cur = currentRef.current;
    if (fromEnded && repeat === "one" && cur) {
      await playTrack(cur, { pushHistory: false });
      return;
    }

    const q = queueRef.current;
    if (q.length > 0) {
      const [next, ...rest] = q;
      setQueue(rest);
      await playTrack(next);
      return;
    }

    const list = tracksRef.current;
    if (!cur || list.length === 0) return;
    let next = pickFromList(list, cur, 1);
    if (!next && repeat === "all") {
      next = shuffle ? pickFromList(list, cur, 1) : list[0];
    }
    if (!next && fromEnded && autoplay) {
      next = shuffle ? pickFromList(list, cur, 1) : list[0];
    }
    if (next) await playTrack(next);
  }, [autoplay, pickFromList, playTrack, repeat, shuffle]);

  const playPrev = useCallback(async () => {
    if (positionMs > 3000) {
      try {
        const snap = await audioSeek(0);
        applySnapshot(snap);
      } catch {
        setPositionMs(0);
      }
      return;
    }
    const cur = currentRef.current;
    const list = tracksRef.current;
    if (!cur || list.length === 0) return;
    let prev = pickFromList(list, cur, -1);
    if (!prev && repeat === "all") {
      prev = shuffle ? pickFromList(list, cur, -1) : list[list.length - 1];
    }
    if (prev) await playTrack(prev);
  }, [applySnapshot, pickFromList, playTrack, positionMs, repeat, shuffle]);

  useEffect(() => {
    let mounted = true;
    (async () => {
      if (!isTauri) return;
      try {
        const persisted = await loadPersistedState();
        if (!mounted) return;
        if (typeof persisted.volume === "number") {
          setVolume(persisted.volume);
          await audioSetVolume(persisted.volume);
        }
        if (typeof persisted.shuffle === "boolean") setShuffle(persisted.shuffle);
        if (persisted.repeat === "off" || persisted.repeat === "all" || persisted.repeat === "one") {
          setRepeat(persisted.repeat);
        }
        if (typeof persisted.autoplay === "boolean") setAutoplay(persisted.autoplay);

        const persistedTracks = (persisted.tracks ?? []).map((t) => ({
          id: t.id,
          path: t.path,
          title: t.title,
          artist: t.artist,
          album: t.album,
          duration: formatDuration(t.durationMs),
          durationMs: t.durationMs,
          codec: t.codec,
          art: (t.art as Track["art"]) ?? "sunset",
        }));
        const restorePaths = persistedTracks.map((t) => t.path).filter((p): p is string => !!p);
        const restored = restorePaths.length ? await scanPaths(restorePaths) : { tracks: [], skipped: [] };
        if (!mounted) return;

        const rescannedByPath = new Map(restored.tracks.map((t) => [t.path, t]));
        const skippedSet = new Set(restored.skipped);
        const merged = persistedTracks
          .map((t) => (t.path ? rescannedByPath.get(t.path) ?? t : t))
          .filter((t) => !t.path || !skippedSet.has(t.path));
        if (merged.length > 0) setTracks(merged);
        if (restored.skipped.length > 0) setError(`${restored.skipped.length} saved track(s) could not be found.`);

        const byPath = new Map(merged.map((t) => [t.path, t]));
        const last = persisted.lastPath ? byPath.get(persisted.lastPath) : undefined;
        if (last) {
          setCurrentId(last.id);
          setDurationMs(last.durationMs ?? 0);
        }
        const q = (persisted.queuePaths ?? [])
          .map((p) => byPath.get(p))
          .filter((t): t is Track => !!t && t.id !== last?.id);
        if (q.length) setQueue(q);
      } catch (e) {
        console.error(e);
      }
    })();
    return () => { mounted = false; };
  }, []);

  useEffect(() => {
    if (!isTauri) return;
    const id = window.setInterval(async () => {
      try {
        const snap = await audioSnapshot();
        applySnapshot(snap);
        if (!snap.path) return;
        const cur = currentRef.current;
        if (!cur?.path || cur.path !== snap.path) return;
        if (snap.ended && handledEndRef.current !== snap.generation) {
          handledEndRef.current = snap.generation;
          await playNext({ fromEnded: true });
        }
      } catch {
        // ignore polling errors
      }
    }, 500);
    return () => window.clearInterval(id);
  }, [applySnapshot, playNext]);

  useEffect(() => {
    if (!isTauri) return;
    const t = window.setTimeout(() => {
      void persist({
        volume,
        lastPath: current?.path ?? null,
        queuePaths: queue.filter((t) => t.path).map((t) => t.path as string),
        tracks,
        shuffle,
        repeat,
        autoplay,
      });
    }, 500);
    return () => window.clearTimeout(t);
  }, [volume, current?.path, queue, tracks, shuffle, repeat, autoplay, persist]);


  const handleImport = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const paths = await pickAudioFiles();
      if (paths.length === 0) return;
      const result = await scanPaths(paths);
      if (result.tracks.length === 0) {
        setError(result.skipped.length ? "Selected files could not be read." : "No supported audio files could be read.");
        return;
      }
      if (result.skipped.length > 0) {
        setError(`${result.skipped.length} file(s) were skipped (unsupported or unreadable).`);
      }
      setTracks((prev) => {
        const byId = new Map(prev.map((t) => [t.id, t]));
        for (const t of result.tracks) byId.set(t.id, t);
        return [...byId.values()];
      });
      if (!currentRef.current) {
        await playTrack(result.tracks[0]);
      } else {
        setQueue((q) => [...q, ...result.tracks.filter((s) => s.id !== currentRef.current?.id)]);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }, [playTrack]);

  const handleTogglePlay = useCallback(async () => {
    if (!current) return;
    if (!current.path) {
      setPlaying((p) => !p);
      return;
    }
    const snap = await audioToggle();
    applySnapshot(snap);
  }, [current, applySnapshot]);

  const handleSeek = useCallback(async (ms: number) => {
    setPositionMs(ms);
    if (!current?.path) return;
    const snap = await audioSeek(ms);
    applySnapshot(snap);
  }, [current, applySnapshot]);

  const handleVolume = useCallback(async (v: number) => {
    setVolume(v);
    if (isTauri) {
      const snap = await audioSetVolume(v);
      applySnapshot(snap);
    }
  }, [applySnapshot]);

  const handleClearLibrary = useCallback(async () => {
    await audioPause().catch(() => null);
    setTracks([]);
    setQueue([]);
    setHistory([]);
    setCurrentId(null);
    setPlaying(false);
    setPositionMs(0);
    setDurationMs(0);
    setSelectedAlbumId(null);
    setError(null);
    generationRef.current = 0;
    handledEndRef.current = null;
    await persist({ volume, lastPath: null, queuePaths: [], tracks: [], shuffle, repeat, autoplay });
  }, [autoplay, persist, repeat, shuffle, volume]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const tag = target?.tagName?.toLowerCase();
      if (tag === "input" || tag === "textarea" || target?.isContentEditable) return;
      if (e.code === "Space") {
        e.preventDefault();
        void handleTogglePlay();
      } else if (e.key.toLowerCase() === "n") {
        void playNext();
      } else if (e.key.toLowerCase() === "p") {
        void playPrev();
      } else if (e.key === "ArrowRight") {
        void handleSeek(Math.min((durationMs || current?.durationMs || 0), positionMs + 5000));
      } else if (e.key === "ArrowLeft") {
        void handleSeek(Math.max(0, positionMs - 5000));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleTogglePlay, playNext, playPrev, handleSeek, positionMs, durationMs, current?.durationMs]);

  return (
    <div className="h-full w-full bg-transparent">
      <div className="flex h-full w-full overflow-hidden rounded-shell border border-line bg-canvas shadow-[0_24px_80px_rgba(0,0,0,0.55)]">
        <Sidebar
          activeView={view}
          onNavigate={setView}
          onImport={handleImport}
          importing={busy}
          query={search}
          onQueryChange={setSearch}
        />

        <main className="relative flex min-w-0 flex-1 flex-col">
          <TopTransportBar
            current={current}
            playing={playing}
            onTogglePlay={handleTogglePlay}
            onPrev={() => void playPrev()}
            onNext={() => void playNext()}
            positionMs={positionMs}
            durationMs={durationMs || current?.durationMs || 0}
            onSeek={handleSeek}
            volume={volume}
            onVolumeChange={handleVolume}
            queueOpen={queueOpen}
            onToggleQueue={() => setQueueOpen((value) => !value)}
            shuffle={shuffle}
            onToggleShuffle={() => setShuffle((v) => !v)}
            repeat={repeat}
            onCycleRepeat={() => setRepeat((r) => (r === "off" ? "all" : r === "all" ? "one" : "off"))}
          />

          {error ? (
            <div className="border-b border-line bg-accent/10 px-6 py-2 text-body text-accent-bright">{error}</div>
          ) : null}

          <div className="min-h-0 flex-1 overflow-y-auto scrollbar-slim">
            {view === "recent" ? (
              <RecentlyAdded
                tracks={filteredTracks}
                albums={albums}
                currentTrackId={current?.id ?? null}
                onImport={handleImport}
                importing={busy}
                onPlayTrack={(t) => void playTrack(t)}
                onOpenAlbum={(albumId) => { setSelectedAlbumId(albumId); setView("albums"); }}
              />
            ) : null}

            {view === "albums" ? (
              selectedAlbumId ? (
                <AlbumDetail
                  tracks={tracks}
                  currentTrackId={current?.id ?? null}
                  playing={playing}
                  selectedAlbumId={selectedAlbumId}
                  onBack={() => setSelectedAlbumId(null)}
                  onPlayTrack={(t) => void playTrack(t)}
                  onImport={handleImport}
                />
              ) : (
                <AlbumsView
                  albums={buildAlbums(filteredTracks)}
                  tracks={filteredTracks}
                  onOpenAlbum={(id) => setSelectedAlbumId(id)}
                />
              )
            ) : null}

            {view === "artists" ? (
              <ArtistsView tracks={filteredTracks} onPlayTrack={(t) => void playTrack(t)} />
            ) : null}

            {view === "songs" ? (
              <SongsView tracks={filteredTracks} currentTrackId={current?.id ?? null} onPlayTrack={(t) => void playTrack(t)} />
            ) : null}

            {view === "now-playing" ? (
              <NowPlayingView
                current={current}
                playing={playing}
                positionMs={positionMs}
                durationMs={durationMs || current?.durationMs || 0}
              />
            ) : null}

            {view === "settings" ? (
              <SettingsView
                trackCount={tracks.length}
                queueCount={queue.length}
                onImport={handleImport}
                onClearLibrary={() => void handleClearLibrary()}
                importing={busy}
              />
            ) : null}
          </div>

          <UpNextDrawer
            open={queueOpen}
            onClose={() => setQueueOpen(false)}
            current={current}
            queue={queue}
            onRemove={(id) => setQueue((q) => q.filter((t) => t.id !== id))}
            onClear={() => setQueue([])}
            history={history}
            autoplay={autoplay}
            onToggleAutoplay={() => setAutoplay((v) => !v)}
          />
        </main>
      </div>
    </div>
  );
}
