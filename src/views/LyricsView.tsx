import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  ChevronLeft,
  Heart,
  ListMusic,
  Mic,
  Pause,
  Play,
  Repeat2,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume1,
  Volume2,
} from "lucide-react";
import { cx } from "../lib/cx";
import { AlbumArt } from "../components/AlbumArt";
import { WindowControls } from "../components/WindowControls";
import { formatDuration } from "../lib/library";
import { usePlaybackProgress } from "../lib/playbackProgress";
import type { ArtVariant, Track } from "../types";

const AMBIENT_PALETTES: Record<ArtVariant, [string, string]> = {
  sunset: ["rgba(255,45,85,0.18)", "rgba(59,40,204,0.15)"],
  blonde: ["rgba(52,211,153,0.16)", "rgba(22,61,52,0.18)"],
  currents: ["rgba(191,90,242,0.18)", "rgba(94,92,230,0.16)"],
  "after-hours": ["rgba(250,36,60,0.20)", "rgba(251,191,36,0.10)"],
  orange: ["rgba(249,115,22,0.18)", "rgba(180,83,9,0.14)"],
  spaces: ["rgba(37,99,235,0.18)", "rgba(45,212,191,0.12)"],
  violet: ["rgba(167,139,250,0.18)", "rgba(109,40,217,0.16)"],
  gold: ["rgba(251,191,36,0.16)", "rgba(180,83,9,0.14)"],
  mint: ["rgba(16,185,129,0.17)", "rgba(6,95,70,0.15)"],
  ember: ["rgba(239,68,68,0.18)", "rgba(127,29,29,0.15)"],
  ocean: ["rgba(2,132,199,0.18)", "rgba(125,211,252,0.12)"],
};

type RepeatMode = "off" | "all" | "one";

interface LyricsViewProps {
  open: boolean;
  current: Track | null;
  playing: boolean;
  durationMs: number;
  onBack: () => void;
  onTogglePlay: () => void;
  onPrev: () => void;
  onNext: () => void;
  onSeek: (ms: number) => void;
  onVolumeChange: (v: number) => void;
  volume: number;
  shuffle: boolean;
  onToggleShuffle: () => void;
  repeat: RepeatMode;
  onCycleRepeat: () => void;
  onToggleQueue: () => void;
  queueOpen: boolean;
  onToggleLyrics: () => void;
  lyricsActive: boolean;
  showDynamicMesh: boolean;
  upNextTrack: Track | null;
}

interface LyricLine {
  time: number; // ms, or -1 for unsynced lines
  text: string;
}

function parseLRC(lrc: string): LyricLine[] {
  const lines = lrc.split("\n");
  const result: LyricLine[] = [];
  const timeRegex = /\[(\d{2}):(\d{2})(?:\.(\d{2,3}))?\]/g;
  for (const line of lines) {
    const matches = [...line.matchAll(timeRegex)];
    const text = line.replace(timeRegex, "").trim();
    if (!text) continue;
    for (const m of matches) {
      const min = parseInt(m[1], 10);
      const sec = parseInt(m[2], 10);
      const cs = m[3] ? parseInt(m[3].padEnd(3, "0"), 10) : 0;
      const time = (min * 60 + sec) * 1000 + cs;
      result.push({ time, text });
    }
  }
  result.sort((a, b) => a.time - b.time);
  return result;
}

function parseLyrics(raw: string): LyricLine[] {
  const synced = parseLRC(raw);
  if (synced.length > 0) return synced;
  return raw
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
    .map((text) => ({ time: -1, text }));
}

function formatFormatPill(codec: string): string {
  const upper = codec.toUpperCase();
  const isLossless =
    upper.includes("FLAC") ||
    upper.includes("ALAC") ||
    upper.includes("WAV") ||
    upper.includes("AIFF");
  const bitMatch = codec.match(/(\d+)-?bit/i);
  if (isLossless && bitMatch) return `Lossless · ${bitMatch[1]}-bit`;
  if (isLossless) return "Lossless";
  return codec.split(/\s+/).slice(0, 2).join(" ");
}

function formatAudioSpecs(track: Track, durationMs: number): string {
  const dur = durationMs || track.durationMs || 0;
  const kbps =
    track.bitrate && track.bitrate > 0
      ? track.bitrate
      : track.size && track.size > 0 && dur > 0
        ? Math.round((track.size * 8) / dur)
        : null;
  return kbps ? `${track.codec} · ${kbps.toLocaleString()} kbps` : track.codec;
}

