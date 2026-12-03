import type { Album, Track } from "../types";
import { AlbumArt } from "../components/AlbumArt";
import { Equalizer } from "../components/Equalizer";
import { cx } from "../lib/cx";

export function RecentlyAdded({
  tracks,
  albums,
  currentTrackId,
  onImport,
  importing,
  onPlayTrack,
  onOpenAlbum,
}: {
  tracks: Track[];
  albums: Album[];
  currentTrackId: string | null;
  onImport: () => void;
  importing: boolean;
  onPlayTrack: (track: Track) => void;
  onOpenAlbum: (albumId: string) => void;
}) {
  const recent = tracks.slice(0, 12);

  return (
    <div className="flex flex-col gap-6 px-8 pb-7 pt-6">
      <div className="flex h-8 items-center justify-between">
        <h1 className="text-page text-ink">Recently Added</h1>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onImport}
            disabled={importing}
            className="flex h-8 items-center rounded-full border border-line-bright bg-glass-strong px-4 text-body font-medium text-ink-soft transition-colors hover:bg-white/[0.1] disabled:opacity-60"
          >
            {importing ? "Importing…" : "Import Files"}
          </button>
          <button
            type="button"
            onClick={() => recent[0] && onPlayTrack(recent[0])}
            disabled={recent.length === 0}
            className="flex h-8 items-center rounded-full bg-accent px-4 text-body-strong text-ink transition-colors hover:bg-accent-bright disabled:opacity-50"
          >
            Play All
          </button>
        </div>
      </div>

      <div className="grid grid-cols-2 gap-4">
        <div className="flex flex-col gap-1 rounded-card border border-line bg-glass-soft px-4 py-3 backdrop-blur-[16px]">
          <span className="text-meta font-medium text-ink-dim">LOCAL TRACKS</span>
          <span className="text-app text-ink">{tracks.length} files</span>
        </div>
        <div className="flex flex-col gap-1 rounded-card border border-line bg-glass-soft px-4 py-3 backdrop-blur-[16px]">
          <span className="text-meta font-medium text-ink-dim">LOCAL ALBUMS</span>
          <span className="text-app text-ink">{albums.length} albums</span>
        </div>
      </div>

      {tracks.length === 0 ? (
        <div className="flex flex-col items-center justify-center gap-3 rounded-card border border-line bg-glass-soft px-8 py-16 text-center">
          <p className="text-section text-ink-soft">Your local library is empty</p>
          <p className="max-w-md text-body text-ink-dim">
            Import audio files from your machine. FlacBox plays local files only — no playlists,
            folder browsing, or metadata editing.
          </p>
          <button
            type="button"
            onClick={onImport}
            disabled={importing}
            className="mt-2 flex h-9 items-center rounded-full bg-accent-bright px-5 text-body-strong text-ink hover:brightness-110 disabled:opacity-60"
          >
            {importing ? "Importing…" : "Import Audio Files"}
          </button>
        </div>
      ) : (
        <>
          <section className="flex flex-col gap-6">
            <h2 className="text-section text-ink-soft">Albums</h2>
            <div className="grid grid-cols-3 gap-5 lg:grid-cols-6">
              {albums.map((album) => (
                <button
                  key={album.id}
                  type="button"
                  onClick={() => onOpenAlbum(album.id)}
                  className="group flex flex-col gap-2 text-left"
                >
                  <AlbumArt
                    variant={album.art}
                    coverDataUrl={album.coverDataUrl}
                    className="aspect-[86/84] rounded-card border border-line-strong shadow-card transition group-hover:brightness-110"
                  />
                  <span className="h-[15px] w-full truncate text-row text-ink">{album.title}</span>
                  <span className="flex h-4 items-center gap-1.5">
                    <span className="truncate text-meta text-ink-dim">{album.artist}</span>
                    <span className="h-4 shrink-0 rounded bg-white/[0.07] px-[5px] py-px text-tiny text-codec">
                      {album.codec.split(" ").slice(0, 2).join(" ")}
                    </span>
                  </span>
                </button>
              ))}
            </div>
          </section>

          <section className="flex flex-col gap-2">
            <h2 className="text-section text-ink-soft">Recently Imported</h2>
            <div className="flex flex-col gap-2">
              {recent.map((track, index) => {
                const active = track.id === currentTrackId;
                const striped = index > 0 && index % 2 === 0;
                return (
                  <button
                    key={track.id}
                    type="button"
                    onClick={() => onPlayTrack(track)}
                    className={cx(
                      "flex h-12 items-center gap-3 rounded-[10px] px-4 text-left transition-colors",
                      active
                        ? "bg-glass"
                        : striped
                          ? "bg-white/[0.024] hover:bg-white/[0.04]"
                          : "hover:bg-white/[0.024]",
                    )}
                  >
                    <span className="grid w-2.5 shrink-0 place-items-center">
                      {active ? <Equalizer /> : null}
                    </span>
                    <span
                      className={cx(
                        "min-w-0 flex-1 truncate",
                        active ? "text-row-strong text-accent-bright" : "text-row text-ink-soft",
                      )}
                    >
                      {track.title} — {track.artist}
                    </span>
                    <span className="hidden w-60 shrink-0 truncate text-meta text-ink-dim xl:block">
                      {track.album}
                    </span>
                    <span
                      className={cx(
                        "w-14 shrink-0 text-right",
                        active
                          ? "text-body font-medium text-ink-muted"
                          : "text-body text-ink-faint",
                      )}
                    >
                      {track.duration}
                    </span>
                  </button>
                );
              })}
            </div>
          </section>
        </>
      )}
    </div>
  );
}
