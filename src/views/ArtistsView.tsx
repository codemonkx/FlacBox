import type { Track } from "../types";
import { AlbumArt } from "../components/AlbumArt";

export function ArtistsView({
  tracks,
  onPlayTrack,
}: {
  tracks: Track[];
  onPlayTrack: (track: Track) => void;
}) {
  const byArtist = new Map<string, Track[]>();
  for (const t of tracks) {
    const arr = byArtist.get(t.artist) ?? [];
    arr.push(t);
    byArtist.set(t.artist, arr);
  }
  const artists = [...byArtist.entries()].sort((a, b) => a[0].localeCompare(b[0]));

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
        <div className="grid grid-cols-2 gap-4 lg:grid-cols-3 xl:grid-cols-4">
          {artists.map(([artist, list]) => {
            const first = list[0];
            const albums = new Set(list.map((t) => t.album)).size;
            return (
              <button
                key={artist}
                type="button"
                onClick={() => onPlayTrack(first)}
                className="flex items-center gap-3 rounded-card border border-line bg-glass-soft p-3 text-left transition-colors hover:bg-white/[0.06]"
              >
                <AlbumArt
                  variant={first.art}
                  coverDataUrl={first.coverDataUrl}
                  className="h-14 w-14 shrink-0 rounded-lg border border-line-strong"
                />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-row-strong text-ink">{artist}</div>
                  <div className="truncate text-meta text-ink-dim">
                    {albums} albums · {list.length} tracks
                  </div>
                </div>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
