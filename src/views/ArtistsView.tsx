import { useMemo, useRef, useState, useEffect, useCallback, memo } from "react";
import type { Track, ArtVariant } from "../types";
import { AlbumArt } from "../components/AlbumArt";
import { cx } from "../lib/cx";

// Virtualization constants for responsive multi-column artist grid
const ARTIST_ROW_HEIGHT = 98; // ~82px card + 16px gap
const BUFFER_ROWS = 4; // extra rows above/below viewport

interface ArtistsViewProps {
  tracks: Track[];
  onPlayTrack: (track: Track) => void;
}

// Memoized ArtistItem to prevent re-renders
const ArtistItem = memo(function ArtistItem({
  artist,
  count,
  albumCount,
  coverFile,
  art,
  album,
  onClick,
}: {
  artist: string;
  count: number;
  albumCount: number;
  coverFile: string | null;
  art: ArtVariant;
  album: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cx(
        "flex items-center gap-3 rounded-card border border-line bg-glass-soft p-3 text-left transition-colors",
        "hover:bg-white/[0.06]"
      )}
    >
      <AlbumArt
        variant={art}
        coverFile={coverFile}
        album={album}
        className="h-14 w-14 shrink-0 rounded-lg border border-line-strong"
      />
      <div className="min-w-0 flex-1">
        <div className="truncate text-row-strong text-ink">{artist}</div>
        <div className="truncate text-meta text-ink-dim">
          {albumCount} albums · {count} tracks
        </div>
      </div>
    </button>
  );
});

export const ArtistsView = memo(function ArtistsView({ tracks, onPlayTrack }: ArtistsViewProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [containerWidth, setContainerWidth] = useState(0);
  const [containerHeight, setContainerHeight] = useState(0);

  // Memoize the artist grouping computation
  const artists = useMemo(() => {
    const byArtist = new Map<string, Track[]>();
    for (const t of tracks) {
      const arr = byArtist.get(t.artist) ?? [];
      arr.push(t);
      byArtist.set(t.artist, arr);
    }
    return [...byArtist.entries()]
      .map(([artist, list]) => {
        const first = list[0];
        const albumCount = new Set(list.map((t) => t.album)).size;
        return {
          artist,
          count: list.length,
          albumCount,
          coverFile: first.coverFile ?? null,
          art: first.art,
          firstTrack: first,
        };
      })
      .sort((a, b) => a.artist.localeCompare(b.artist)) as Array<{
    artist: string;
    count: number;
    albumCount: number;
    coverFile: string | null;
    art: ArtVariant;
    firstTrack: Track;
  }>;
  }, [tracks]);

  const handleScroll = useCallback((e: React.UIEvent<HTMLDivElement>) => {
    setScrollTop(e.currentTarget.scrollTop);
  }, []);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    setContainerWidth(el.clientWidth);
    setContainerHeight(el.clientHeight);
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setContainerWidth(entry.contentRect.width);
        setContainerHeight(entry.contentRect.height);
      }
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // Responsive multi-column grid (2 / 3 / 4 columns based on container width)
  const { startIndex, endIndex, offsetY, totalHeight, columns } = useMemo(() => {
    const columns = containerWidth >= 1024 ? 4 : containerWidth >= 720 ? 3 : 2;
    const totalRows = Math.ceil(artists.length / columns);
    const totalHeight = totalRows * ARTIST_ROW_HEIGHT;
    if (containerHeight === 0) {
      return { startIndex: 0, endIndex: artists.length, offsetY: 0, totalHeight, columns };
    }
    const visibleRows = Math.ceil(containerHeight / ARTIST_ROW_HEIGHT);
    const startRow = Math.max(0, Math.floor(scrollTop / ARTIST_ROW_HEIGHT) - BUFFER_ROWS);
    const endRow = Math.min(totalRows, startRow + visibleRows + BUFFER_ROWS * 2);
    const startIndex = startRow * columns;
    const endIndex = Math.min(artists.length, endRow * columns);
    const offsetY = startRow * ARTIST_ROW_HEIGHT;
    return { startIndex, endIndex, offsetY, totalHeight, columns };
  }, [scrollTop, containerWidth, containerHeight, artists.length]);

  const visibleArtists = useMemo(() => artists.slice(startIndex, endIndex), [artists, startIndex, endIndex]);

  return (
    <div className="flex flex-col gap-4 px-8 pb-7 pt-6">
      <div className="flex h-8 items-center justify-between">
        <h1 className="text-page text-ink">Artists</h1>
        <span className="text-meta text-ink-dim">{artists.length} artists</span>
      </div>
      {artists.length === 0 ? (
        <div className="rounded-card border border-line bg-glass-soft px-6 py-10 text-center text-body text-ink-dim">
          No matching local artists.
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
              <div
                className="grid gap-4"
                style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}
              >
                {visibleArtists.map((artist) => (
                  <ArtistItem
                    key={artist.artist}
                    artist={artist.artist}
                    count={artist.count}
                    albumCount={artist.albumCount}
                    coverFile={artist.coverFile}
                    art={artist.art}
                    album={artist.firstTrack.album}
                    onClick={() => onPlayTrack(artist.firstTrack)}
                  />
                ))}
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
});