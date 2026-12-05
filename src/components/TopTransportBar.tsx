import { ListMusic, MessageSquare, Pause, Play, Repeat2, Shuffle, SkipBack, SkipForward, Volume2 } from "lucide-react";
import { useEffect, type ReactNode } from "react";
import type { AudioSnapshot, Track } from "../types";
import { AlbumArt } from "./AlbumArt";
import { Equalizer } from "./Equalizer";
import { WindowControls } from "./WindowControls";
import { cx } from "../lib/cx";
import { formatCodecBadge, formatDuration } from "../lib/library";
import { audioSnapshot } from "../lib/audio";
import { usePlaybackProgress } from "../lib/playbackProgress";
import { isTauri } from "../lib/window";

type RepeatMode = "off" | "all" | "one";

function IconButton({
  label,
  children,
  active,
  onClick,
  size = "sm",
}: {
  label: string;
  children: ReactNode;
  active?: boolean;
  onClick?: () => void;
  size?: "sm" | "md";
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      aria-pressed={active}
      onClick={onClick}
      className={cx(
        "grid place-items-center rounded-lg transition-colors hover:bg-white/[0.06]",
        size === "md" ? "h-8 w-8" : "h-7 w-7",
      )}
    >
      {children}
    </button>
  );
}

export function TopTransportBar({
  current,
  playing,
  onTogglePlay,
  onPrev,
  onNext,
  durationMs,
  onSeek,
  volume,
  onVolumeChange,
  queueOpen,
  onToggleQueue,
  lyricsActive,
  onToggleLyrics,
  shuffle,
  onToggleShuffle,
  repeat,
  onCycleRepeat,
  onSnapshot,
  onTrackEnded,
}: {
  current: Track | null;
  playing: boolean;
  onTogglePlay: () => void;
  onPrev: () => void;
  onNext: () => void;
  durationMs: number;
  onSeek: (ms: number) => void;
  volume: number;
  onVolumeChange: (volume: number) => void;
  queueOpen: boolean;
  onToggleQueue: () => void;
  lyricsActive: boolean;
  onToggleLyrics: () => void;
  shuffle: boolean;
  onToggleShuffle: () => void;
  repeat: RepeatMode;
  onCycleRepeat: () => void;
  onSnapshot: (snap: AudioSnapshot | null) => void;
  onTrackEnded: (snap: AudioSnapshot) => void;
}) {
  const { positionMs, durationMs: liveDurationMs, playing: livePlaying } = usePlaybackProgress();
  const effectiveDurationMs = liveDurationMs || durationMs;
  const effectivePlaying = livePlaying || playing;

  // Poll the audio engine whenever a track is active so async open() transitions
  // from playing:false -> playing:true and live positionMs always sync to UI.
  useEffect(() => {
    if (!isTauri || !current) return;
    let cancelled = false;
    const poll = async () => {
      try {
        const snap = await audioSnapshot();
        if (cancelled) return;
        onSnapshot(snap);
        if (snap.ended && snap.path) {
          onTrackEnded(snap);
        }
      } catch {
        // ignore polling errors
      }
    };
    const id = window.setInterval(() => {
      void poll();
    }, 500);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [current, onSnapshot, onTrackEnded]);

  const progress = effectiveDurationMs > 0 ? Math.min(1, positionMs / effectiveDurationMs) : 0;
  const remaining = Math.max(0, effectiveDurationMs - positionMs);

  return (
    <header
      data-tauri-drag-region
      className="relative z-20 flex h-16 shrink-0 select-none items-center justify-between gap-4 border-b border-line bg-bar px-6 py-2"
    >
      <div className="flex shrink-0 items-center gap-2">
        <IconButton label="Shuffle" active={shuffle} onClick={onToggleShuffle}>
          <Shuffle
            size={12}
            strokeWidth={1.5}
            className={shuffle ? "text-accent-bright" : "text-ink-dim"}
          />
        </IconButton>
        <IconButton label="Previous" size="md" onClick={onPrev}>
          <SkipBack size={13} fill="currentColor" strokeWidth={0} className="text-ink-muted" />
        </IconButton>
        <button
          type="button"
          aria-label={playing ? "Pause" : "Play"}
          title={playing ? "Pause" : "Play"}
          onClick={onTogglePlay}
          className="grid h-9 w-9 place-items-center rounded-full transition-colors hover:bg-white/[0.06]"
        >
          {playing ? (
            <Pause size={14} fill="currentColor" strokeWidth={0} className="text-white" />
          ) : (
            <Play size={13} fill="currentColor" strokeWidth={0} className="text-white" />
          )}
        </button>
        <IconButton label="Next" size="md" onClick={onNext}>
          <SkipForward size={13} fill="currentColor" strokeWidth={0} className="text-ink-muted" />
        </IconButton>
        <IconButton
          label={repeat === "one" ? "Repeat one" : repeat === "all" ? "Repeat all" : "Repeat off"}
          active={repeat !== "off"}
          onClick={onCycleRepeat}
        >
          <span className="relative grid place-items-center">
            <Repeat2
              size={12}
              strokeWidth={1.5}
              className={repeat !== "off" ? "text-accent-bright" : "text-ink-dim"}
            />
            {repeat === "one" ? (
              <span className="absolute -right-1 -top-1 text-[8px] font-bold leading-none text-accent-bright">
                1
              </span>
            ) : null}
          </span>
        </IconButton>
      </div>

      <div className="flex h-12 min-w-0 w-[480px] shrink items-center gap-3 rounded-lg border border-line-strong bg-[#2b2b2f]/95 py-1 pl-2 pr-3">
        {current ? (
          <AlbumArt
            variant={current.art}
            coverFile={current.coverFile ?? null}
            album={current.album}
            className="h-9 w-9 shrink-0 rounded"
          />
        ) : (
          <div className="h-9 w-9 shrink-0 rounded bg-white/[0.06]" />
        )}
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <div className="flex h-4 min-w-0 items-center gap-2">
            <span className="truncate text-body-strong text-ink">
              {current?.title ?? "No track selected"}
            </span>
            {current ? <Equalizer className="shrink-0" animated={effectivePlaying} /> : null}
            <span className="hidden min-w-0 truncate text-meta text-ink-dim xl:inline">
              {current
                ? `${current.artist} — ${current.album}`
                : "Import local files to start listening"}
            </span>
            {current ? (
              <span className="ml-auto hidden h-3.5 shrink-0 items-center rounded bg-badge px-1 text-[12px] font-medium leading-[14px] text-codec xl:flex">
                {formatCodecBadge(current.codec)}
              </span>
            ) : null}
          </div>
          <div className="flex h-3.5 items-center gap-2">
            <span className="w-8 text-time text-ink-faint">{formatDuration(positionMs)}</span>
            <div className="group relative flex h-3.5 flex-1 items-center">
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
                disabled={!current || effectiveDurationMs <= 0}
                onChange={(event) => onSeek(Number(event.target.value))}
                className="clean-pill-slider absolute inset-0 h-full w-full cursor-pointer opacity-0 disabled:cursor-default"
              />
            </div>
            <span className="w-10 text-right text-time text-ink-faint">
              -{formatDuration(remaining)}
            </span>
          </div>
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-3">
        <div className="hidden items-center gap-2 xl:flex">
          <Volume2 size={13} strokeWidth={1.5} className="text-ink-dim" />
          <div className="group relative flex h-4 w-20 items-center">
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
              onChange={(event) => onVolumeChange(Number(event.target.value) / 100)}
              className="clean-pill-slider absolute inset-0 h-full w-full cursor-pointer opacity-0"
            />
          </div>
        </div>

        <button
          type="button"
          aria-label="Lyrics"
          title="Lyrics"
          aria-pressed={lyricsActive}
          onClick={onToggleLyrics}
          className={cx(
            "grid h-8 w-8 place-items-center rounded-lg border transition-colors",
            lyricsActive
              ? "border-accent/50 bg-accent/20 text-accent-bright"
              : "border-transparent hover:bg-white/[0.06]",
          )}
        >
          <MessageSquare
            size={12}
            strokeWidth={1.5}
            className={lyricsActive ? "text-accent-bright" : "text-[#A1A1AA]"}
          />
        </button>

        <button
          type="button"
          aria-label="Up next"
          title="Up next"
          aria-expanded={queueOpen}
          onClick={onToggleQueue}
          className={cx(
            "grid h-8 w-8 place-items-center rounded-lg border transition-colors",
            queueOpen ? "border-line-bright bg-raised" : "border-line bg-raised hover:bg-[#3b3b40]",
          )}
        >
          <ListMusic size={12} strokeWidth={1.5} className="text-accent-icon" />
        </button>

        <WindowControls />
      </div>
    </header>
  );
}
