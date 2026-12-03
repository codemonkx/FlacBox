import { useState } from "react";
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
  volume,
  onVolumeChange,
  queueOpen,
  onToggleQueue,
}: {
  current: Track;
  playing: boolean;
  onTogglePlay: () => void;
  volume: number;
  onVolumeChange: (volume: number) => void;
  queueOpen: boolean;
  onToggleQueue: () => void;
}) {
  const [shuffle, setShuffle] = useState(true);
  const [repeat, setRepeat] = useState(true);

  return (
    <header
      data-tauri-drag-region
      className="relative z-20 flex h-16 shrink-0 select-none items-center justify-between gap-4 border-b border-line bg-bar/80 px-6 py-2 backdrop-blur-[24px]"
    >
      <div className="flex shrink-0 items-center gap-2">
        <IconButton
          label="Shuffle"
          active={shuffle}
          onClick={() => setShuffle((value) => !value)}
        >
          <Shuffle
            size={12}
            strokeWidth={1.5}
            className={shuffle ? "text-accent-bright" : "text-ink-dim"}
          />
        </IconButton>
        <IconButton label="Previous" size="md">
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
        <IconButton label="Next" size="md">
          <Play
            size={12}
            fill="currentColor"
            strokeWidth={0}
            className="text-ink-muted"
          />
        </IconButton>
        <IconButton
          label="Repeat"
          active={repeat}
          onClick={() => setRepeat((value) => !value)}
        >
          <Repeat2
            size={12}
            strokeWidth={1.5}
            className={repeat ? "text-accent-bright" : "text-ink-dim"}
          />
        </IconButton>
      </div>

      <div className="flex h-12 min-w-0 w-[480px] shrink items-center gap-3 rounded-lg border border-line-strong bg-white/[0.059] py-1 pl-2 pr-3 backdrop-blur-[20px]">
        <AlbumArt variant={current.art} className="h-9 w-9 shrink-0 rounded" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <div className="flex h-4 min-w-0 items-center gap-2">
            <span className="truncate text-body-strong text-ink">
              {current.title}
            </span>
            <Equalizer className="shrink-0" animated={playing} />
            <span className="hidden min-w-0 truncate text-meta text-ink-dim xl:inline">
              {current.artist} — {current.album}
            </span>
            <span className="ml-auto hidden h-3.5 shrink-0 items-center rounded bg-badge px-1 text-[12px] font-medium leading-[14px] text-codec xl:flex">
              {current.codec}
            </span>
          </div>
          <div className="flex h-3.5 items-center gap-2">
            <span className="text-time text-ink-faint">1:42</span>
            <div className="relative h-1 flex-1 rounded-full bg-track">
              <div className="absolute inset-y-0 left-0 w-[42%] rounded-full bg-accent-progress" />
              <div className="absolute left-[42%] top-1/2 h-2 w-2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white" />
            </div>
            <span className="text-time text-ink-faint">-2:21</span>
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
            value={volume}
            aria-label="Volume"
            onChange={(event) => onVolumeChange(Number(event.target.value))}
            className="volume-range"
            style={{ "--volume": `${volume}%` } as CSSProperties}
          />
        </div>

        <button
          type="button"
          aria-label="Lyrics"
          title="Lyrics"
          className="grid h-8 w-8 place-items-center rounded-lg transition-colors hover:bg-white/[0.06]"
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
