import { memo } from "react";
import type { Album } from "../types";
import { AlbumArt } from "../components/AlbumArt";

interface AlbumsViewProps {
  albums: Album[];
  onOpenAlbum: (albumId: string) => void;
}

const AlbumCard = memo(function AlbumCard({
  album,
  onClick,
}: {
  album: Album;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="group flex flex-col gap-2 text-left"
      style={{ contain: "content" }}
    >
      <AlbumArt
        variant={album.art}
        coverFile={album.coverFile ?? null}
        album={album.title}
        loading="eager"
        decoding="sync"
        className="aspect-square rounded-md"
      />
      <span className="w-full truncate text-xs font-medium text-ink">{album.title}</span>
      <span className="flex h-4 items-center gap-1.5">
        <span className="truncate text-[11px] text-white/60">{album.artist}</span>
        <span className="shrink-0 text-[11px] text-white/60">
          · {album.trackCount}
        </span>
      </span>
    </button>
  );
});

export const AlbumsView = memo(function AlbumsView({ albums, onOpenAlbum }: AlbumsViewProps) {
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
        <div
          className="overflow-y-auto scrollbar-slim pr-1"
          style={{ height: "calc(100vh - 180px)", contain: "strict" }}
        >
          <div className="grid grid-cols-3 gap-3.5 pb-12 sm:grid-cols-5 md:grid-cols-7 lg:grid-cols-10">
            {albums.map((album) => (
              <AlbumCard
                key={album.id}
                album={album}
                onClick={() => onOpenAlbum(album.id)}
              />
            ))}
          </div>
        </div>
      )}
    </div>
  );
});
