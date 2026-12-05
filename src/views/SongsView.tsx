import { useMemo, useRef, useState, useEffect, useCallback, memo } from "react";
import type { Track } from "../types";
import { Equalizer } from "../components/Equalizer";
import { cx } from "../lib/cx";
import { formatCodecBadge } from "../lib/library";

// Windowed list: render only visible items + buffer for smooth scrolling with large lists
const ITEM_HEIGHT = 44; // h-11 = 44px
const BUFFER = 10; // render extra items above/below viewport

export const SongsView = memo(function SongsView({
  tracks,
  currentTrackId,
  playing = false,
  showCodecBadges = true,
  onPlayTrack,
}: {
  tracks: Track[];
  currentTrackId: string | null;
  playing?: boolean;
  showCodecBadges?: boolean;
  onPlayTrack: (track: Track) => void;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [containerHeight, setContainerHeight] = useState(0);

  const handleScroll = useCallback((e: React.UIEvent<HTMLDivElement>) => {
    setScrollTop(e.currentTarget.scrollTop);
  }, []);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    setContainerHeight(el.clientHeight);
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setContainerHeight(entry.contentRect.height);
      }
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const { startIndex, endIndex, offsetY } = useMemo(() => {
    if (containerHeight === 0) return { startIndex: 0, endIndex: tracks.length, offsetY: 0 };
    const visibleCount = Math.ceil(containerHeight / ITEM_HEIGHT);
    const startIndex = Math.max(0, Math.floor(scrollTop / ITEM_HEIGHT) - BUFFER);
    const endIndex = Math.min(tracks.length, startIndex + visibleCount + BUFFER * 2);
    const offsetY = startIndex * ITEM_HEIGHT;
    return { startIndex, endIndex, offsetY };
  }, [scrollTop, containerHeight, tracks.length]);

  const visibleTracks = useMemo(() => tracks.slice(startIndex, endIndex), [tracks, startIndex, endIndex]);

  const totalHeight = tracks.length * ITEM_HEIGHT;

  return (
    <div className="flex flex-col gap-4 px-8 pb-7 pt-6">
      <div className="flex h-8 items-center justify-between">
        <h1 className="text-page text-ink">Songs</h1>
        <span className="text-meta text-ink-dim">{tracks.length} tracks</span>
      </div>
      {tracks.length === 0 ? (
        <div className="rounded-card border border-line bg-glass-soft px-6 py-10 text-center text-body text-ink-dim">
          No matching local tracks.
        </div>
      ) : (
        <div
          ref={containerRef}
          className="flex-1 overflow-auto"
          onScroll={handleScroll}
          style={{ height: "calc(100vh - 200px)" }}
        >
          <div style={{ height: totalHeight, position: "relative" }}>
            <div
              style={{
                transform: `translateY(${offsetY}px)`,
                willChange: "transform",
              }}
            >
              {visibleTracks.map((track, idx) => {
                const index = startIndex + idx;
                const active = track.id === currentTrackId;
                const striped = index % 2 === 1;
                return (
                  <button
                    key={track.id}
                    type="button"
                    onClick={() => onPlayTrack(track)}
                    className={cx(
                      "flex h-11 items-center gap-3 rounded-lg px-3 text-left transition-colors",
                      active
                        ? "bg-glass"
                        : striped
                          ? "bg-white/[0.02] hover:bg-white/[0.04]"
                          : "hover:bg-white/[0.02]",
                    )}
                    style={{ position: "absolute", top: idx * ITEM_HEIGHT, left: 0, right: 0 }}
                  >
                    <span className="grid w-6 shrink-0 place-items-center">
                      {active ? (
                        <Equalizer animated={playing} />
                      ) : (
                        <span className="text-meta text-ink-faint">{index + 1}</span>
                      )}
                    </span>
                    <span
                      className={cx(
                        "min-w-0 flex-1 truncate",
                        active ? "text-row-strong text-accent-bright" : "text-row text-ink-soft",
                      )}
                    >
                      {track.title}
                    </span>
                    <span className="hidden w-48 shrink-0 truncate text-meta text-ink-dim lg:block">
                      {track.artist}
                    </span>
                    <span className="hidden w-56 shrink-0 truncate text-meta text-ink-dim xl:block">
                      {track.album}
                    </span>
                    {showCodecBadges ? (
                      <span className="hidden h-[18px] shrink-0 items-center rounded bg-glass-strong px-1.5 text-tiny text-codec md:flex">
                        {formatCodecBadge(track.codec)}
                      </span>
                    ) : null}
                    <span className="w-12 shrink-0 text-right text-body text-ink-faint">
                      {track.duration}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      )}
    </div>
  );
});
