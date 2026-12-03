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
import { WelcomeView } from "../views/WelcomeView";
import { LyricsView } from "../views/LyricsView";
import { SearchResultsView } from "../views/SearchResultsView";
import { isTauri } from "../lib/window";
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
  libraryCacheStats,
  libraryClearCache,
  libraryPruneCache,
  loadPersistedState,
  pickAudioFiles,
  pickAudioFolder,
  savePersistedState,
  scanPaths,
  STATE_VERSION,
  type CacheStats,
} from "../lib/library";
import { moveItem } from "../lib/queue";
import {
  DEFAULT_SHORTCUTS,
  SHORTCUT_LABELS,
  findShortcutConflict,
  mergeShortcuts,
  type ShortcutAction,
  type Shortcuts,
} from "../lib/shortcuts";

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
  const [scanProgress] = useState<{ current: number; total: number; currentFile?: string } | null>(null);
  const [lyricsActive, setLyricsActive] = useState(false);
  const [searchResults, setSearchResults] = useState<Track[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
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
    setPositionMs(snap.positionMs ?? 0);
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
    },
    [applySnapshot],
  );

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
        const restored = restorePaths.length
          ? await scanPaths(restorePaths)
          : { tracks: [], skipped: [], duplicates: [] };
        if (!mounted) return;

        const rescannedByPath = new Map(restored.tracks.map((t) => [t.path, t]));
        const skippedSet = new Set(restored.skipped);
        const available = persistedTracks
          .map((t) => (t.path ? (rescannedByPath.get(t.path) ?? t) : t))
          .filter((t) => !t.path || !skippedSet.has(t.path));
        const missing = persistedTracks.filter((t) => t.path && skippedSet.has(t.path));
        if (available.length > 0) setTracks(available);
        setMissingTracks(missing);
        if (missing.length > 0) {
          setMissingPaths(missing.map((t) => t.path as string));
          setError(`${missing.length} saved track(s) could not be found.`);
        }

        const byPath = new Map(available.map((t) => [t.path, t]));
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
    if (!isTauri) return;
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
      });
      void libraryPruneCache([...tracks, ...missingTracks].map((t) => t.path ?? t.id));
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
    persist,
  ]);

  // Register global shortcuts
  useEffect(() => {
    if (!isTauri) return;
    if (enableMediaKeys) {
      registerGlobalShortcuts(shortcuts);
    } else {
      unregisterGlobalShortcuts();
    }
  }, [enableMediaKeys, shortcuts]);

  const handleImport = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const paths = await pickAudioFiles();
      if (paths.length === 0) return;
      const result = await scanPaths(paths);
      if (result.tracks.length === 0) {
        setError(
          result.skipped.length
            ? "Selected files could not be read."
            : "No supported audio files could be read.",
        );
        return;
      }
      const messages: string[] = [];
      if (result.skipped.length > 0) {
        messages.push(`${result.skipped.length} file(s) were skipped (unsupported or unreadable).`);
      }
      if (result.duplicates.length > 0) {
        messages.push(`${result.duplicates.length} duplicate file(s) detected and skipped.`);
      }
      if (messages.length > 0) {
        setError(messages.join(" "));
      }
      setTracks((prev) => {
        const byId = new Map(prev.map((t) => [t.id, t]));
        for (const t of result.tracks) byId.set(t.id, t);
        return [...byId.values()];
      });
      const importedPaths = new Set(result.tracks.map((t) => t.path));
      setMissingPaths((prev) => prev.filter((path) => !importedPaths.has(path)));
      setMissingTracks((prev) => prev.filter((t) => !t.path || !importedPaths.has(t.path)));
      const stats = await libraryCacheStats();
      if (stats) setCacheStats(stats);
      setShowWelcome(false);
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

  const handleImportFolder = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const folder = await pickAudioFolder();
      if (!folder) return;
      
      const walkdir = (await import("walkdir")).default;
      const audioExtensions = new Set(["flac", "wav", "mp3", "m4a", "aac", "ogg", "opus", "alac", "aiff"]);
      const paths: string[] = await walkdir.async(folder);
      
      const filteredPaths = (await paths).filter((entry) => {
        const ext = entry.split(".").pop()?.toLowerCase();
        return ext && audioExtensions.has(ext);
      });

      if (filteredPaths.length === 0) {
        setError("No supported audio files found in the selected folder.");
        return;
      }
      
      const result = await scanPaths(filteredPaths);
      if (result.tracks.length === 0) {
        setError(
          result.skipped.length
            ? "Selected files could not be read."
            : "No supported audio files could be read.",
        );
        return;
      }
      const messages: string[] = [];
      if (result.skipped.length > 0) {
        messages.push(`${result.skipped.length} file(s) were skipped (unsupported or unreadable).`);
      }
      if (result.duplicates.length > 0) {
        messages.push(`${result.duplicates.length} duplicate file(s) detected and skipped.`);
      }
      if (messages.length > 0) {
        setError(messages.join(" "));
      }
      setTracks((prev) => {
        const byId = new Map(prev.map((t) => [t.id, t]));
        for (const t of result.tracks) byId.set(t.id, t);
        return [...byId.values()];
      });
      const importedPaths = new Set(result.tracks.map((t) => t.path));
      setMissingPaths((prev) => prev.filter((path) => !importedPaths.has(path)));
      setMissingTracks((prev) => prev.filter((t) => !t.path || !importedPaths.has(t.path)));
      const stats = await libraryCacheStats();
      if (stats) setCacheStats(stats);
      setShowWelcome(false);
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
      setPositionMs(0);
      setDurationMs(0);
    }
    setMissingPaths([]);
    setMissingTracks([]);
    setError(null);
  }, [missingPaths]);

  const handleRescanMissing = useCallback(async () => {
    if (missingPaths.length === 0) return;
    setBusy(true);
    try {
      const result = await scanPaths(missingPaths);
      if (result.tracks.length > 0) {
        setTracks((prev) => {
          const byId = new Map(prev.map((t) => [t.id, t]));
          for (const t of result.tracks) byId.set(t.id, t);
          return [...byId.values()];
        });
        const found = new Set(result.tracks.map((t) => t.path));
        setMissingPaths((prev) => prev.filter((p) => !found.has(p)));
        setMissingTracks((prev) => prev.filter((t) => !t.path || !found.has(t.path)));
        setError(result.skipped.length ? `${result.skipped.length} file(s) are still missing.` : null);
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

  // Global shortcut listener
  useEffect(() => {
    if (!isTauri || !enableMediaKeys) return;
    
    const handleGlobalShortcut = (shortcut: string) => {
      const action = Object.entries(shortcuts).find(([, binding]) => binding === shortcut)?.[0];
      if (!action) return;
      
      switch (action) {
        case "togglePlay":
          void handleTogglePlay();
          break;
        case "next":
          void playNext();
          break;
        case "prev":
          void playPrev();
          break;
        case "seekForward":
          void handleSeek(Math.min(durationMs || current?.durationMs || 0, positionMs + 5000));
          break;
        case "seekBackward":
          void handleSeek(Math.max(0, positionMs - 5000));
          break;
        case "volumeUp":
          void handleVolume(Math.min(1, volume + 0.05));
          break;
        case "volumeDown":
          void handleVolume(Math.max(0, volume - 0.05));
          break;
      }
    };
    
    let unlistenRef: (() => void) | null = null;
    
    const setupListener = async () => {
      const { listen } = await import("@tauri-apps/api/event");
      unlistenRef = await listen("global-shortcut", (event) => {
        handleGlobalShortcut(event.payload as string);
      });
    };
    
    setupListener();
    return () => { if (unlistenRef) unlistenRef(); };
  }, [enableMediaKeys, shortcuts, handleTogglePlay, playNext, playPrev, handleSeek, handleVolume, positionMs, durationMs, current?.durationMs, volume]);

  return (
    <div className="h-full w-full bg-transparent">
      <div className="flex h-full w-full overflow-hidden rounded-shell border border-line bg-canvas shadow-[0_24px_80px_rgba(0,0,0,0.55)]">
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

          <div className="min-h-0 flex-1 overflow-y-auto scrollbar-slim">
            {showWelcome ? (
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
                    onImport={handleImport}
                    importing={busy}
                    onPlayTrack={(t) => void playTrack(t)}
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
                  <SongsView
                    tracks={filteredTracks}
                    currentTrackId={current?.id ?? null}
                    onPlayTrack={(t) => void playTrack(t)}
                  />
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
                    onPlayTrack={(t) => void playTrack(t)}
                    onOpenAlbum={(id) => {
                      setSelectedAlbumId(id);
                      setView("albums");
                    }}
                  />
                ) : null}

                {view === "lyrics" ? (
                  <LyricsView
                    current={current}
                    playing={playing}
                    positionMs={positionMs}
                    durationMs={durationMs || current?.durationMs || 0}
                    onBack={() => setLyricsActive(false)}
                    onTogglePlay={handleTogglePlay}
                    onPrev={() => void playPrev()}
                    onNext={() => void playNext()}
                    onVolumeChange={handleVolume}
                    volume={volume}
                    onToggleQueue={() => setQueueOpen((v) => !v)}
                    queueOpen={queueOpen}
                    onToggleLyrics={() => setLyricsActive(false)}
                    lyricsActive={lyricsActive}
                    showDynamicMesh={showDynamicMesh}
                  />
                ) : null}
              </>
            )}
          </div>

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
        </main>
      </div>
    </div>
  );
}