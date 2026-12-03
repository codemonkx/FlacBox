import { useEffect, useRef, useState } from "react";
import {
  ChevronLeft,
  ListMusic,
  Mic,
  Minus,
  Plus,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from "lucide-react";
import { cx } from "../lib/cx";
import { AlbumArt } from "../components/AlbumArt";
import { Equalizer } from "../components/Equalizer";
import type { Track } from "../types";

interface LyricsViewProps {
  current: Track | null;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  onBack: () => void;
  onTogglePlay: () => void;
  onPrev: () => void;
  onNext: () => void;
  onVolumeChange: (v: number) => void;
  volume: number;
  onToggleQueue: () => void;
  queueOpen: boolean;
  onToggleLyrics: () => void;
  lyricsActive: boolean;
  showDynamicMesh: boolean;
}

interface LyricLine {
  time: number; // ms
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

function generatePlaceholderLyrics(track: Track): LyricLine[] {
  // Generate fake timed lyrics for demo
  const lines = [
    "Waiting in a car",
    "Waiting for a ride in the dark",
    "The night city grows",
    "Look and see her eyes, they glow",
    "Waiting in a car",
    "Waiting for a ride in the dark",
    "Drinking in the night",
    "Following the neon lights",
  ];
  const duration = track.durationMs || 240000;
  const interval = duration / (lines.length + 1);
  return lines.map((text, i) => ({
    time: Math.round((i + 1) * interval),
    text,
  }));
}

function formatTime(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

export function LyricsView({
  current,
  playing,
  positionMs,
  durationMs,
  onBack,
  onTogglePlay,
  onPrev,
  onNext,
  onVolumeChange,
  volume,
  onToggleQueue,
  queueOpen,
  onToggleLyrics,
  lyricsActive,
  showDynamicMesh,
}: LyricsViewProps) {
  const [lyrics, setLyrics] = useState<LyricLine[]>([]);
  const [syncOffset, setSyncOffset] = useState(0);
  const [localVolume, setLocalVolume] = useState(volume);
  const [showVolume, setShowVolume] = useState(false);
  const lyricsRef = useRef<HTMLDivElement>(null);
  const activeLineRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!current) return;
    // Try to extract LRC from track metadata (would come from tags in real impl)
    const lrc = (current as Track & { lrc?: string }).lrc;
    if (lrc) {
      setLyrics(parseLRC(lrc));
    } else {
      setLyrics(generatePlaceholderLyrics(current));
    }
    setSyncOffset(0);
  }, [current]);

  useEffect(() => {
    setLocalVolume(volume);
  }, [volume]);

  const handleVolumeChange = (v: number) => {
    setLocalVolume(v);
    onVolumeChange(v);
  };

  // Scroll active line into view
  const activeIndex = lyrics.findIndex((line, i) => {
    const nextTime = lyrics[i + 1]?.time ?? Infinity;
    return positionMs + syncOffset >= line.time && positionMs + syncOffset < nextTime;
  });

  useEffect(() => {
    if (activeLineRef.current && lyricsRef.current) {
      const container = lyricsRef.current;
      const active = activeLineRef.current;
      const containerRect = container.getBoundingClientRect();
      const activeRect = active.getBoundingClientRect();
      if (activeRect.top < containerRect.top + 100 || activeRect.bottom > containerRect.bottom - 100) {
        active.scrollIntoView({ behavior: "smooth", block: "center" });
      }
    }
  }, [activeIndex, lyrics]);

  if (!current) return null;

  const adjustedPos = positionMs + syncOffset;
  const progress = durationMs > 0 ? Math.min(1, Math.max(0, adjustedPos / durationMs)) : 0;

  return (
    <div className="h-full w-full flex flex-col" style={{ background: "#0F091A" }}>
      {/* Ambient bloom ellipses - decorative background */}
      {showDynamicMesh && (
        <>
          <div
            className="absolute -top-80 -left-40 h-[620px] w-[620px] rounded-full blur-[200px] pointer-events-none"
            style={{ background: "#FA243C", opacity: 0.15, filter: "blur(200px)" }}
          />
          <div
            className="absolute top-40 right-20 h-[640px] w-[640px] rounded-full blur-[200px] pointer-events-none"
            style={{ background: "#3B28CC", opacity: 0.12, filter: "blur(200px)" }}
          />
          <div
            className="absolute top-120 left-1/2 -translate-x-1/2 h-[520px] w-[520px] rounded-full blur-[200px] pointer-events-none"
            style={{ background: "#EC4899", opacity: 0.1, filter: "blur(200px)" }}
          />
        </>
      )}

      {/* Floating Top Bar */}
      <div className="flex h-8 w-full items-center justify-between px-12 z-10">
        <div className="flex items-center gap-5">
          <button
            onClick={onBack}
            className={cx(
              "flex h-8 w-[83px] items-center justify-center gap-2 rounded-full border border-line bg-white/[0.07] px-4 text-body font-medium text-ink-soft transition-colors hover:bg-white/[0.1]",
            )}
          >
            <ChevronLeft className="h-4 w-4" />
            <span>Library</span>
          </button>
        </div>

        <div className="flex items-center gap-3">
          <button
            onClick={onToggleLyrics}
            className={cx(
              "flex h-8 items-center gap-2 rounded-full border border-line bg-white/[0.07] px-3 text-body font-semibold text-ink-soft transition-colors",
              lyricsActive && "bg-accent/20 border-accent/50 text-accent-bright",
            )}
          >
            <Mic className="h-4 w-4" />
            <span>Lyrics</span>
          </button>

          <button
            onClick={onToggleQueue}
            className={cx(
              "flex h-8 items-center gap-2 rounded-full border border-line bg-white/[0.07] px-3 text-body font-medium text-ink-soft transition-colors",
              queueOpen && "bg-accent/20 border-accent/50 text-accent-bright",
            )}
          >
            <ListMusic className="h-4 w-4" />
            <span>Up Next</span>
          </button>

          {/* Window controls placeholder */}
          <div className="flex h-3 w-[60px] items-center justify-end gap-2" />
        </div>
      </div>

      {/* Immersive Lyrics Stage */}
      <div className="flex-1 flex items-center justify-center gap-[112px] px-12 pb-8">
        {/* Left: Hero Artwork & Player Controls */}
        <div className="flex flex-col items-center gap-6 w-[440px] flex-shrink-0">
          {/* Hero Album Artwork */}
          <div className="relative w-[380px] h-[380px] rounded-[20px] border border-line overflow-hidden" style={{ background: "#121528" }}>
            <AlbumArt
              variant={current.art}
              coverDataUrl={current.coverDataUrl}
              className="w-full h-full object-cover"
            />
            <div className="absolute inset-0 bg-gradient-to-t from-black/60 to-transparent pointer-events-none" />
            {playing && (
              <Equalizer className="absolute bottom-8 left-1/2 -translate-x-1/2 h-12 text-accent-bright" />
            )}
          </div>

          {/* Player Controls Box */}
          <div className="w-[380px] flex flex-col gap-4">
            {/* Track Title & Favorite Row */}
            <div className="flex items-center justify-between gap-4">
              <div className="min-w-0 flex-1">
                <p className="truncate text-title text-ink">{current.title}</p>
                <p className="truncate text-body text-ink-dim">{current.artist}</p>
              </div>
              <button className="p-2 rounded-full text-ink-dim hover:text-accent-bright hover:bg-white/[0.07] transition-colors">
                <svg className="h-6 w-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M4.318 6.318a4.5 4.5 0 000 6.364L12 20.364l7.682-7.682a4.5 4.5 0 00-6.364-6.364L12 7.636l-7.682-7.682a4.5 4.5 0 00-6.364 6.364z" />
                </svg>
              </button>
            </div>

            {/* Scrubber Stack */}
            <div className="flex flex-col gap-2">
              <div className="relative h-2 w-full rounded-full bg-white/[0.07] cursor-pointer">
                <div
                  className="absolute top-0 left-0 h-full rounded-full bg-accent-bright transition-all duration-75"
                  style={{ width: `${progress * 100}%` }}
                />
              </div>
              <div className="flex justify-between text-micro text-ink-faint">
                <span>{formatTime(adjustedPos)}</span>
                <span>{formatTime(durationMs)}</span>
              </div>
            </div>

            {/* Transport Controls Row */}
            <div className="flex items-center justify-center gap-5">
              <button onClick={onPrev} className="p-2 text-ink-dim hover:text-ink transition-colors">
                <SkipBack className="h-6 w-6" />
              </button>
              <button onClick={onTogglePlay} className="p-3 rounded-full bg-accent-bright text-white hover:bg-accent transition-colors">
                {playing ? (
                  <svg className="h-8 w-8" fill="currentColor" viewBox="0 0 24 24">
                    <path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z" />
                  </svg>
                ) : (
                  <svg className="h-8 w-8" fill="currentColor" viewBox="0 0 24 24">
                    <path d="M8 5v14l11-7-11-7z" />
                  </svg>
                )}
              </button>
              <button onClick={onNext} className="p-2 text-ink-dim hover:text-ink transition-colors">
                <SkipForward className="h-6 w-6" />
              </button>
            </div>

            {/* Volume Row */}
            <div className="flex items-center justify-center gap-3">
              <button
                onClick={() => setShowVolume(!showVolume)}
                className={`p-2 text-ink-dim hover:text-ink transition-colors ${localVolume === 0 || showVolume ? "text-accent-bright" : ""}`}
              >
                {localVolume === 0 ? <VolumeX className="h-5 w-5" /> : <Volume2 className="h-5 w-5" />}
              </button>
              {showVolume && (
                <div className="w-40">
                  <input
                    type="range"
                    min="0"
                    max="1"
                    step="0.01"
                    value={localVolume}
                    onChange={(e) => handleVolumeChange(Number(e.target.value))}
                    className="w-full h-2 appearance-none rounded-full bg-white/[0.07] accent-accent-bright cursor-pointer"
                  />
                </div>
              )}
            </div>
          </div>
        </div>

        {/* Right: Lyrics Canvas */}
        <div className="flex-1 flex flex-col items-center gap-5 px-4 py-14" style={{ maxWidth: "790px" }}>
          <div
            ref={lyricsRef}
            className="flex-1 overflow-y-auto scrollbar-slim w-full"
            style={{ scrollBehavior: "smooth" }}
          >
            {lyrics.length === 0 ? (
              <div className="flex flex-col items-center justify-center h-full text-ink-faint">
                <Mic className="h-16 w-16 mb-4 text-ink-dim/30" />
                <p className="text-body">No lyrics available</p>
                <p className="text-meta mt-1">Synced lyrics will appear here when available</p>
              </div>
            ) : (
              lyrics.map((line, i) => (
                <div
                  key={i}
                  ref={i === activeIndex ? activeLineRef : undefined}
                  className={cx(
                    "transition-all duration-300 px-4 text-center select-none",
                    i === activeIndex
                      ? "text-[44px] font-bold text-ink -translate-y-1 scale-[1.02]"
                      : i === activeIndex - 1 || i === activeIndex + 1
                        ? "text-[30px] font-bold text-ink/80"
                        : i === activeIndex - 2 || i === activeIndex + 2
                          ? "text-[28px] font-semibold text-ink/60"
                          : "text-[28px] font-medium text-ink/30",
                  )}
                >
                  {line.text}
                </div>
              ))
            )}
          </div>

          {/* LRC Sync Offset Pill */}
          <div className="flex items-center gap-2 rounded-full border border-line bg-white/[0.07] px-3 py-1">
            <Minus
              onClick={() => setSyncOffset((o) => o - 500)}
              className="p-1 text-ink-dim hover:text-ink transition-colors"
            />
            <span className="text-body font-medium text-ink-dim w-[157px] text-center">
              Sync: {syncOffset < 0 ? "-" : "+"}{formatTime(Math.abs(syncOffset))}
            </span>
            <Plus
              onClick={() => setSyncOffset((o) => o + 500)}
              className="p-1 text-ink-dim hover:text-ink transition-colors"
            />
          </div>
        </div>
      </div>

      {/* Floating Bottom Bar */}
      <div className="flex h-7 items-center justify-between px-12 pb-4 border-t border-line z-10">
        <span className="text-meta font-medium text-[#9E96B0]">
          {current.codec.split(" ")[0]} · {Math.round((current as Track & { bitrate?: number }).bitrate || 0) / 1000 || "?"} kbps · {" "}
          {lyrics.length > 0 ? "Synced Lyrics" : "No Lyrics"}
        </span>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2 rounded-full border border-line bg-white/[0.07] px-3">
            <Minus
              onClick={() => setSyncOffset((o) => o - 500)}
              className="p-1 text-ink-dim hover:text-ink transition-colors"
            />
            <span className="text-body font-medium text-ink-dim w-[157px] text-center">
              Sync: {syncOffset < 0 ? "-" : "+"}{formatTime(Math.abs(syncOffset))}
            </span>
            <Plus
              onClick={() => setSyncOffset((o) => o + 500)}
              className="p-1 text-ink-dim hover:text-ink transition-colors"
            />
          </div>

          <button
            onClick={onToggleQueue}
            className={cx(
              "flex h-7 items-center gap-2 rounded-full border border-line bg-white/[0.07] px-3 text-body font-medium text-ink-soft transition-colors",
              queueOpen && "bg-accent/20 border-accent/50 text-accent-bright",
            )}
          >
            <ListMusic className="h-4 w-4" />
            <span>Up Next</span>
          </button>
        </div>
      </div>
    </div>
  );
}
