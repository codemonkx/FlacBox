import { memo, useEffect, useMemo, useState } from "react";
import type { DragEvent } from "react";
import { GripVertical, X } from "lucide-react";
import type { Track } from "../types";
import { AlbumArt } from "./AlbumArt";
import { Equalizer } from "./Equalizer";
import { cx } from "../lib/cx";
import { formatCodecBadge } from "../lib/library";

const QueueRow = memo(function QueueRow({
  track,
  index,
  muted,
  onRemove,
  draggable = false,
  dragging = false,
  dragOver = false,
  onDragStart,
  onDragOver,
  onDrop,
  onDragEnd,
  onMove,
}: {
  track: Track;
  index: number;
  muted?: boolean;
  onRemove?: () => void;
  draggable?: boolean;
  dragging?: boolean;
  dragOver?: boolean;
  onDragStart?: () => void;
  onDragOver?: () => void;
  onDrop?: () => void;
  onDragEnd?: () => void;
  onMove?: (from: number, to: number) => void;
}) {
  return (
    <div
      draggable={draggable}
      onDragStart={
        draggable
          ? (event: DragEvent<HTMLDivElement>) => {
              event.dataTransfer.effectAllowed = "move";
              event.dataTransfer.setData("text/plain", String(index));
              onDragStart?.();
            }
          : undefined
      }
      onDragOver={
        draggable
          ? (event: DragEvent<HTMLDivElement>) => {
              event.preventDefault();
              event.dataTransfer.dropEffect = "move";
              onDragOver?.();
            }
          : undefined
      }
      onDrop={
        draggable
          ? (event: DragEvent<HTMLDivElement>) => {
              event.preventDefault();
              onDrop?.();
            }
          : undefined
      }
      onDragEnd={draggable ? () => onDragEnd?.() : undefined}
      className={cx(
        "group flex items-center gap-2.5 rounded-lg px-2 transition-colors hover:bg-white/[0.07]",
        muted ? "h-12" : "h-[50px]",
        dragging && "opacity-40",
        dragOver && !dragging && "bg-white/[0.09] ring-1 ring-accent/70",
      )}
    >
      {draggable ? (
        <button
          type="button"
          aria-label={`Reorder ${track.title}. Alt+ArrowUp/Down to move.`}
          onKeyDown={(event) => {
            if (event.altKey && event.key === "ArrowUp") {
              event.preventDefault();
              onMove?.(index, index - 1);
            } else if (event.altKey && event.key === "ArrowDown") {
              event.preventDefault();
              onMove?.(index, index + 1);
            }
          }}
          className="grid h-6 w-4 shrink-0 cursor-grab place-items-center text-ink-faint opacity-0 transition-opacity focus-visible:opacity-100 group-hover:opacity-100 active:cursor-grabbing"
        >
          <GripVertical size={12} strokeWidth={1.5} />
        </button>
      ) : null}
      <AlbumArt
        variant={track.art}
        coverFile={track.coverFile ?? null}
        album={track.album}
        loading="eager"
        className="h-9 w-9 shrink-0 rounded-md border border-line-strong"
      />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate text-[13px] font-medium leading-4 text-ink-soft group-hover:font-semibold group-hover:text-ink">
          {track.title}
        </span>
        <span className="truncate text-[12px] leading-[14px] text-ink-dim">{track.artist}</span>
      </div>
      <span className="shrink-0 text-meta text-ink-faint">{track.duration}</span>
      {onRemove ? (
        <button
          type="button"
          aria-label={`Remove ${track.title} from queue`}
          onClick={onRemove}
          className="grid h-5 w-5 shrink-0 place-items-center rounded text-ink-faint opacity-0 transition-opacity hover:text-ink focus-visible:opacity-100 group-hover:opacity-100"
        >
          <X size={10} strokeWidth={1.5} />
        </button>
      ) : null}
      <span className="sr-only">Queue position {index + 1}</span>
    </div>
  );
});

