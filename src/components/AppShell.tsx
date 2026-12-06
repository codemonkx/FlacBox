import { useCallback, useEffect, useMemo, useRef, useState, startTransition } from "react";
import type { AudioSnapshot, Track, ViewId } from "../types";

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
import { WelcomeView } from "../views/WelcomeView";
import { LyricsView } from "../views/LyricsView";
import { SearchResultsView } from "../views/SearchResultsView";
import { isTauri } from "../lib/window";
import { getDemoScreen } from "../lib/demo";
import {
  audioListDevices,
  audioOpen,
  audioPause,
  audioSeek,
  audioSetDevice,
  audioSetReplayGainMode,
  audioSetVolume,
  audioSnapshot,
  audioToggle,
  registerGlobalShortcuts,
  unregisterGlobalShortcuts,
} from "../lib/audio";
import {
  buildAlbums,
  formatDuration,
  incrementalSync,
  libraryCacheStats,
  libraryClearCache,
  libraryPruneCache,
  libraryScanAudioFolder,
  loadLibrary,
  loadPersistedState,
  pickAudioFiles,
  pickAudioFolder,
  savePersistedState,
  scanLibrary,
  scanPaths,
  ScanProgress,
  STATE_VERSION,
  toTrack,
  type CacheStats,
} from "../lib/library";
import { moveItem } from "../lib/queue";
import { getPlaybackProgress, isSeekLocked, lockSeekProgress, setPlaybackProgress } from "../lib/playbackProgress";
import {
  DEFAULT_SHORTCUTS,
  SHORTCUT_LABELS,
  findShortcutConflict,
  keyFromEvent,
  mergeShortcuts,
  type ShortcutAction,
  type Shortcuts,
} from "../lib/shortcuts";

