import {
  ListMusic,
  MessageSquare,
  Pause,
  Play,
  Repeat2,
  Shuffle,
  Volume2,
} from "lucide-react";
import type { CSSProperties, ReactNode } from "react";
import type { Track } from "../types";
import { AlbumArt } from "./AlbumArt";
import { Equalizer } from "./Equalizer";
import { WindowControls } from "./WindowControls";
import { cx } from "../lib/cx";
import { formatDuration } from "../lib/library";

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
  positionMs,
  durationMs,
  onSeek,
  volume,
  onVolumeChange,
  queueOpen,
  onToggleQueue,
  shuffle,
  onToggleShuffle,
  repeat,
  onCycleRepeat,
}: {
  current: Track | null;
  playing: boolean;
  onTogglePlay: () => void;
  onPrev: () => void;
  onNext: () => void;
  positionMs: number;
  durationMs: number;
  onSeek: (ms: number) => void;
  volume: number;
  onVolumeChange: (volume: number) => void;
  queueOpen: boolean;
  onToggleQueue: () => void;
  shuffle: boolean;
  onToggleShuffle: () => void;
  repeat: RepeatMode;
  onCycleRepeat: () => void;
}) {
  const progress = durationMs > 0 ? Math.min(1, positionMs / durationMs) : 0;
  const remaining = Math.max(0, durationMs - positionMs);

  return (
    <header
      data-tauri-drag-region
      className="relative z-20 flex h-16 shrink-0 select-none items-center justify-between gap-4 border-b border-line bg-bar/80 px-6 py-2 backdrop-blur-[24px]"
    >
      <div className="flex shrink-0 items-center gap-2">
        <IconButton
          label="Shuffle"
          active={shuffle}
          onClick={onToggleShuffle}
        >
          <Shuffle
            size={12}
            strokeWidth={1.5}
            className={shuffle ? "text-accent-bright" : "text-ink-dim"}
          />
        </IconButton>
        <IconButton label="Previous" size="md" onClick={onPrev}>
          <Play
            size={12}
            fill="currentColor"
            strokeWidth={0}
            className="rotate-180 text-ink-muted"
          />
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
          <Play
            size={12}
            fill="currentColor"
            strokeWidth={0}
            className="text-ink-muted"
          />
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
              <span className="absolute -right-1 -top-1 text-[8px] font-bold leading-none text-accent-bright">1</span>
            ) : null}
          </span>
        </IconButton>
      </div>

      <div className="flex h-12 min-w-0 w-[480px] shrink items-center gap-3 rounded-lg border border-line-strong bg-white/[0.059] py-1 pl-2 pr-3 backdrop-blur-[20px]">
        {current ? (
          <AlbumArt variant={current.art} coverDataUrl={current.coverDataUrl} className="h-9 w-9 shrink-0 rounded" />
        ) : (
          <div className="h-9 w-9 shrink-0 rounded bg-white/[0.06]" />
        )}
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <div className="flex h-4 min-w-0 items-center gap-2">
            <span className="truncate text-body-strong text-ink">
              {current?.title ?? "No track selected"}
            </span>
            {current ? <Equalizer className="shrink-0" animated={playing} /> : null}
            <span className="hidden min-w-0 truncate text-meta text-ink-dim xl:inline">
              {current ? `${current.artist} — ${current.album}` : "Import local files to start listening"}
            </span>
            {current ? (
              <span className="ml-auto hidden h-3.5 shrink-0 items-center rounded bg-badge px-1 text-[12px] font-medium leading-[14px] text-codec xl:flex">
                {current.codec}
              </span>
            ) : null}
          </div>
          <div className="flex h-3.5 items-center gap-2">
            <span className="w-8 text-time text-ink-faint">{formatDuration(positionMs)}</span>
            <input
              type="range"
              min={0}
              max={Math.max(durationMs, 0)}
              value={Math.min(positionMs, durationMs || 0)}
              aria-label="Seek"
              disabled={!current || durationMs <= 0}
              onChange={(event) => onSeek(Number(event.target.value))}
              className="h-1 flex-1 cursor-pointer appearance-none rounded-full bg-track accent-accent-progress disabled:cursor-default disabled:opacity-50"
              style={{
                background: `linear-gradient(to right, #fa2d48 0 ${progress * 100}%, #3a3a3e ${progress * 100}% 100%)`,
              }}
            />
            <span className="w-10 text-right text-time text-ink-faint">-{formatDuration(remaining)}</span>
          </div>
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-3">
        <div className="hidden items-center gap-2 xl:flex">
          <Volume2 size={13} strokeWidth={1.5} className="text-ink-dim" />
          <input
            type="range"
            min={0}
            max={100}
            value={Math.round(volume * 100)}
            aria-label="Volume"
            onChange={(event) => onVolumeChange(Number(event.target.value) / 100)}
            className="volume-range"
            style={{ "--volume": `${Math.round(volume * 100)}%` } as CSSProperties}
          />
        </div>

        <button
          type="button"
          aria-label="Lyrics (not available)"
          title="Lyrics not available in local-only mode"
          disabled
          className="grid h-8 w-8 place-items-center rounded-lg opacity-40 cursor-default"
        >
          <MessageSquare
            size={12}
            strokeWidth={1.5}
            fill="#D9D9D9"
            className="text-[#A1A1AA]"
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
            queueOpen
              ? "border-line-bright bg-raised"
              : "border-line bg-raised hover:bg-[#3b3b40]",
          )}
        >
          <ListMusic
            size={12}
            strokeWidth={1.5}
            className="text-accent-icon"
          />
        </button>

        <WindowControls />
      </div>
    </header>
  );
}
