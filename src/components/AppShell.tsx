import { useState } from "react";
import type { Track, ViewId } from "../types";
import {
  currentsTracks,
  historyTracks,
  nowPlaying,
  queueTracks,
} from "../data/library";
import { Sidebar } from "./Sidebar";
import { TopTransportBar } from "./TopTransportBar";
import { UpNextDrawer } from "./UpNextDrawer";
import { RecentlyAdded } from "../views/RecentlyAdded";
import { AlbumDetail } from "../views/AlbumDetail";
import { PlaceholderView } from "../views/PlaceholderView";

export function AppShell() {
  const [view, setView] = useState<ViewId>("recent");
  const [current, setCurrent] = useState<Track>(nowPlaying);
  const [playing, setPlaying] = useState(true);
  const [volume, setVolume] = useState(70);
  const [queueOpen, setQueueOpen] = useState(false);
  const [queue, setQueue] = useState<Track[]>(queueTracks);

  const playTrack = (track: Track) => {
    setCurrent(track);
    setPlaying(true);
  };

  const openAlbum = () => {
    setCurrent(currentsTracks[0]);
    setPlaying(true);
    setView("albums");
  };

  const navigate = (next: ViewId) => {
    if (
      next === "albums" &&
      !currentsTracks.some((track) => track.id === current.id)
    ) {
      setCurrent(currentsTracks[0]);
    }
    setView(next);
  };

  return (
    <div className="h-full w-full bg-transparent">
      <div className="flex h-full w-full overflow-hidden rounded-shell border border-line bg-canvas shadow-[0_24px_80px_rgba(0,0,0,0.55)]">
        <Sidebar activeView={view} onNavigate={navigate} />

        <main className="relative flex min-w-0 flex-1 flex-col">
          <TopTransportBar
            current={current}
            playing={playing}
            onTogglePlay={() => setPlaying((value) => !value)}
            volume={volume}
            onVolumeChange={setVolume}
            queueOpen={queueOpen}
            onToggleQueue={() => setQueueOpen((value) => !value)}
          />

          <div className="min-h-0 flex-1 overflow-y-auto scrollbar-slim">
            {view === "recent" ? (
              <RecentlyAdded
                currentTrackId={current.id}
                onOpenAlbum={openAlbum}
                onPlayTrack={playTrack}
              />
            ) : null}

            {view === "albums" ? (
              <AlbumDetail
                currentTrackId={current.id}
                playing={playing}
                onBack={() => setView("recent")}
                onPlayTrack={playTrack}
              />
            ) : null}

            {view !== "recent" && view !== "albums" ? (
              <PlaceholderView view={view} />
            ) : null}
          </div>

          <UpNextDrawer
            open={queueOpen}
            onClose={() => setQueueOpen(false)}
            current={current}
            queue={queue}
            onRemove={(id) =>
              setQueue((tracks) => tracks.filter((track) => track.id !== id))
            }
            onClear={() => setQueue([])}
            history={historyTracks}
          />
        </main>
      </div>
    </div>
  );
}
