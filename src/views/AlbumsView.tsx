import type { Album, Track } from "../types";
import { AlbumArt } from "../components/AlbumArt";

export function AlbumsView({
  albums,
  tracks,
  onOpenAlbum,
}: {
  albums: Album[];
  tracks: Track[];
  onOpenAlbum: (albumId: string) => void;
}) {
  return (
    <div className="flex flex-col gap-4 px-8 pb-7 pt-6">
      <div className="flex h-8 items-center justify-between">
        <h1 className="text-page text-ink">Albums</h1>
        <span className="text-meta text-ink-dim">{albums.length} albums</span>
      </div>
      {albums.length === 0 ? (
        <div className="rounded-card border border-line bg-glass-soft px-6 py-10 text-center text-body text-ink-dim">
          No albums in your local library. Import audio files to see albums here.
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-5 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-6">
          {albums.map((album) => {
            const trackCount = tracks.filter((t) => `${t.album}__${t.artist}` === album.id).length;
            return (
              <button
                key={album.id}
                type="button"
                onClick={() => onOpenAlbum(album.id)}
                className="group flex flex-col gap-2 text-left"
              >
                <AlbumArt
                  variant={album.art}
                  coverDataUrl={album.coverDataUrl}
                  className="aspect-square rounded-card border border-line-strong shadow-card transition group-hover:brightness-110"
                />
                <span className="w-full truncate text-row text-ink">{album.title}</span>
                <span className="flex h-4 items-center gap-1.5">
                  <span className="truncate text-meta text-ink-dim">{album.artist}</span>
                  <span className="h-4 shrink-0 rounded bg-white/[0.07] px-[5px] py-px text-tiny text-codec">
                    {trackCount} track{trackCount === 1 ? "" : "s"}
                  </span>
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