export function AppShell() {
  const initialDemoScreen = !isTauri ? getDemoScreen() : null;
  const [view, setView] = useState<ViewId>(
    initialDemoScreen === "lyrics"
      ? "lyrics"
      : initialDemoScreen === "albums"
        ? "albums"
        : "recent",
  );
  const [tracks, setTracks] = useState<Track[]>([]);
  const [currentId, setCurrentId] = useState<string | null>(null);
  const [queue, setQueue] = useState<Track[]>([]);
  const [history, setHistory] = useState<Track[]>([]);
  const [playing, setPlaying] = useState(false);
  const [durationMs, setDurationMs] = useState(0);
  const [volume, setVolume] = useState(0.7);
  const [queueOpen, setQueueOpen] = useState(initialDemoScreen === "upnext");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [shuffle, setShuffle] = useState(false);
  const [repeat, setRepeat] = useState<RepeatMode>("off");
  const [autoplay, setAutoplay] = useState(true);
  const [missingPaths, setMissingPaths] = useState<string[]>([]);
  const [missingTracks, setMissingTracks] = useState<Track[]>([]);
  const [shortcuts, setShortcuts] = useState<Shortcuts>(DEFAULT_SHORTCUTS);
  const [outputDevice, setOutputDevice] = useState<string | null>(null);
  const [useAlbumGain, setUseAlbumGain] = useState(false);
  const [showDynamicMesh, setShowDynamicMesh] = useState(true);
  const [showCodecBadges, setShowCodecBadges] = useState(true);
  const [enableMediaKeys, setEnableMediaKeys] = useState(false);
  const [enableScrobbling, setEnableScrobbling] = useState(false);
  const [devices, setDevices] = useState<string[]>([]);
  const [cacheStats, setCacheStats] = useState<CacheStats | null>(null);
  const [search, setSearch] = useState("");
  const [selectedAlbumId, setSelectedAlbumId] = useState<string | null>(null);
  const [showWelcome, setShowWelcome] = useState(true);
  const [scanProgress, setScanProgress] = useState<ScanProgress | null>(null);
  const previousViewRef = useRef<ViewId>("recent");
  const [searchResults, setSearchResults] = useState<Track[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [persistedWatchedFolders, setPersistedWatchedFolders] = useState<string[]>([]);
  const [isHydrated, setIsHydrated] = useState(false);
  const tracksRef = useRef<Track[]>([]);
  const queueRef = useRef<Track[]>([]);
  const currentRef = useRef<Track | null>(null);
  const playingRef = useRef(false);
  const generationRef = useRef(0);
  const handledEndRef = useRef<number | null>(null);
  const allowEmptyPruneRef = useRef(false);
  const loadSucceededRef = useRef(false);
  const seekTimerRef = useRef<number | null>(null);
  const seekPendingRef = useRef<number | null>(null);
  const seekLastAtRef = useRef(0);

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
  const filteredAlbums = useMemo(() => buildAlbums(filteredTracks), [filteredTracks]);
  const upNextTrack = useMemo(() => {
    if (queue.length > 0) return queue[0];
    if (!current || tracks.length === 0) return null;
    const idx = tracks.findIndex((t) => t.id === current.id);
    if (idx >= 0 && idx + 1 < tracks.length) return tracks[idx + 1];
    if (repeat === "all" && tracks.length > 1) return tracks[0];
    return null;
  }, [queue, current, tracks, repeat]);

  const persist = useCallback(
    async (next: {
      volume?: number;
      lastPath?: string | null;
      queuePaths?: string[];
      tracks?: Track[];
      shuffle?: boolean;
      repeat?: RepeatMode;
      autoplay?: boolean;
      outputDevice?: string | null;
      useAlbumGain?: boolean;
      showDynamicMesh?: boolean;
      showCodecBadges?: boolean;
      enableMediaKeys?: boolean;
      enableScrobbling?: boolean;
      shortcuts?: Shortcuts;
      watchedFolders?: string[];
    }) => {
      try {
        await savePersistedState({
          version: STATE_VERSION,
          volume: next.volume,
          lastPath: next.lastPath,
          queuePaths: next.queuePaths,
          shuffle: next.shuffle,
          repeat: next.repeat,
          autoplay: next.autoplay,
          outputDevice: next.outputDevice,
          useAlbumGain: next.useAlbumGain,
          showDynamicMesh: next.showDynamicMesh,
          showCodecBadges: next.showCodecBadges,
          enableMediaKeys: next.enableMediaKeys,
          enableScrobbling: next.enableScrobbling,
          shortcuts: next.shortcuts,
          watchedFolders: next.watchedFolders,
          tracks: next.tracks?.map((t) => ({
            id: t.id,
            path: t.path ?? t.id,
            title: t.title,
            artist: t.artist,
            album: t.album,
            albumArtist: t.albumArtist ?? null,
            durationMs: t.durationMs ?? 0,
            codec: t.codec,
            art: t.art,
            coverFile: t.coverFile ?? null,
          })),
        });
      } catch (e) {
        console.error(e);
      }
    },
    [],
  );

  const applySnapshot = useCallback((snap: Awaited<ReturnType<typeof audioSnapshot>> | null) => {
    if (!snap) return;
    if (
      snap.generation !== 0 &&
      generationRef.current !== 0 &&
      snap.generation !== generationRef.current
    ) {
      return;
    }
    setPlaying(snap.playing);
    setPlaybackProgress({
      positionMs: isSeekLocked() && !snap.ended ? undefined : (snap.positionMs ?? 0),
      durationMs: snap.durationMs ?? undefined,
      playing: snap.playing,
    });
    if (snap.durationMs != null) setDurationMs(snap.durationMs);
    if (typeof snap.volume === "number") setVolume(snap.volume);
    if (snap.error) setError(snap.error);
  }, []);

  const playTrack = useCallback(
    async (track: Track, opts?: { autoplay?: boolean; pushHistory?: boolean }) => {
      const autoplay = opts?.autoplay ?? true;
      const pushHistory = opts?.pushHistory ?? true;
      if (pushHistory && currentRef.current && currentRef.current.id !== track.id) {
        setHistory((h) => [currentRef.current as Track, ...h].slice(0, 20));
      }
      handledEndRef.current = null;
      setCurrentId(track.id);
      setDurationMs(track.durationMs ?? 0);
      setPlaybackProgress({ positionMs: 0, durationMs: track.durationMs ?? 0, playing: autoplay });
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
    },
    [applySnapshot],
  );

  const handlePlayTrack = useCallback((track: Track) => {
    void playTrack(track);
  }, [playTrack]);

  const handleToggleLyrics = useCallback(() => {
    setView((prev) => {
      if (prev === "lyrics") {
        return previousViewRef.current === "lyrics" ? "recent" : previousViewRef.current;
      }
      previousViewRef.current = prev;
      return "lyrics";
    });
  }, []);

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

  /** Pick a nearby track for autoplay: same artist, then same album, then any. */
  const pickSimilar = useCallback((list: Track[], current: Track | null) => {
    const pool = list.filter((t) => t.id !== current?.id);
    if (pool.length === 0) return null;
    if (shuffle) return pool[Math.floor(Math.random() * pool.length)];
    if (!current) return pool[0];
    const sameArtist = pool.filter((t) => t.artist === current.artist);
    const sameAlbum = pool.filter((t) => t.album === current.album);
    const candidates = sameArtist.length
      ? sameArtist
      : sameAlbum.length
        ? sameAlbum
        : pool;
    return candidates[Math.floor(Math.random() * candidates.length)];
  }, [shuffle]);

  const playNext = useCallback(
    async (opts?: { fromEnded?: boolean }) => {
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
        next = pickSimilar(list, cur);
      }
      if (next) await playTrack(next);
    },
    [autoplay, pickFromList, pickSimilar, playTrack, repeat, shuffle],
  );

  const playPrev = useCallback(async () => {
    if (getPlaybackProgress().positionMs > 3000) {
      try {
        const snap = await audioSeek(0);
        applySnapshot(snap);
      } catch {
        setPlaybackProgress({ positionMs: 0 });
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
  }, [applySnapshot, pickFromList, playTrack, repeat, shuffle]);

  useEffect(() => {
    let mounted = true;
    let syncTimer: number | undefined;
    (async () => {
      try {
        // Load library from persistent cache (tracks + watched folders)
        const library = await loadLibrary();
        const persisted = await loadPersistedState();
        
        if (!mounted) return;
        if (library !== null) {
          loadSucceededRef.current = true;
        }
        
        // Apply persisted settings
        if (typeof persisted.volume === "number") {
          setVolume(persisted.volume);
          await audioSetVolume(persisted.volume);
        }
        if (typeof persisted.shuffle === "boolean") setShuffle(persisted.shuffle);
        if (
          persisted.repeat === "off" ||
          persisted.repeat === "all" ||
          persisted.repeat === "one"
        ) {
          setRepeat(persisted.repeat);
        }
        if (typeof persisted.autoplay === "boolean") setAutoplay(persisted.autoplay);
        if (persisted.shortcuts) setShortcuts(mergeShortcuts(persisted.shortcuts));
        if (typeof persisted.outputDevice === "string" && persisted.outputDevice.trim()) {
          setOutputDevice(persisted.outputDevice);
          try {
            const snap = await audioSetDevice(persisted.outputDevice);
            if (snap?.generation) generationRef.current = snap.generation;
          } catch {
            // The saved device may no longer exist; fall back to the system default.
          }
        }
        if (typeof persisted.useAlbumGain === "boolean") setUseAlbumGain(persisted.useAlbumGain);
        if (typeof persisted.showDynamicMesh === "boolean") setShowDynamicMesh(persisted.showDynamicMesh);
        if (typeof persisted.showCodecBadges === "boolean") setShowCodecBadges(persisted.showCodecBadges);
        if (typeof persisted.enableMediaKeys === "boolean") setEnableMediaKeys(persisted.enableMediaKeys);
        if (typeof persisted.enableScrobbling === "boolean") setEnableScrobbling(persisted.enableScrobbling);
        
        const availableDevices = await audioListDevices();
        if (mounted) setDevices(availableDevices);
        const cached = await libraryCacheStats();
        if (mounted) setCacheStats(cached);

        // Convert cached library tracks to Track[]
        let merged: Track[] = [];
        let missing: Track[] = [];
        
        if (library && library.tracks.length > 0) {
          // Library loaded from cache - use it directly with covers
          merged = library.tracks.map(toTrack);
          
          // Set watched folders from library
          setPersistedWatchedFolders(library.watchedFolders ?? []);
          
          // Hide welcome screen since we have a library
          setShowWelcome(false);
        } else {
          // No cached library - fall back to persisted tracks if any
          const persistedTracks = (persisted.tracks ?? []).map((t) => ({
            id: t.id,
            path: t.path,
            title: t.title,
            artist: t.artist,
            album: t.album,
            albumArtist: t.album_artist ?? null,
            duration: formatDuration(t.durationMs),
            durationMs: t.durationMs,
            codec: t.codec,
            art: (t.art as Track["art"]) ?? "sunset",
          }));
          
          // Try to rescan to get fresh metadata (covers, duration, etc.) but keep all tracks
          const restorePaths = persistedTracks.map((t) => t.path).filter((p): p is string => !!p);
          const restored = restorePaths.length
            ? await scanPaths(restorePaths)
            : { imported: 0, added: 0, updated: 0, skipped: [], duplicates: [] };
          if (!mounted) return;

          const restoredLib = restored.imported > 0 ? await loadLibrary() : null;
          if (!mounted) return;
          const rescannedByPath = new Map(
            (restoredLib?.tracks ?? []).map((t) => [t.path, toTrack(t)]),
          );
          const skippedSet = new Set(restored.skipped);
          
          // Merge: use rescanned data where available, otherwise keep persisted
          merged = persistedTracks.map((t): Track => {
            if (!t.path) return t;
            const rescanned = rescannedByPath.get(t.path);
            if (rescanned) {
              // Use fresh metadata but keep track identity
              return { ...rescanned, id: t.id };
            }
            if (skippedSet.has(t.path)) {
              // File missing - keep persisted track but mark as missing
              return { ...t, missing: true };
            }
            return t;
          });
          
          // Keep ALL tracks, just separate missing ones for the banner
          missing = merged.filter((t): t is Track => t.missing === true);
          if (missing.length > 0) {
            setMissingPaths(missing.map((t) => t.path as string).filter(Boolean));
            setError(`${missing.length} saved track(s) could not be found.`);
          }
          
          if (merged.length > 0) {
            setShowWelcome(false);
          }
        }
        
        setTracks(merged);
        setMissingTracks(missing);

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
        
        // Delay incremental sync by 2000 ms so WebKitGTK completes its first interactive render.
        if (library?.watchedFolders?.length) {
          syncTimer = window.setTimeout(() => {
            if (!mounted) return;
            incrementalSync().then((result) => {
              if (!mounted) return;
              if (result?.newTracks.length) {
                const newTracks = result.newTracks.map(toTrack);
                setTracks((prev) => {
                  const byId = new Map(prev.map((t) => [t.id, t]));
                  for (const nt of newTracks) byId.set(nt.id, nt);
                  return Array.from(byId.values());
                });
              }
              if (result?.removedPaths.length) {
                setTracks((prev) => prev.filter((t) => t.path && !result.removedPaths.includes(t.path)));
              }
            }).catch(console.error);
          }, 2000);
        }
      } catch (e) {
        console.error(e);
      } finally {
        // Hydration attempt finished (success or failure): allow the debounced
        // persistence effect to run. The empty-list prune guard still protects
        // library.db if the load produced no tracks.
        if (mounted) setIsHydrated(true);
      }
    })();
    return () => {
      mounted = false;
      if (syncTimer !== undefined) window.clearTimeout(syncTimer);
    };
  }, []);

  const handleTrackEnded = useCallback(
    (snap: AudioSnapshot) => {
      if (!snap.path) return;
      const cur = currentRef.current;
      if (!cur?.path || cur.path !== snap.path) return;
      if (snap.ended && handledEndRef.current !== snap.generation) {
        handledEndRef.current = snap.generation;
        void playNext({ fromEnded: true });
      }
    },
    [playNext],
  );

  // Light device hot-plug detection; cheap enough at this interval.
  useEffect(() => {
    if (!isTauri) return;
    let cancelled = false;
    const refresh = async () => {
      const list = await audioListDevices();
      if (!cancelled) setDevices(list);
    };
    void refresh();
    const id = window.setInterval(refresh, 5000);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, []);

  // Show welcome view if library is empty
  useEffect(() => {
    if (tracks.length === 0 && !busy && !scanProgress) {
      setShowWelcome(true);
    } else {
      setShowWelcome(false);
    }
  }, [tracks.length, busy, scanProgress]);

  // Search results handling
  useEffect(() => {
    const q = search.trim().toLowerCase();
    if (q) {
      const results = tracks.filter((t) =>
        [t.title, t.artist, t.album, t.codec, t.path ?? ""].some((v) => v.toLowerCase().includes(q)),
      );
      setSearchResults(results);
      setSearchQuery(q);
      if (view !== "search-results") setView("search-results");
    } else {
      setSearchResults([]);
      setSearchQuery("");
    }
  }, [search, tracks, view]);

  useEffect(() => {
    if (!isTauri || !isHydrated) return;
    const t = window.setTimeout(() => {
      void persist({
        volume,
        lastPath: current?.path ?? null,
        queuePaths: queue.filter((t) => t.path).map((t) => t.path as string),
        tracks: [...tracks, ...missingTracks],
        shuffle,
        repeat,
        autoplay,
        outputDevice,
        useAlbumGain,
        showDynamicMesh,
        showCodecBadges,
        enableMediaKeys,
        enableScrobbling,
        shortcuts,
        watchedFolders: loadSucceededRef.current ? persistedWatchedFolders : undefined,
      });
      const keep = [...tracks, ...missingTracks].map((t) => t.path ?? t.id);
      // Never prune from an empty list unless the user explicitly cleared the
      // library: an empty `tracks` during startup must not delete library.db.
      if (keep.length > 0 || allowEmptyPruneRef.current) {
        allowEmptyPruneRef.current = false;
        void libraryPruneCache(keep);
      }
    }, 500);
    return () => window.clearTimeout(t);
  }, [
    volume,
    current?.path,
    queue,
    tracks,
    missingTracks,
    shuffle,
    repeat,
    autoplay,
    outputDevice,
    useAlbumGain,
    showDynamicMesh,
    showCodecBadges,
    enableMediaKeys,
    enableScrobbling,
    shortcuts,
    persistedWatchedFolders,
    isHydrated,
    persist,
  ]);

  // Register only the OS media keys; settings for other bindings apply in-window.
  useEffect(() => {
    if (!isTauri) return;
    if (enableMediaKeys) {
      void registerGlobalShortcuts().catch(console.error);
    } else {
      void unregisterGlobalShortcuts().catch(console.error);
    }
  }, [enableMediaKeys]);

  const handleImport = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const paths = await pickAudioFiles();
      if (paths.length === 0) return;
      const summary = await scanPaths(paths);
      if (summary.imported === 0) {
        setError(
          summary.skipped.length
            ? "Selected files could not be read."
            : "No supported audio files could be read.",
        );
        return;
      }
      const messages: string[] = [];
      if (summary.skipped.length > 0) {
        messages.push(`${summary.skipped.length} file(s) were skipped (unsupported or unreadable).`);
      }
      if (summary.duplicates.length > 0) {
        messages.push(`${summary.duplicates.length} duplicate file(s) detected and skipped.`);
      }
      if (messages.length > 0) {
        setError(messages.join(" "));
      }
      const lib = await loadLibrary();
      const loadedTracks: Track[] = (lib?.tracks ?? []).map(toTrack);
      const importedPathSet = new Set(paths);
      const newlyImported = loadedTracks.filter((t) => t.path && importedPathSet.has(t.path));
      startTransition(() => {
        setTracks(loadedTracks);
      });
      setMissingPaths((prev) => prev.filter((path) => !importedPathSet.has(path)));
      setMissingTracks((prev) => prev.filter((t) => !t.path || !importedPathSet.has(t.path)));
      const stats = await libraryCacheStats();
      if (stats) setCacheStats(stats);
      setShowWelcome(false);
      const firstImported = newlyImported[0] ?? loadedTracks[0];
      if (!currentRef.current && firstImported) {
        await playTrack(firstImported);
      } else if (newlyImported.length > 0) {
        setQueue((q) => [...q, ...newlyImported.filter((s) => s.id !== currentRef.current?.id)]);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }, [playTrack]);

  const handleImportFolder = useCallback(async () => {
    setBusy(true);
    setError(null);
    setScanProgress({ scanned: 0, total: 0, currentTrack: null, stage: "discovering" });
    try {
      const folder = await pickAudioFolder();
      if (!folder) return;
      
      const paths = await libraryScanAudioFolder(folder);

      if (paths.length === 0) {
        setError("No supported audio files found in the selected folder.");
        setScanProgress(null);
        return;
      }
      
      setScanProgress({ scanned: 0, total: paths.length, currentTrack: null, stage: "scanning" });
      
      const summary = await scanLibrary(paths, (progress) => {
        setScanProgress(progress);
      });
      
      if (summary.imported === 0) {
        setError(
          summary.skipped.length
            ? "Selected files could not be read."
            : "No supported audio files could be read.",
        );
        setScanProgress(null);
        return;
      }
      const messages: string[] = [];
      if (summary.skipped.length > 0) {
        messages.push(`${summary.skipped.length} file(s) were skipped (unsupported or unreadable).`);
      }
      if (summary.duplicates.length > 0) {
        messages.push(`${summary.duplicates.length} duplicate file(s) detected and skipped.`);
      }
      if (messages.length > 0) {
        setError(messages.join(" "));
      }

      const lib = await loadLibrary();
      const loadedTracks: Track[] = (lib?.tracks ?? []).map(toTrack);
      const importedPathSet = new Set(paths);
      const newlyImported = loadedTracks.filter((t) => t.path && importedPathSet.has(t.path));

      startTransition(() => {
        setTracks(loadedTracks);
      });
      setMissingPaths((prev) => prev.filter((path) => !importedPathSet.has(path)));
      setMissingTracks((prev) => prev.filter((t) => !t.path || !importedPathSet.has(t.path)));
      const stats = await libraryCacheStats();
      if (stats) setCacheStats(stats);
      setShowWelcome(false);
      setScanProgress(null);
      
      // Remember the imported folder so incremental sync scans it next launch.
      setPersistedWatchedFolders((prev) => Array.from(new Set([...prev, folder])));
      const persisted = await loadPersistedState();
      await savePersistedState({
        ...persisted,
        watchedFolders: Array.from(new Set([...(persisted.watchedFolders ?? []), folder])),
      });
      
      const firstImported = newlyImported[0] ?? loadedTracks[0];
      if (!currentRef.current && firstImported) {
        await playTrack(firstImported);
      } else if (newlyImported.length > 0) {
        setQueue((q) => [...q, ...newlyImported.filter((s) => s.id !== currentRef.current?.id)]);
      }
    } catch (e) {
      setError(String(e));
      setScanProgress(null);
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

  const runSeek = useCallback(
    async (ms: number) => {
      try {
        const snap = await audioSeek(ms);
        applySnapshot(snap);
      } catch (e) {
        console.error(e);
      }
    },
    [applySnapshot],
  );

  // Dragging the scrubber fires `onChange` on every pixel. Throttle the IPC to
  // ~10 seeks/second (leading + trailing), so the audio follows the drag
  // without flooding the command queue.
  const handleSeek = useCallback((ms: number) => {
    lockSeekProgress(ms);
    if (!currentRef.current?.path) return;

    const now = Date.now();
    const elapsed = now - seekLastAtRef.current;
    if (elapsed >= 100) {
      seekLastAtRef.current = now;
      void runSeek(ms);
      return;
    }

    seekPendingRef.current = ms;
    if (seekTimerRef.current != null) return;
    seekTimerRef.current = window.setTimeout(() => {
      seekTimerRef.current = null;
      const pending = seekPendingRef.current;
      seekPendingRef.current = null;
      if (pending == null) return;
      seekLastAtRef.current = Date.now();
      void runSeek(pending);
    }, 100 - elapsed);
  }, [runSeek]);

  // Drop any queued seek when the track changes or the shell unmounts.
  useEffect(() => {
    seekPendingRef.current = null;
    if (seekTimerRef.current != null) {
      window.clearTimeout(seekTimerRef.current);
      seekTimerRef.current = null;
    }
  }, [currentId]);

  useEffect(() => () => {
    if (seekTimerRef.current != null) window.clearTimeout(seekTimerRef.current);
  }, []);

  const handleVolume = useCallback(async (v: number) => {
    setVolume(v);
    if (isTauri) {
      const snap = await audioSetVolume(v);
      applySnapshot(snap);
    }
  }, [applySnapshot]);

  const handleClearLibrary = useCallback(async () => {
    await audioPause().catch(() => null);
    // Allow the debounced prune below to empty the tracks table on purpose.
    allowEmptyPruneRef.current = true;
    setTracks([]);
    setQueue([]);
    setHistory([]);
    setCurrentId(null);
    setPlaying(false);
    setDurationMs(0);
    setPlaybackProgress({ positionMs: 0, durationMs: 0, playing: false });
    setSelectedAlbumId(null);
    setError(null);
    setMissingPaths([]);
    setMissingTracks([]);
    generationRef.current = 0;
    handledEndRef.current = null;
    await persist({
      volume,
      lastPath: null,
      queuePaths: [],
      tracks: [],
      shuffle,
      repeat,
      autoplay,
      outputDevice,
      useAlbumGain,
      showDynamicMesh,
      showCodecBadges,
      enableMediaKeys,
      enableScrobbling,
      shortcuts,
    });
  }, [
    autoplay,
    enableMediaKeys,
    enableScrobbling,
    outputDevice,
    persist,
    repeat,
    shortcuts,
    shuffle,
    showCodecBadges,
    showDynamicMesh,
    useAlbumGain,
    volume,
  ]);

  const handleAddWatchedFolder = useCallback(async () => {
    const folder = await pickAudioFolder();
    if (!folder) return;

    const newFolders = Array.from(new Set([...persistedWatchedFolders, folder]));
    setPersistedWatchedFolders(newFolders);

    // Persist immediately so the folder survives a quick restart, then index it
    // right away instead of waiting for the next launch's incremental sync.
    try {
      const persisted = await loadPersistedState();
      await savePersistedState({ ...persisted, watchedFolders: newFolders });
    } catch (e) {
      setError(String(e));
    }

    setBusy(true);
    setError(null);
    setScanProgress({ scanned: 0, total: 0, currentTrack: null, stage: "discovering" });
    try {
      const paths = await libraryScanAudioFolder(folder);
      if (paths.length === 0) {
        return;
      }
      setScanProgress({ scanned: 0, total: paths.length, currentTrack: null, stage: "scanning" });
      const summary = await scanLibrary(paths, (progress) => setScanProgress(progress));
      if (summary.imported > 0) {
        const lib = await loadLibrary();
        const loadedTracks: Track[] = (lib?.tracks ?? []).map(toTrack);
        const importedPathSet = new Set(paths);
        startTransition(() => {
          setTracks(loadedTracks);
        });
        setMissingPaths((prev) => prev.filter((p) => !importedPathSet.has(p)));
        setMissingTracks((prev) => prev.filter((t) => !t.path || !importedPathSet.has(t.path)));
        setShowWelcome(false);
      }
      if (summary.skipped.length > 0 || summary.duplicates.length > 0) {
        setError(
          `${summary.skipped.length} file(s) skipped, ${summary.duplicates.length} duplicate(s).`,
        );
      }
      const stats = await libraryCacheStats();
      if (stats) setCacheStats(stats);
    } catch (e) {
      setError(String(e));
    } finally {
      setScanProgress(null);
      setBusy(false);
    }
  }, [persistedWatchedFolders]);

  const handleRemoveWatchedFolder = useCallback(async (folder: string) => {
    const newFolders = persistedWatchedFolders.filter((f) => f !== folder);
    setPersistedWatchedFolders(newFolders);
    const persisted = await loadPersistedState();
    await savePersistedState({
      ...persisted,
      watchedFolders: newFolders,
    });
    // Also remove tracks from this folder
    setTracks((prev) => prev.filter((t) => !t.path?.startsWith(folder)));
    setQueue((prev) => prev.filter((t) => !t.path?.startsWith(folder)));
  }, [persistedWatchedFolders]);

  const handleRemoveMissing = useCallback(async () => {
    if (missingPaths.length === 0) return;
    const missing = new Set(missingPaths);
    setTracks((prev) => prev.filter((t) => !t.path || !missing.has(t.path)));
    setQueue((prev) => prev.filter((t) => !t.path || !missing.has(t.path)));
    setHistory((prev) => prev.filter((t) => !t.path || !missing.has(t.path)));
    if (currentRef.current?.path && missing.has(currentRef.current.path)) {
      await audioPause().catch(() => null);
      setCurrentId(null);
      setPlaying(false);
      setDurationMs(0);
      setPlaybackProgress({ positionMs: 0, durationMs: 0, playing: false });
    }
    setMissingPaths([]);
    setMissingTracks([]);
    setError(null);
  }, [missingPaths]);

  const handleRescanMissing = useCallback(async () => {
    if (missingPaths.length === 0) return;
    setBusy(true);
    try {
      const summary = await scanPaths(missingPaths);
      if (summary.imported > 0) {
        const lib = await loadLibrary();
        const loadedTracks: Track[] = (lib?.tracks ?? []).map(toTrack);
        const found = new Set(loadedTracks.map((t) => t.path));
        startTransition(() => {
          setTracks(loadedTracks);
        });
        setMissingPaths((prev) => prev.filter((p) => !found.has(p)));
        setMissingTracks((prev) => prev.filter((t) => !t.path || !found.has(t.path)));
        setError(summary.skipped.length ? `${summary.skipped.length} file(s) are still missing.` : null);
      } else {
        setError("Still missing. Check that the files are connected and try again.");
      }
      setCacheStats(await libraryCacheStats());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }, [missingPaths]);

  const handleReorderQueue = useCallback((from: number, to: number) => {
    setQueue((prev) => moveItem(prev, from, to));
  }, []);

  const handleSelectDevice = useCallback(
    async (device: string | null) => {
      setOutputDevice(device);
      try {
        const snap = await audioSetDevice(device);
        if (snap?.generation) generationRef.current = snap.generation;
        applySnapshot(snap);
      } catch (e) {
        setError(String(e));
      }
    },
    [applySnapshot],
  );

  const handleToggleReplayGainMode = useCallback(async () => {
    const next = !useAlbumGain;
    setUseAlbumGain(next);
    try {
      const snap = await audioSetReplayGainMode(next);
      applySnapshot(snap);
    } catch (e) {
      setError(String(e));
    }
  }, [applySnapshot, useAlbumGain]);

  const handleToggleDynamicMesh = useCallback((checked: boolean) => {
    setShowDynamicMesh(checked);
  }, []);

  const handleToggleCodecBadges = useCallback((checked: boolean) => {
    setShowCodecBadges(checked);
  }, []);

  const handleToggleMediaKeys = useCallback((checked: boolean) => {
    setEnableMediaKeys(checked);
  }, []);

  const handleToggleScrobbling = useCallback((checked: boolean) => {
    setEnableScrobbling(checked);
  }, []);

  const handleRefreshDevices = useCallback(async () => {
    setDevices(await audioListDevices());
  }, []);

  const handleRefreshCache = useCallback(async () => {
    setCacheStats(await libraryCacheStats());
  }, []);

  const handleClearCache = useCallback(async () => {
    try {
      await libraryClearCache();
      setCacheStats(await libraryCacheStats());
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const handleChangeShortcut = useCallback((action: ShortcutAction, key: string) => {
    setShortcuts((prev) => {
      const conflict = findShortcutConflict(prev, action, key);
      if (conflict) {
        setError(`Shortcut conflicts with "${SHORTCUT_LABELS[conflict]}".`);
        return prev;
      }
      setError(null);
      return { ...prev, [action]: key };
    });
  }, []);

  const handleResetShortcuts = useCallback(() => {
    setShortcuts(DEFAULT_SHORTCUTS);
  }, []);

  const runShortcutAction = useCallback((action: string) => {
    const report = (p: Promise<unknown>) => p.catch((e) => console.error(e));
    switch (action) {
      case "togglePlay":
        void report(handleTogglePlay());
        break;
      case "next":
        void report(playNext());
        break;
      case "prev":
        void report(playPrev());
        break;
      case "seekForward": {
        const pos = getPlaybackProgress().positionMs;
        handleSeek(Math.min(durationMs || current?.durationMs || 0, pos + 5000));
        break;
      }
      case "seekBackward": {
        const pos = getPlaybackProgress().positionMs;
        handleSeek(Math.max(0, pos - 5000));
        break;
      }
      case "volumeUp":
        void report(handleVolume(Math.min(1, volume + 0.05)));
        break;
      case "volumeDown":
        void report(handleVolume(Math.max(0, volume - 0.05)));
        break;
    }
  }, [handleTogglePlay, playNext, playPrev, handleSeek, handleVolume, durationMs, current?.durationMs, volume]);

  // Media keys arrive from the Rust handler as action names.
  useEffect(() => {
    if (!isTauri || !enableMediaKeys) return;

    let unlisten: (() => void) | null = null;
    let disposed = false;

    (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const off = await listen("global-shortcut", (event) => {
        runShortcutAction(String(event.payload));
      });
      if (disposed) off();
      else unlisten = off;
    })().catch(console.error);

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [enableMediaKeys, runShortcutAction]);

  // In-window shortcuts (Space, N, P, arrows, …). These never reach the OS,
  // so they cannot hijack keys used by other applications.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;

      const target = event.target as HTMLElement | null;
      if (target) {
        const tag = target.tagName.toLowerCase();
        if (tag === "input" || tag === "textarea" || tag === "select" || target.isContentEditable) {
          return;
        }
      }

      const pressed = keyFromEvent(event);
      if (!pressed) return;
      const action = (Object.keys(shortcuts) as ShortcutAction[]).find(
        (name) => shortcuts[name] === pressed,
      );
      if (!action) return;

      // Holding a transport key should not machine-gun track changes.
      if (event.repeat && (action === "togglePlay" || action === "next" || action === "prev")) {
        event.preventDefault();
        return;
      }

      event.preventDefault();
      runShortcutAction(action);
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [shortcuts, runShortcutAction]);

  // Tray menu buttons are emitted from Rust; wire them to the same actions.
  useEffect(() => {
    if (!isTauri) return;

    let unlisten: Array<() => void> = [];
    let disposed = false;

    (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const bindings: Array<[string, () => void]> = [
        ["tray-play-pause", () => runShortcutAction("togglePlay")],
        ["tray-next", () => runShortcutAction("next")],
        ["tray-prev", () => runShortcutAction("prev")],
      ];
      for (const [event, handler] of bindings) {
        const off = await listen(event, handler);
        if (disposed) off();
        else unlisten.push(off);
      }
    })().catch(console.error);

    return () => {
      disposed = true;
      unlisten.forEach((off) => off());
    };
  }, [runShortcutAction]);

  return (
    <div className="h-full w-full bg-transparent">
      <div className="relative flex h-full w-full overflow-hidden rounded-shell border border-line bg-canvas shadow-[0_24px_80px_rgba(0,0,0,0.55)]">
        <Sidebar
          activeView={view}
          onNavigate={setView}
          onImport={handleImport}
          onImportFolder={handleImportFolder}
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
            durationMs={durationMs || current?.durationMs || 0}
            onSeek={handleSeek}
            volume={volume}
            onVolumeChange={handleVolume}
            queueOpen={queueOpen}
            onToggleQueue={() => setQueueOpen((value) => !value)}
            lyricsActive={view === "lyrics"}
            onToggleLyrics={handleToggleLyrics}
            shuffle={shuffle}
            onToggleShuffle={() => setShuffle((v) => !v)}
            repeat={repeat}
            onCycleRepeat={() => setRepeat((r) => (r === "off" ? "all" : r === "all" ? "one" : "off"))}
            onSnapshot={applySnapshot}
            onTrackEnded={handleTrackEnded}
          />

          {error ? (
            <div className="border-b border-line bg-accent/10 px-6 py-2 text-body text-accent-bright">{error}</div>
          ) : null}

          {missingPaths.length > 0 ? (
            <div className="flex items-center justify-between gap-3 border-b border-line bg-amber-400/[0.06] px-6 py-2 text-body text-amber-200">
              <span className="truncate">
                {missingPaths.length} track(s) from your saved library are missing.
              </span>
              <div className="flex shrink-0 items-center gap-2">
                <button
                  type="button"
                  onClick={() => void handleRescanMissing()}
                  className="rounded-md border border-line px-2.5 py-1 text-meta font-medium text-ink-soft hover:bg-white/[0.07]"
                >
                  Rescan
                </button>
                <button
                  type="button"
                  onClick={() => void handleRemoveMissing()}
                  className="rounded-md border border-line px-2.5 py-1 text-meta font-medium text-accent-bright hover:bg-accent/10"
                >
                  Remove from library
                </button>
              </div>
            </div>
          ) : null}

          {!(showWelcome && view !== "settings") && scanProgress ? (
            <div className="flex items-center gap-3 border-b border-line bg-glass-soft px-6 py-2 text-body text-ink-soft">
              <span className="shrink-0 text-meta font-medium text-ink">
                {scanProgress.stage === "discovering"
                  ? "Discovering files…"
                  : scanProgress.stage === "saving"
                    ? "Saving library…"
                    : `Scanning ${scanProgress.scanned} / ${scanProgress.total}`}
              </span>
              <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-white/[0.08]">
                <div
                  className="h-full rounded-full bg-accent-bright transition-all duration-200"
                  style={{
                    width: `${scanProgress.total > 0 ? Math.min(100, Math.round((scanProgress.scanned / scanProgress.total) * 100)) : 0}%`,
                  }}
                />
              </div>
              {scanProgress.currentTrack ? (
                <span className="hidden max-w-xs truncate text-micro text-ink-faint lg:inline">
                  {scanProgress.currentTrack}
                </span>
              ) : null}
            </div>
          ) : null}

          <div className="min-h-0 flex-1 overflow-y-auto scrollbar-slim">
            {showWelcome && view !== "settings" ? (
              <WelcomeView
                onImport={handleImport}
                importing={busy}
                scanProgress={scanProgress}
              />
            ) : (
              <>
                {view === "recent" ? (
                  <RecentlyAdded
                    tracks={filteredTracks}
                    albums={albums}
                    currentTrackId={current?.id ?? null}
                    showCodecBadges={showCodecBadges}
                    onImport={handleImport}
                    importing={busy}
                    onPlayTrack={handlePlayTrack}
                    onOpenAlbum={(albumId) => {
                      setSelectedAlbumId(albumId);
                      setView("albums");
                    }}
                  />
                ) : null}

                {view === "albums" ? (
                  selectedAlbumId ? (
                    <AlbumDetail
                      tracks={tracks}
                      currentTrackId={current?.id ?? null}
                      playing={playing}
                      selectedAlbumId={selectedAlbumId}
                      showCodecBadges={showCodecBadges}
                      onBack={() => setSelectedAlbumId(null)}
                      onPlayTrack={handlePlayTrack}
                      onImport={handleImport}
                    />
                  ) : (
                    <AlbumsView
                      albums={filteredAlbums}
                      onOpenAlbum={(id) => setSelectedAlbumId(id)}
                    />
                  )
                ) : null}

                {view === "artists" ? (
                  <ArtistsView tracks={filteredTracks} onPlayTrack={handlePlayTrack} />
                ) : null}

                {view === "songs" ? (
                  <SongsView
                    tracks={filteredTracks}
                    currentTrackId={current?.id ?? null}
                    playing={playing}
                    showCodecBadges={showCodecBadges}
                    onPlayTrack={handlePlayTrack}
                  />
                ) : null}

                {view === "now-playing" ? (
                  <NowPlayingView
                    current={current}
                    playing={playing}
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
                    missingPaths={missingPaths}
                    onRemoveMissing={() => void handleRemoveMissing()}
                    onRescanMissing={() => void handleRescanMissing()}
                    devices={devices}
                    outputDevice={outputDevice}
                    onSelectDevice={(device) => void handleSelectDevice(device)}
                    onRefreshDevices={() => void handleRefreshDevices()}
                    cacheStats={cacheStats}
                    onRefreshCache={() => void handleRefreshCache()}
                    onClearCache={() => void handleClearCache()}
                    shortcuts={shortcuts}
                    onChangeShortcut={handleChangeShortcut}
                    onResetShortcuts={handleResetShortcuts}
                    useAlbumGain={useAlbumGain}
                    onToggleReplayGainMode={handleToggleReplayGainMode}
                    showDynamicMesh={showDynamicMesh}
                    onToggleDynamicMesh={handleToggleDynamicMesh}
                    showCodecBadges={showCodecBadges}
                    onToggleCodecBadges={handleToggleCodecBadges}
                    enableMediaKeys={enableMediaKeys}
                    onToggleMediaKeys={handleToggleMediaKeys}
                    enableScrobbling={enableScrobbling}
                    onToggleScrobbling={handleToggleScrobbling}
                    watchedFolders={persistedWatchedFolders}
                    onAddWatchedFolder={handleAddWatchedFolder}
                    onRemoveWatchedFolder={handleRemoveWatchedFolder}
                  />
                ) : null}

                {view === "search-results" ? (
                  <SearchResultsView
                    query={searchQuery}
                    tracks={searchResults}
                    onClear={() => {
                      setSearch("");
                      setSearchResults([]);
                      setSearchQuery("");
                      setView("recent");
                    }}
                    onPlayTrack={handlePlayTrack}
                    onOpenAlbum={(id) => {
                      setSelectedAlbumId(id);
                      setView("albums");
                    }}
                  />
                ) : null}
              </>
            )}
          </div>

        </main>

        <LyricsView
          open={view === "lyrics"}
          current={current}
          playing={playing}
          durationMs={durationMs || current?.durationMs || 0}
          onBack={handleToggleLyrics}
          onTogglePlay={handleTogglePlay}
          onPrev={() => void playPrev()}
          onNext={() => void playNext()}
          onSeek={handleSeek}
          onVolumeChange={handleVolume}
          volume={volume}
          shuffle={shuffle}
          onToggleShuffle={() => setShuffle((v) => !v)}
          repeat={repeat}
          onCycleRepeat={() => setRepeat((r) => (r === "off" ? "all" : r === "all" ? "one" : "off"))}
          onToggleQueue={() => setQueueOpen((v) => !v)}
          queueOpen={queueOpen}
          onToggleLyrics={handleToggleLyrics}
          lyricsActive={view === "lyrics"}
          showDynamicMesh={showDynamicMesh}
          upNextTrack={upNextTrack}
        />

        <UpNextDrawer
          open={queueOpen}
          onClose={() => setQueueOpen(false)}
          current={current}
          queue={queue}
          onRemove={(id) => setQueue((q) => q.filter((t) => t.id !== id))}
          onReorder={handleReorderQueue}
          onClear={() => setQueue([])}
          history={history}
          autoplay={autoplay}
          onToggleAutoplay={() => setAutoplay((v) => !v)}
        />
      </div>
    </div>
  );
}