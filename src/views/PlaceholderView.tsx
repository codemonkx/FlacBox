import {
  AudioLines,
  Disc3,
  Mic2,
  Music,
  Settings,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { ViewId } from "../types";

const copy: Record<
  Exclude<ViewId, "recent" | "albums">,
  { title: string; body: string; icon: LucideIcon }
> = {
  artists: {
    title: "Artists",
    body: "Artists from your local library will appear here.",
    icon: Mic2,
  },
  songs: {
    title: "Songs",
    body: "Every track scanned from your local library, in one list.",
    icon: Music,
  },
  "now-playing": {
    title: "Now Playing",
    body: "The current track and its audio path.",
    icon: AudioLines,
  },
  settings: {
    title: "Settings",
    body: "Output device, audio engine (PipeWire on Linux, WASAPI on Windows) and appearance.",
    icon: Settings,
  },
};

export function PlaceholderView({ view }: { view: Exclude<ViewId, "recent" | "albums"> }) {
  const { title, body, icon: Icon } = copy[view];

  return (
    <div className="flex h-full min-h-[560px] items-center justify-center px-8">
      <div className="flex max-w-sm flex-col items-center gap-3 text-center">
        <div className="grid h-12 w-12 place-items-center rounded-card border border-line bg-glass-soft">
          <Icon size={20} strokeWidth={1.5} className="text-ink-dim" />
        </div>
        <h1 className="text-section text-ink">{title}</h1>
        <p className="text-body leading-5 text-ink-dim">{body}</p>
        <div className="mt-2 flex items-center gap-2 text-meta text-ink-faint">
          <Disc3 size={12} strokeWidth={1.5} />
          Local library only
        </div>
      </div>
    </div>
  );
}
