import { useMemo, useState } from "react";
import { X, Music, Album, Users } from "lucide-react";
import { cx } from "../lib/cx";
import { AlbumArt } from "../components/AlbumArt";
import type { Track } from "../types";
import { buildAlbums, formatCodecBadge } from "../lib/library";

interface SearchResultsViewProps {
  query: string;
  tracks: Track[];
  onClear: () => void;
  onPlayTrack: (track: Track) => void;
  onOpenAlbum: (albumId: string) => void;
}

function groupByArtist(tracks: Track[]): Array<{ artist: string; count: number; tracks: Track[] }> {
  const map = new Map<string, Track[]>();
  for (const t of tracks) {
    if (!map.has(t.artist)) map.set(t.artist, []);
    map.get(t.artist)!.push(t);
  }
  return [...map.entries()]
    .map(([artist, tracks]) => ({ artist, count: tracks.length, tracks }))
    .sort((a, b) => b.count - a.count);
}

export function SearchResultsView({
  query,
  tracks,
  onClear,
  onPlayTrack,
  onOpenAlbum,
}: SearchResultsViewProps) {
  const [activeTab, setActiveTab] = useState<"top" | "songs" | "albums" | "artists">("top");

  const topResult = tracks[0] ?? null;
  const albums = useMemo(() => buildAlbums(tracks), [tracks]);
  const artists = useMemo(() => groupByArtist(tracks), [tracks]);

  return (
    <div className="flex flex-col h-full w-full">
      {/* Header Search Results */}
      <div className="flex h-12 items-center justify-between px-6 border-b border-line">
        <div className="flex items-center gap-4">
          <button
            onClick={onClear}
            className="flex items-center gap-2 text-body font-medium text-ink-dim hover:text-ink transition-colors"
          >
            <X className="h-5 w-5" />
            <span>Clear</span>
          </button>
          <span className="text-page font-bold text-ink">Search Results</span>
        </div>
        <div className="flex items-center gap-3 text-meta text-ink-faint">
          <span>{tracks.length} {tracks.length === 1 ? "track" : "tracks"} found</span>
        </div>
      </div>

      {/* Search Input */}
      <div className="flex h-14 items-center px-6 border-b border-line">
        <div className="flex flex-1 items-center gap-2">
          <input
            type="text"
            defaultValue={query}
            readOnly
            className="flex-1 bg-transparent text-body text-ink placeholder:text-ink-faint focus:outline-none"
          />
        </div>
      </div>

      <div className="flex-1 overflow-y-auto scrollbar-slim">
        {activeTab === "top" && topResult ? (
          <>
            {/* Top Result & Songs Split */}
            <section className="flex flex-col gap-4 px-6 pb-6">
              <div className="flex items-center gap-3 text-micro font-semibold text-ink-dim uppercase tracking-wider">
                <span>Top Result</span>
              </div>

              <div className="flex h-72 gap-4 rounded-[12px] border border-line bg-white/[0.03] p-4">
                <AlbumArt
                  variant={topResult.art}
                  coverFile={topResult.coverFile ?? null}
                  album={topResult.album}
                  className="h-full w-[128px] flex-shrink-0 rounded-[10px] border border-line-strong"
                />
                <div className="flex flex-1 flex-col justify-center gap-2 min-w-0">
                  <p className="truncate text-title text-ink">{topResult.title}</p>
                  <p className="truncate text-body text-ink-dim">{topResult.artist}</p>
                  <p className="truncate text-meta text-ink-faint">{topResult.album}</p>
                  <div className="flex items-center gap-3 mt-2">
                    <span className="flex h-5 items-center justify-center rounded bg-white/[0.07] px-2 text-micro font-medium text-codec">
                      {formatCodecBadge(topResult.codec)}
                    </span>
                    <span className="text-meta text-ink-faint">{topResult.duration}</span>
                  </div>
                  <button
                    onClick={() => onPlayTrack(topResult)}
                    className="mt-3 flex h-10 w-full items-center justify-center gap-2 rounded-lg border border-line bg-white/[0.04] text-body font-semibold text-ink-soft hover:bg-white/[0.07]"
                  >
                    <Music className="h-4 w-4" /> Play
                  </button>
                </div>
              </div>
            </section>

            <section className="px-6">
              <div className="flex items-center justify-between">
                <span className="text-micro font-semibold text-ink-dim uppercase tracking-wider">Songs</span>
              </div>
              <div className="mt-2 flex flex-col gap-1">
                {tracks.slice(1, 6).map((track) => (
                  <div
                    key={track.id}
                    onClick={() => onPlayTrack(track)}
                    className="flex items-center gap-3 rounded-lg border border-line bg-white/[0.03] px-3 py-2 hover:bg-white/[0.07] transition-colors cursor-pointer"
                  >
                    <AlbumArt
                      variant={track.art}
                      coverFile={track.coverFile ?? null}
                      album={track.album}
                      className="h-10 w-10 flex-shrink-0 rounded-md border border-line-strong"
                    />
                    <div className="flex-1 min-w-0">
                      <p className="truncate text-body text-ink">{track.title}</p>
                      <p className="truncate text-meta text-ink-dim">{track.artist} · {track.album}</p>
                    </div>
                    <span className="text-meta text-ink-faint">{track.duration}</span>
                  </div>
                ))}
              </div>
            </section>
          </>
        ) : null}

        {activeTab === "songs" && tracks.length > 0 ? (
          <section className="px-6 py-4">
            <div className="flex items-center justify-between">
              <span className="text-micro font-semibold text-ink-dim uppercase tracking-wider">All Songs</span>
            </div>
            <div className="mt-2 flex flex-col gap-1">
              {tracks.map((track) => (
                <div
                  key={track.id}
                  onClick={() => onPlayTrack(track)}
                  className="flex items-center gap-3 rounded-lg border border-line bg-white/[0.03] px-3 py-2 hover:bg-white/[0.07] transition-colors cursor-pointer"
                >
                  <AlbumArt
                    variant={track.art}
                    coverFile={track.coverFile ?? null}
                    album={track.album}
                    className="h-10 w-10 flex-shrink-0 rounded-md border border-line-strong"
                  />
                  <div className="flex-1 min-w-0">
                    <p className="truncate text-body text-ink">{track.title}</p>
                    <p className="truncate text-meta text-ink-dim">{track.artist} · {track.album}</p>
                  </div>
                  <span className="text-meta text-ink-faint">{track.duration}</span>
                </div>
              ))}
            </div>
          </section>
        ) : null}

        {activeTab === "albums" && albums.length > 0 ? (
          <section className="px-6 py-4">
            <div className="flex items-center justify-between">
              <span className="text-micro font-semibold text-ink-dim uppercase tracking-wider">Albums</span>
            </div>
            <div className="mt-4 grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
              {albums.map((album) => (
                <div
                  key={album.id}
                  onClick={() => onOpenAlbum(album.id)}
                  className="flex flex-col gap-2 rounded-[10px] border border-line bg-white/[0.03] p-3 hover:bg-white/[0.07] transition-colors cursor-pointer"
                >
                  <AlbumArt
                    variant={album.art}
                    coverFile={album.coverFile ?? null}
                    album={album.title}
                    className="aspect-square w-full rounded-[8px] border border-line-strong"
                  />
                  <div>
                    <p className="truncate text-body text-ink">{album.title}</p>
                    <p className="truncate text-meta text-ink-dim">{album.artist}</p>
                  </div>
                </div>
              ))}
            </div>
          </section>
        ) : null}

        {activeTab === "artists" && artists.length > 0 ? (
          <section className="px-6 py-4">
            <div className="flex items-center justify-between">
              <span className="text-micro font-semibold text-ink-dim uppercase tracking-wider">Artists</span>
            </div>
            <div className="mt-4 flex flex-col gap-2">
              {artists.map((artist) => (
                <div
                  key={artist.artist}
                  onClick={() => artist.tracks[0] && onPlayTrack(artist.tracks[0])}
                  className="flex items-center gap-3 rounded-lg border border-line bg-white/[0.03] px-4 py-3 hover:bg-white/[0.07] transition-colors cursor-pointer"
                >
                  <div className="flex h-12 w-12 items-center justify-center rounded-[10px] bg-white/[0.04]">
                    <Users className="h-6 w-6 text-ink-dim" />
                  </div>
                  <div className="flex-1 min-w-0">
                    <p className="truncate text-body text-ink">{artist.artist}</p>
                    <p className="truncate text-meta text-ink-dim">{artist.count} {artist.count === 1 ? "track" : "tracks"}</p>
                  </div>
                </div>
              ))}
            </div>
          </section>
        ) : null}
      </div>

      {/* Tabs */}
      <div className="flex h-14 items-center justify-center gap-2 border-t border-line px-6">
        <button
          onClick={() => setActiveTab("top")}
          className={cx(
            "flex h-9 items-center gap-2 rounded-full border px-4 text-body font-medium transition-colors",
            activeTab === "top"
              ? "border-accent/50 bg-accent/10 text-accent-bright"
              : "border-line bg-white/[0.04] text-ink-soft hover:bg-white/[0.07]",
          )}
        >
          <Music className="h-4 w-4" />
          <span>Top Result</span>
        </button>
        <button
          onClick={() => setActiveTab("songs")}
          className={cx(
            "flex h-9 items-center gap-2 rounded-full border px-4 text-body font-medium transition-colors",
            activeTab === "songs"
              ? "border-accent/50 bg-accent/10 text-accent-bright"
              : "border-line bg-white/[0.04] text-ink-soft hover:bg-white/[0.07]",
          )}
        >
          <span>Songs</span>
        </button>
        <button
          onClick={() => setActiveTab("albums")}
          className={cx(
            "flex h-9 items-center gap-2 rounded-full border px-4 text-body font-medium transition-colors",
            activeTab === "albums"
              ? "border-accent/50 bg-accent/10 text-accent-bright"
              : "border-line bg-white/[0.04] text-ink-soft hover:bg-white/[0.07]",
          )}
        >
          <Album className="h-4 w-4" />
          <span>Albums</span>
        </button>
        <button
          onClick={() => setActiveTab("artists")}
          className={cx(
            "flex h-9 items-center gap-2 rounded-full border px-4 text-body font-medium transition-colors",
            activeTab === "artists"
              ? "border-accent/50 bg-accent/10 text-accent-bright"
              : "border-line bg-white/[0.04] text-ink-soft hover:bg-white/[0.07]",
          )}
        >
          <Users className="h-4 w-4" />
          <span>Artists</span>
        </button>
      </div>
    </div>
  );
}
