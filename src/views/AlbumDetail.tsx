import {
  ChevronLeft,
  Heart,
  MoreHorizontal,
  Play,
  Shuffle,
} from "lucide-react";
import type { Track } from "../types";
import { currentsTracks } from "../data/library";
import { AlbumArt } from "../components/AlbumArt";
import { Equalizer } from "../components/Equalizer";
import { cx } from "../lib/cx";

export function AlbumDetail({
  currentTrackId,
  playing,
  onBack,
  onPlayTrack,
}: {
  currentTrackId: string;
  playing: boolean;
  onBack: () => void;
  onPlayTrack: (track: Track) => void;
}) {
  return (
    <div className="flex flex-col gap-4 px-8 pb-6 pt-5">
      <div>
        <button
          type="button"
          onClick={onBack}
          className="flex h-[30px] items-center gap-2 rounded-full border border-white/[0.118] bg-white/[0.071] pl-3 pr-3.5 text-body font-medium text-ink-soft backdrop-blur-[16px] transition-colors hover:bg-white/[0.1]"
        >
          <ChevronLeft size={10} strokeWidth={1.5} />
          Albums
        </button>
      </div>

      <section className="relative flex items-center gap-7 pb-2 pt-1">
        <div
          className="pointer-events-none absolute left-6 top-2 h-[260px] w-[260px] rounded-full opacity-40 blur-3xl"
          style={{
            background:
              "radial-gradient(circle, rgba(191,90,242,0.55), rgba(94,92,230,0.35) 45%, transparent 72%)",
          }}
          aria-hidden="true"
        />
        <AlbumArt
          variant="currents"
          className="relative h-[220px] w-[220px] shrink-0 rounded-shell border border-line-strong shadow-hero"
        />

        <div className="relative flex min-w-0 flex-col gap-2 pb-2">
          <h1 className="text-hero text-ink">Currents</h1>
          <p className="text-hero-sub text-accent-bright">Tame Impala</p>
          <p className="text-body leading-[18px] text-ink-dim">
            Alternative · 2015 · 13 Songs, 51 min · FLAC 24-bit / 96 kHz
          </p>
          <div className="mt-3 flex items-center gap-3">
            <button
              type="button"
              onClick={() => onPlayTrack(currentsTracks[0])}
              className="flex h-9 items-center gap-2 rounded-full bg-accent-bright px-5 text-body-strong text-ink transition-colors hover:brightness-110"
            >
              <Play size={8} fill="currentColor" strokeWidth={0} />
              Play
            </button>
            <button
              type="button"
              className="flex h-9 items-center gap-2 rounded-full border border-line-bright bg-glass-strong px-5 text-body font-medium text-ink-soft backdrop-blur-[16px] transition-colors hover:bg-white/[0.1]"
            >
              <Shuffle size={11} strokeWidth={1.5} />
              Shuffle
            </button>
            <button
              type="button"
              aria-label="More album actions"
              className="grid h-9 w-9 place-items-center rounded-full border border-line-bright bg-glass-strong text-ink-soft backdrop-blur-[16px] transition-colors hover:bg-white/[0.1]"
            >
              <MoreHorizontal size={14} strokeWidth={1.5} />
            </button>
          </div>
        </div>
      </section>

      <section className="flex flex-col gap-1" aria-label="Tracklist">
        {currentsTracks.map((track, index) => {
          const active = track.id === currentTrackId;
          const striped = index > 0 && index % 2 === 0;

          return (
            <button
              key={track.id}
              type="button"
              onClick={() => onPlayTrack(track)}
              className={cx(
                "flex h-11 items-center gap-3 rounded-lg border px-3 text-left transition-colors",
                active
                  ? "border-line bg-glass backdrop-blur-[16px]"
                  : striped
                    ? "border-transparent bg-white/[0.02] hover:bg-white/[0.035]"
                    : "border-transparent hover:bg-white/[0.02]",
              )}
            >
              <span className="grid w-7 shrink-0 place-items-center">
                {active ? (
                  <Equalizer animated={playing} />
                ) : (
                  <span className="w-7 text-left text-body text-ink-faint">
                    {index + 1}
                  </span>
                )}
              </span>

              <span
                className={cx(
                  "min-w-0 flex-1 truncate",
                  active
                    ? "text-row-strong text-accent-bright"
                    : "text-row text-ink-soft",
                )}
              >
                {track.title}
              </span>

              <span
                className={cx(
                  "w-[72px] shrink-0 text-right text-meta",
                  active ? "text-ink-ghost" : "text-ink-faint",
                )}
              >
                {track.plays} plays
              </span>

              <span className="grid w-6 shrink-0 place-items-center">
                {track.favorite ? (
                  <Heart
                    size={11}
                    strokeWidth={1.5}
                    fill="currentColor"
                    className="text-accent-bright"
                  />
                ) : null}
              </span>

              <span
                className={cx(
                  "flex h-[18px] w-20 shrink-0 items-center justify-center rounded bg-glass-strong px-1.5 text-tiny",
                  active ? "text-codec" : "text-ink-dim",
                )}
              >
                {track.codec}
              </span>

              <span
                className={cx(
                  "w-12 shrink-0 text-right",
                  active
                    ? "text-body font-medium text-ink-muted"
                    : "text-body text-ink-faint",
                )}
              >
                {track.duration}
              </span>

              {active ? (
                <span className="grid h-6 w-7 shrink-0 place-items-center rounded-full bg-glass-strong">
                  <MoreHorizontal
                    size={12}
                    strokeWidth={1.5}
                    className="text-ink-soft"
                  />
                </span>
              ) : (
                <span className="h-6 w-7 shrink-0" />
              )}
            </button>
          );
        })}
      </section>

      <p className="pt-6 text-meta text-ink-faint">
        July 17, 2015 · 13 Songs, 51 Minutes · Lossless 24-bit / 96 kHz
      </p>
    </div>
  );
}
