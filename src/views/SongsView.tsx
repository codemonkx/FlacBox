import type { Track } from "../types";
import { Equalizer } from "../components/Equalizer";
import { cx } from "../lib/cx";

export function SongsView({
  tracks,
  currentTrackId,
  onPlayTrack,
}: {
  tracks: Track[];
  currentTrackId: string | null;
  onPlayTrack: (track: Track) => void;
}) {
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
        <div className="flex flex-col gap-1">
          {tracks.map((track, index) => {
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
              >
                <span className="grid w-6 shrink-0 place-items-center">
                  {active ? (
                    <Equalizer />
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
                <span className="hidden h-[18px] shrink-0 items-center rounded bg-glass-strong px-1.5 text-tiny text-codec md:flex">
                  {track.codec.split(" ").slice(0, 2).join(" ")}
                </span>
                <span className="w-12 shrink-0 text-right text-body text-ink-faint">
                  {track.duration}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