export function LyricsView({
  open,
  current,
  playing,
  durationMs,
  onBack,
  onTogglePlay,
  onPrev,
  onNext,
  onSeek,
  onVolumeChange,
  volume,
  shuffle,
  onToggleShuffle,
  repeat,
  onCycleRepeat,
  onToggleQueue,
  queueOpen,
  onToggleLyrics,
  lyricsActive,
  showDynamicMesh,
  upNextTrack,
}: LyricsViewProps) {
  const { positionMs, durationMs: liveDurationMs, playing: livePlaying } = usePlaybackProgress();
  const effectiveDurationMs = liveDurationMs || durationMs;
  const effectivePlaying = livePlaying || playing;

  const [lyrics, setLyrics] = useState<LyricLine[]>([]);
  const [liked, setLiked] = useState(false);
  const [hidden, setHidden] = useState(!open);
  const [stageHeight, setStageHeight] = useState(0);
  const lyricsStageRef = useRef<HTMLDivElement>(null);
  const lyricsTrackRef = useRef<HTMLDivElement>(null);
  const lineRefs = useRef<Array<HTMLDivElement | null>>([]);
  const wheelTimerRef = useRef<number | null>(null);
  const currentYRef = useRef(48);
  const targetYRef = useRef(48);
  const wheelOffsetRef = useRef(0);
  const snapNextRef = useRef(true);
  const prevTrackIdRef = useRef<string | null>(current?.id ?? null);
  const prevUpNextIdRef = useRef<string | null>(upNextTrack?.id ?? null);
  const pendingDirRef = useRef<"next" | "prev" | null>(null);
  const switchDirRef = useRef<"next" | "prev">("next");

  const currentId = current?.id ?? null;
  if (currentId !== prevTrackIdRef.current) {
    if (pendingDirRef.current) {
      switchDirRef.current = pendingDirRef.current;
      pendingDirRef.current = null;
    } else if (currentId && currentId === prevUpNextIdRef.current) {
      switchDirRef.current = "next";
    } else {
      switchDirRef.current = "next";
    }
    prevTrackIdRef.current = currentId;
  }
  prevUpNextIdRef.current = upNextTrack?.id ?? null;
  const switchDirection = switchDirRef.current;

  useEffect(() => {
    setLiked(Boolean(current?.favorite));
    wheelOffsetRef.current = 0;
    snapNextRef.current = true;
    lineRefs.current = [];
    if (!current || !current.lrc) {
      setLyrics([]);
    } else {
      setLyrics(parseLyrics(current.lrc));
    }
  }, [current]);

  useEffect(() => {
    if (open) {
      setHidden(false);
      snapNextRef.current = true;
      return;
    }
    const timer = window.setTimeout(() => setHidden(true), 240);
    return () => window.clearTimeout(timer);
  }, [open]);

  useLayoutEffect(() => {
    const el = lyricsStageRef.current;
    if (!el) return;
    setStageHeight(el.clientHeight);
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setStageHeight(entry.contentRect.height);
      }
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [currentId, open]);

  // Single rAF damped spring physics loop driving lyricsTrackRef directly on GPU (only when open)
  useEffect(() => {
    if (!open) return;
    let rafId = 0;
    const step = () => {
      const trackEl = lyricsTrackRef.current;
      if (trackEl) {
        const goal = targetYRef.current + wheelOffsetRef.current;
        const diff = goal - currentYRef.current;
        if (Math.abs(diff) > 0.05) {
          currentYRef.current += diff * 0.13;
          trackEl.style.transform = `translate3d(0, ${currentYRef.current.toFixed(2)}px, 0)`;
        } else if (diff !== 0) {
          currentYRef.current = goal;
          trackEl.style.transform = `translate3d(0, ${goal.toFixed(2)}px, 0)`;
        }
      }
      rafId = window.requestAnimationFrame(step);
    };
    rafId = window.requestAnimationFrame(step);
    return () => window.cancelAnimationFrame(rafId);
  }, [open]);

  useEffect(() => {
    if (!open || queueOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onBack();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, queueOpen, onBack]);

  useEffect(() => {
    return () => {
      if (wheelTimerRef.current !== null) {
        window.clearTimeout(wheelTimerRef.current);
      }
    };
  }, []);

  const activeIndex = lyrics.findIndex((line, i) => {
    if (line.time < 0) return false;
    const next = lyrics[i + 1];
    const nextTime = next && next.time >= 0 ? next.time : Infinity;
    return positionMs >= line.time && positionMs < nextTime;
  });

  useLayoutEffect(() => {
    const viewportHeight = lyricsStageRef.current?.clientHeight || stageHeight;
    const anchorY = viewportHeight * 0.38;
    let nextTarget = 0;
    if (lyrics.length === 0) {
      nextTarget = 0;
    } else if (activeIndex >= 0) {
      const lineEl = lineRefs.current[activeIndex];
      if (lineEl && viewportHeight > 0) {
        const lineCenter = lineEl.offsetTop + lineEl.offsetHeight / 2;
        nextTarget = Math.round(anchorY - lineCenter);
      }
    } else if (viewportHeight > 0) {
      nextTarget = Math.round(anchorY - 32);
    }
    targetYRef.current = nextTarget;
    if (snapNextRef.current) {
      snapNextRef.current = false;
      currentYRef.current = nextTarget;
      if (lyricsTrackRef.current) {
        lyricsTrackRef.current.style.transform = `translate3d(0, ${nextTarget.toFixed(2)}px, 0)`;
      }
    }
  }, [activeIndex, lyrics, stageHeight]);

  const handleWheel = useCallback(
    (e: React.WheelEvent<HTMLDivElement>) => {
      if (lyrics.length === 0) return;
      const trackHeight = lyricsTrackRef.current?.offsetHeight ?? 0;
      const minTranslate = Math.min(0, stageHeight * 0.62 - trackHeight);
      const maxTranslate = stageHeight * 0.38;
      const nextTotal = targetYRef.current + wheelOffsetRef.current - e.deltaY;
      const clampedTotal = Math.max(minTranslate, Math.min(maxTranslate, nextTotal));
      wheelOffsetRef.current = clampedTotal - targetYRef.current;

      if (wheelTimerRef.current !== null) {
        window.clearTimeout(wheelTimerRef.current);
      }
      wheelTimerRef.current = window.setTimeout(() => {
        wheelOffsetRef.current = 0;
      }, 2500);
    },
    [lyrics.length, stageHeight],
  );

  if (!current) return null;

  const progress = effectiveDurationMs > 0 ? Math.min(1, Math.max(0, positionMs / effectiveDurationMs)) : 0;
  const remaining = Math.max(0, effectiveDurationMs - positionMs);

  const [primaryGlow, secondaryGlow] = AMBIENT_PALETTES[current.art] ?? AMBIENT_PALETTES.sunset;
  const trackAnimClass = switchDirection === "prev" ? "animate-track-prev" : "animate-track-next";

  return (
    <div
      aria-hidden={!open}
      className={cx(
        "fixed inset-0 z-50 flex h-screen w-screen flex-col overflow-hidden",
        !open && "pointer-events-none",
        !open && hidden && "invisible",
      )}
      style={{
        background: "#0F091A",
        opacity: open ? 1 : 0,
        transform: open
          ? "translate3d(0, 0, 0) scale(1)"
          : hidden
            ? "translate3d(0, 28px, 0) scale(0.985)"
            : "translate3d(0, 20px, 0) scale(0.985)",
        transition: open
          ? "transform 320ms cubic-bezier(0.22, 1, 0.36, 1), opacity 260ms ease"
          : "transform 240ms cubic-bezier(0.22, 1, 0.36, 1), opacity 240ms ease",
        willChange: "transform, opacity",
        contain: "layout paint",
        backfaceVisibility: "hidden",
        WebkitFontSmoothing: "antialiased",
      }}
    >
      {showDynamicMesh && (
        <>
          <div
            className="pointer-events-none absolute -top-80 -left-40 h-[620px] w-[620px] rounded-full"
            style={{
              background: `radial-gradient(circle, ${primaryGlow} 0%, transparent 70%)`,
              transition: "background 600ms ease",
            }}
          />
          <div
            className="pointer-events-none absolute top-40 right-20 h-[640px] w-[640px] rounded-full"
            style={{
              background: `radial-gradient(circle, ${secondaryGlow} 0%, transparent 70%)`,
              transition: "background 600ms ease",
            }}
          />
          <div
            className="pointer-events-none absolute top-120 left-1/2 h-[520px] w-[520px] -translate-x-1/2 rounded-full"
            style={{
              background: `radial-gradient(circle, ${primaryGlow} 0%, transparent 70%)`,
              transition: "background 600ms ease",
            }}
          />
        </>
      )}

      {/* Full-Window Floating Top Bar */}
      <header
        data-tauri-drag-region
        className="relative z-10 flex h-14 shrink-0 select-none items-center justify-between px-8"
      >
        <button
          type="button"
          onClick={onBack}
          className="flex h-8 items-center gap-1.5 rounded-full border border-line bg-white/[0.07] pl-2.5 pr-3.5 text-body font-medium text-ink-soft transition-colors hover:bg-white/[0.12]"
        >
          <ChevronLeft size={14} strokeWidth={1.75} />
          <span>Library</span>
        </button>

        <div className="flex items-center gap-2.5">
          <button
            type="button"
            onClick={onToggleLyrics}
            className={cx(
              "flex h-8 items-center gap-1.5 rounded-full border px-3.5 text-body font-semibold transition-colors",
              lyricsActive
                ? "border-accent/50 bg-accent/20 text-accent-bright"
                : "border-line bg-white/[0.07] text-ink-soft hover:bg-white/[0.12]",
            )}
          >
            <Mic size={13} strokeWidth={1.75} />
            <span>Lyrics</span>
          </button>

          <button
            type="button"
            onClick={onToggleQueue}
            className={cx(
              "flex h-8 items-center gap-1.5 rounded-full border px-3.5 text-body font-medium transition-colors",
              queueOpen
                ? "border-accent/50 bg-accent/20 text-accent-bright"
                : "border-line bg-white/[0.07] text-ink-soft hover:bg-white/[0.12]",
            )}
          >
            <ListMusic size={13} strokeWidth={1.75} />
            <span>Up Next</span>
          </button>

          <div className="pl-2">
            <WindowControls />
          </div>
        </div>
      </header>

      {/* Immersive Lyrics Stage: Strict 12-col Grid Isolating Stationary Left Column */}
      <div className="relative z-10 grid min-h-0 w-full flex-1 grid-cols-12 overflow-hidden px-10">
        {/* Left: 100% Stationary Hero Artwork & Player Controls */}
        <div
          className="col-span-5 flex h-full select-none flex-col items-center justify-center pr-6"
          style={{ contain: "layout paint" }}
        >
          <div className="flex w-[340px] flex-col items-center gap-5 xl:w-[380px]">
          <div
            key={`cover-${current.id}`}
            className={cx(
              "relative h-[340px] w-[340px] shrink-0 overflow-hidden rounded-[20px] border border-line shadow-hero xl:h-[380px] xl:w-[380px]",
              trackAnimClass,
            )}
            style={{ background: "#121528" }}
          >
            <AlbumArt
              variant={current.art}
              coverFile={current.coverFile ?? null}
              album={current.album}
              size="large"
              className="h-full w-full"
            />
          </div>

          <div className="flex w-full flex-col gap-3.5">
            {/* Title, Artist — Album, and Heart */}
            <div
              key={`meta-${current.id}`}
              className={cx("flex items-center justify-between gap-3", trackAnimClass)}
            >
              <div className="min-w-0 flex-1 text-left">
                <p className="truncate text-xl font-bold text-ink">{current.title}</p>
                <p className="mt-0.5 truncate text-sm text-ink-dim">
                  {current.artist} — {current.album}
                </p>
              </div>
              <button
                type="button"
                aria-label={liked ? "Unlike track" : "Like track"}
                onClick={() => setLiked((v) => !v)}
                className={cx(
                  "grid h-8 w-8 shrink-0 place-items-center rounded-full border border-line bg-white/[0.06] transition-colors hover:bg-white/[0.12]",
                  liked ? "text-accent-bright" : "text-ink-dim",
                )}
              >
                <Heart size={14} strokeWidth={1.75} fill={liked ? "currentColor" : "none"} />
              </button>
            </div>

            {/* Seek Bar + Elapsed / Format Pill / Remaining */}
            <div className="flex flex-col gap-2">
              <div className="group relative flex h-4 w-full items-center">
                <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/15 transition-[height] duration-150 group-hover:h-2.5">
                  <div
                    className="h-full rounded-full bg-white"
                    style={{ width: `${progress * 100}%` }}
                  />
                </div>
                <input
                  type="range"
                  min={0}
                  max={Math.max(effectiveDurationMs, 0)}
                  value={Math.min(positionMs, effectiveDurationMs || 0)}
                  aria-label="Seek"
                  disabled={effectiveDurationMs <= 0}
                  onChange={(e) => onSeek(Number(e.target.value))}
                  className="clean-pill-slider absolute inset-0 h-full w-full cursor-pointer opacity-0 disabled:cursor-default"
                />
              </div>
              <div className="flex items-center justify-between text-time text-ink-faint">
                <span>{formatDuration(positionMs)}</span>
                <span className="rounded-full border border-line bg-white/[0.06] px-2.5 py-0.5 text-tiny font-medium text-ink-soft">
                  {formatFormatPill(current.codec)}
                </span>
                <span>-{formatDuration(remaining)}</span>
              </div>
            </div>

            {/* Transport Controls: Shuffle, Prev, Solid White Play/Pause, Next, Repeat */}
            <div className="flex items-center justify-center gap-5 pt-1">
              <button
                type="button"
                aria-label="Shuffle"
                aria-pressed={shuffle}
                onClick={onToggleShuffle}
                className={cx(
                  "grid h-8 w-8 place-items-center rounded-full transition-colors hover:bg-white/[0.07]",
                  shuffle ? "text-accent-bright" : "text-ink-dim",
                )}
              >
                <Shuffle size={15} strokeWidth={1.75} />
              </button>
              <button
                type="button"
                aria-label="Previous"
                onClick={() => {
                  pendingDirRef.current = "prev";
                  onPrev();
                }}
                className="grid h-9 w-9 place-items-center rounded-full text-ink-soft transition-colors hover:bg-white/[0.07] hover:text-ink"
              >
                <SkipBack size={18} fill="currentColor" strokeWidth={0} />
              </button>
              <button
                type="button"
                aria-label={effectivePlaying ? "Pause" : "Play"}
                onClick={onTogglePlay}
                className="grid h-12 w-12 place-items-center rounded-full bg-white text-black shadow-card transition-transform duration-150 hover:scale-105"
              >
                {effectivePlaying ? (
                  <Pause size={18} fill="currentColor" strokeWidth={0} />
                ) : (
                  <Play size={18} fill="currentColor" strokeWidth={0} className="translate-x-[1px]" />
                )}
              </button>
              <button
                type="button"
                aria-label="Next"
                onClick={() => {
                  pendingDirRef.current = "next";
                  onNext();
                }}
                className="grid h-9 w-9 place-items-center rounded-full text-ink-soft transition-colors hover:bg-white/[0.07] hover:text-ink"
              >
                <SkipForward size={18} fill="currentColor" strokeWidth={0} />
              </button>
              <button
                type="button"
                aria-label={repeat === "one" ? "Repeat one" : repeat === "all" ? "Repeat all" : "Repeat off"}
                aria-pressed={repeat !== "off"}
                onClick={onCycleRepeat}
                className={cx(
                  "relative grid h-8 w-8 place-items-center rounded-full transition-colors hover:bg-white/[0.07]",
                  repeat !== "off" ? "text-accent-bright" : "text-ink-dim",
                )}
              >
                <Repeat2 size={15} strokeWidth={1.75} />
                {repeat === "one" ? (
                  <span className="absolute right-1 top-1 text-[8px] font-bold leading-none text-accent-bright">
                    1
                  </span>
                ) : null}
              </button>
            </div>

            {/* Volume Slider */}
            <div className="flex items-center gap-2.5 pt-1">
              <Volume1 size={14} strokeWidth={1.75} className="shrink-0 text-ink-dim" />
              <div className="group relative flex h-4 flex-1 items-center">
                <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/15 transition-[height] duration-150 group-hover:h-2.5">
                  <div
                    className="h-full rounded-full bg-white"
                    style={{ width: `${Math.round(volume * 100)}%` }}
                  />
                </div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={Math.round(volume * 100)}
                  aria-label="Volume"
                  onChange={(e) => onVolumeChange(Number(e.target.value) / 100)}
                  className="clean-pill-slider absolute inset-0 h-full w-full cursor-pointer opacity-0"
                />
              </div>
              <Volume2 size={14} strokeWidth={1.75} className="shrink-0 text-ink-dim" />
            </div>
          </div>
          </div>
        </div>

        {/* Right: Left-Aligned GPU-Accelerated Lyrics Canvas */}
        <div className="relative col-span-7 h-full min-h-0 overflow-hidden pl-6">
          <div
            ref={lyricsStageRef}
            onWheel={handleWheel}
            className="relative h-full w-full max-w-[780px] overflow-hidden"
            style={{
              contain: "strict",
              maskImage: "linear-gradient(to bottom, transparent 0%, black 14%, black 84%, transparent 100%)",
              WebkitMaskImage:
                "linear-gradient(to bottom, transparent 0%, black 14%, black 84%, transparent 100%)",
            }}
          >
            {lyrics.length === 0 ? (
              <div className="flex h-full flex-col items-start justify-center text-left text-ink-faint">
                <Mic className="mb-3 h-12 w-12 text-ink-dim/30" />
                <p className="text-section text-ink-dim">No lyrics available</p>
                <p className="mt-1 text-body text-ink-faint">
                  No embedded USLT/LYRICS tags or sidecar .lrc file found for this track.
                </p>
              </div>
            ) : (
              <div
                key={`stage-${current.id}`}
                ref={lyricsTrackRef}
                className="relative py-8 pr-12"
                style={{
                  transform: `translate3d(0, ${currentYRef.current.toFixed(2)}px, 0)`,
                  willChange: "transform",
                }}
              >
                <div className="animate-lyrics-stage-in flex flex-col gap-6">
                  {lyrics.map((line, i) => {
                    const isActive = i === activeIndex;
                    const dist = activeIndex >= 0 ? Math.abs(i - activeIndex) : 99;
                    const scale = isActive ? 1.08 : dist === 1 ? 1.0 : 0.96;
                    const opacity = isActive ? 1.0 : dist === 1 ? 0.58 : dist === 2 ? 0.32 : 0.16;
                    const delayMs =
                      activeIndex >= 0 ? Math.max(0, Math.min((i - activeIndex) * 32, 160)) : 0;
                    return (
                      <div
                        key={i}
                        ref={(el) => {
                          lineRefs.current[i] = el;
                        }}
                        onClick={line.time >= 0 ? () => onSeek(line.time) : undefined}
                        className={cx(
                          "my-2 w-[88%] max-w-[88%] select-none whitespace-normal break-words py-3 text-left text-3xl font-bold leading-snug tracking-tight text-white xl:text-4xl",
                          line.time >= 0 && "cursor-pointer",
                        )}
                        style={{
                          transform: `scale(${scale})`,
                          transformOrigin: "left center",
                          backfaceVisibility: "hidden",
                          WebkitFontSmoothing: "antialiased",
                          opacity,
                          transition:
                            "transform 480ms cubic-bezier(0.22, 1, 0.36, 1), opacity 480ms cubic-bezier(0.22, 1, 0.36, 1)",
                          transitionDelay: `${delayMs}ms`,
                          willChange: "transform, opacity",
                        }}
                      >
                        {line.text}
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Clean Bottom Status Bar */}
      <footer className="relative z-10 flex h-11 shrink-0 items-center justify-between border-t border-line px-8">
        <span className="truncate text-meta font-medium text-[#9E96B0]">
          {formatAudioSpecs(current, effectiveDurationMs)}
        </span>

        <button
          key={upNextTrack?.id ?? "empty"}
          type="button"
          onClick={onToggleQueue}
          className="animate-upnext-in flex max-w-[440px] items-center gap-1.5 truncate rounded-full border border-line bg-white/[0.06] px-3.5 py-1 text-meta text-ink-soft transition-colors hover:bg-white/[0.1]"
        >
          <span className="shrink-0 font-semibold text-ink-dim">Up Next:</span>
          {upNextTrack ? (
            <span className="truncate">
              {upNextTrack.title} — {upNextTrack.artist} · {upNextTrack.duration}
            </span>
          ) : (
            <span className="text-ink-faint">Queue empty</span>
          )}
        </button>
      </footer>
    </div>
  );
}