export const UpNextDrawer = memo(function UpNextDrawer({
  open,
  onClose,
  current,
  queue,
  onRemove,
  onReorder,
  onClear,
  history,
  autoplay,
  onToggleAutoplay,
}: {
  open: boolean;
  onClose: () => void;
  current: Track | null;
  queue: Track[];
  onRemove: (id: string) => void;
  onReorder: (from: number, to: number) => void;
  onClear: () => void;
  history: Track[];
  autoplay: boolean;
  onToggleAutoplay: () => void;
}) {
  const [dragIndex, setDragIndex] = useState<number | null>(null);
  const [overIndex, setOverIndex] = useState<number | null>(null);
  const [hidden, setHidden] = useState(!open);

  const visibleQueue = useMemo(() => queue, [queue]);
  const visibleHistory = useMemo(() => history.slice(0, 15), [history]);

  useEffect(() => {
    if (open) {
      setHidden(false);
      return;
    }
    const timer = window.setTimeout(() => setHidden(true), 250);
    return () => window.clearTimeout(timer);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [open, onClose]);

  return (
    <>
      <div
        aria-hidden="true"
        onClick={onClose}
        className={cx(
          "fixed inset-0 z-[55] transition-opacity duration-200",
          open ? "pointer-events-auto opacity-100" : "pointer-events-none opacity-0",
        )}
      />

      <aside
        aria-label="Up next queue"
        aria-hidden={!open}
        className={cx(
          "fixed right-3 top-14 z-[60] flex max-h-[calc(100vh-5rem)] w-[340px] flex-col overflow-hidden rounded-2xl border border-white/12 bg-[#16161b]/98 shadow-2xl",
          !open && "pointer-events-none",
          !open && hidden && "invisible",
        )}
        style={{
          transform: open
            ? "translate3d(0, 0, 0) scale(1)"
            : "translate3d(0, -10px, 0) scale(0.97)",
          transformOrigin: "top right",
          opacity: open ? 1 : 0,
          transition:
            "transform 240ms cubic-bezier(0.22, 1, 0.36, 1), opacity 200ms ease",
          willChange: "transform, opacity",
          contain: "layout paint",
          backfaceVisibility: "hidden",
          WebkitFontSmoothing: "antialiased",
        }}
      >
        <div className="flex shrink-0 flex-col gap-3 px-4 pt-4 pb-3">
          <div className="flex h-6 items-center justify-between">
            <h2 className="text-section font-bold text-ink">Up Next</h2>
            <button
              type="button"
              onClick={onClear}
              className="text-body font-medium text-accent-bright transition-opacity hover:opacity-80"
            >
              Clear
            </button>
          </div>

          <button
            type="button"
            role="switch"
            aria-checked={autoplay}
            onClick={onToggleAutoplay}
            className="flex h-[49px] w-full items-center gap-2.5 rounded-[10px] border border-line bg-white/[0.051] px-3 py-2 text-left transition-colors hover:bg-white/[0.07]"
          >
            <span
              aria-hidden="true"
              className="w-4 shrink-0 text-center text-[16px] font-semibold leading-[18px] text-accent-bright"
            >
              ∞
            </span>
            <span className="flex min-w-0 flex-1 flex-col gap-px">
              <span className="text-[12px] font-semibold leading-4 text-ink">Autoplay</span>
              <span className="truncate text-[11px] leading-[14px] tracking-[-0.01em] text-ink-faint">
                Keep playing similar local tracks when the library ends
              </span>
            </span>
            <span
              className={cx(
                "relative h-[18px] w-8 shrink-0 rounded-full transition-colors",
                autoplay ? "bg-accent-bright" : "bg-track",
              )}
            >
              <span
                className={cx(
                  "absolute left-0.5 top-0.5 h-3.5 w-3.5 rounded-full bg-white shadow transition-transform duration-150",
                  autoplay ? "translate-x-3.5" : "translate-x-0",
                )}
              />
            </span>
          </button>
        </div>

        <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-4 pb-4 scrollbar-slim">
          {current ? (
          <div className="flex h-[58px] items-center gap-2.5 rounded-card border border-line-strong bg-glass px-3 py-2.5">
            <AlbumArt
              variant={current.art}
              coverFile={current.coverFile ?? null}
              album={current.album}
              loading="eager"
              className="h-9 w-9 shrink-0 rounded-md border border-line-strong"
            />
            <div className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="truncate text-body-strong text-ink">{current.title}</span>
              <span className="truncate text-meta text-ink-dim">{current.artist}</span>
            </div>
            <Equalizer className="h-3 shrink-0" />
            <span className="flex h-4 shrink-0 items-center rounded bg-white/[0.07] px-[5px] text-[10px] font-medium leading-3 text-codec">
              {formatCodecBadge(current.codec)}
            </span>
          </div>
        ) : null}

        <div className="flex flex-col gap-1">
          <div className="flex items-center justify-between">
            <span className="text-micro text-ink-faint">PLAYING NEXT</span>
            {visibleQueue.length > 1 ? (
              <span className="text-micro text-ink-faint/70">Drag to reorder (Alt+↑/↓)</span>
            ) : null}
          </div>
          {visibleQueue.length === 0 ? (
            <p className="px-2 py-3 text-meta text-ink-faint">
              Nothing queued. Import tracks or pick a track to keep the music going.
            </p>
          ) : (
            visibleQueue.map((track, index) => (
              <QueueRow
                key={`${track.id}-${index}`}
                track={track}
                index={index}
                draggable
                dragging={dragIndex === index}
                dragOver={overIndex === index}
                onDragStart={() => {
                  setDragIndex(index);
                  setOverIndex(index);
                }}
                onDragOver={() => setOverIndex(index)}
                onDrop={() => {
                  if (dragIndex !== null && dragIndex !== index) {
                    onReorder(dragIndex, index);
                  }
                  setDragIndex(null);
                  setOverIndex(null);
                }}
                onDragEnd={() => {
                  setDragIndex(null);
                  setOverIndex(null);
                }}
                onMove={onReorder}
                onRemove={() => onRemove(track.id)}
              />
            ))
          )}
        </div>

        <div className="h-px w-full bg-line" />

          <div className="flex flex-col gap-1 opacity-50">
            <span className="text-micro text-ink-faint">HISTORY</span>
            {visibleHistory.length === 0 ? (
              <p className="px-2 py-2 text-meta text-ink-faint">No playback history yet.</p>
            ) : (
              visibleHistory.map((track, index) => (
                <QueueRow key={`${track.id}-${index}`} track={track} index={index} muted />
              ))
            )}
          </div>
        </div>
      </aside>
    </>
  );
});
