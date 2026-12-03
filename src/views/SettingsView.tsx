import { FolderPlus, Trash2, Keyboard, AudioLines, HardDrive } from "lucide-react";

export function SettingsView({
  trackCount,
  queueCount,
  onImport,
  onClearLibrary,
  importing,
}: {
  trackCount: number;
  queueCount: number;
  onImport: () => void;
  onClearLibrary: () => void;
  importing: boolean;
}) {
  return (
    <div className="flex flex-col gap-6 px-8 pb-7 pt-6">
      <h1 className="text-page text-ink">Settings</h1>

      <section className="flex flex-col gap-3 rounded-card border border-line bg-glass-soft p-5">
        <div className="flex items-center gap-2 text-row-strong text-ink">
          <HardDrive size={14} strokeWidth={1.5} className="text-ink-dim" />
          Local Library
        </div>
        <p className="text-body text-ink-dim">
          FlacBox is a local-only player. Import audio files from your machine. No playlists, folder-tree browsing, or metadata/tag editing.
        </p>
        <div className="flex items-center gap-3 text-meta text-ink-faint">
          <span>{trackCount} tracks</span>
          <span>•</span>
          <span>{queueCount} queued</span>
        </div>
        <div className="flex gap-2">
          <button type="button" onClick={onImport} disabled={importing} className="flex h-9 items-center gap-2 rounded-lg border border-line bg-white/[0.04] px-4 text-body font-medium text-ink-soft hover:bg-white/[0.07] disabled:opacity-60">
            <FolderPlus size={13} strokeWidth={1.5} /> {importing ? "Importing…" : "Import Files"}
          </button>
          <button type="button" onClick={onClearLibrary} className="flex h-9 items-center gap-2 rounded-lg border border-line px-4 text-body font-medium text-accent-bright hover:bg-accent/10">
            <Trash2 size={13} strokeWidth={1.5} /> Clear Local Library
          </button>
        </div>
      </section>

      <section className="flex flex-col gap-3 rounded-card border border-line bg-glass-soft p-5">
        <div className="flex items-center gap-2 text-row-strong text-ink">
          <AudioLines size={14} strokeWidth={1.5} className="text-ink-dim" />
          Audio Engine
        </div>
        <p className="text-body text-ink-dim">
          Playback uses <span className="text-ink-soft">WASAPI</span> on Windows and <span className="text-ink-soft">PipeWire</span> on Linux through the native audio backend. Output device selection is not yet exposed.
        </p>
      </section>

      <section className="flex flex-col gap-3 rounded-card border border-line bg-glass-soft p-5">
        <div className="flex items-center gap-2 text-row-strong text-ink">
          <Keyboard size={14} strokeWidth={1.5} className="text-ink-dim" />
          Shortcuts
        </div>
        <div className="grid grid-cols-2 gap-2 text-body text-ink-dim">
          <div><span className="text-ink-soft">Space</span> — Play/Pause</div>
          <div><span className="text-ink-soft">N</span> — Next track</div>
          <div><span className="text-ink-soft">P</span> — Previous track</div>
          <div><span className="text-ink-soft">← / →</span> — Seek ±5s</div>
        </div>
      </section>
    </div>
  );
}
