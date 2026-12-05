import type { Track } from "../types";
import { AlbumArt } from "../components/AlbumArt";
import { formatDuration } from "../lib/library";
import { usePlaybackProgress } from "../lib/playbackProgress";

export function NowPlayingView({
  current,
  playing,
  durationMs,
}: {
  current: Track | null;
  playing: boolean;
  durationMs: number;
}) {
  const { positionMs } = usePlaybackProgress();
  if (!current) {
    return (
      <div className="flex h-full min-h-[560px] items-center justify-center px-8">
        <div className="rounded-card border border-line bg-glass-soft px-8 py-10 text-center text-body text-ink-dim">
          No track is playing.
        </div>
      </div>
    );
  }

  return (
    <div className="flex min-h-full flex-col items-center justify-center gap-6 px-8 py-10">
      <AlbumArt
        variant={current.art}
        coverFile={current.coverFile ?? null}
        album={current.album}
        className="h-[280px] w-[280px] rounded-shell border border-line-strong shadow-hero"
      />
      <div className="flex max-w-xl flex-col items-center gap-2 text-center">
        <span className="text-micro text-accent-bright">{playing ? "PLAYING" : "PAUSED"}</span>
        <h1 className="text-hero text-ink">{current.title}</h1>
        <p className="text-section text-ink-soft">{current.artist}</p>
        <p className="text-body text-ink-dim">{current.album}</p>
      </div>
      <div className="grid w-full max-w-xl grid-cols-2 gap-3 text-body">
        <div className="rounded-lg border border-line bg-glass-soft px-4 py-3">
          <div className="text-micro text-ink-faint">CODEC</div>
          <div className="text-ink-soft">{current.codec}</div>
        </div>
        <div className="rounded-lg border border-line bg-glass-soft px-4 py-3">
          <div className="text-micro text-ink-faint">TIME</div>
          <div className="text-ink-soft">
            {formatDuration(positionMs)} / {formatDuration(durationMs || current.durationMs || 0)}
          </div>
        </div>
        <div className="col-span-2 rounded-lg border border-line bg-glass-soft px-4 py-3">
          <div className="text-micro text-ink-faint">PATH</div>
          <div className="break-all text-meta text-ink-dim">{current.path ?? current.id}</div>
        </div>
      </div>
    </div>
  );
}
