import {
  AudioLines,
  Clock,
  Disc3,
  FolderOpen,
  FolderPlus,
  Mic2,
  Music,
  Music2,
  Search,
  Settings,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { ViewId } from "../types";
import { cx } from "../lib/cx";

const library: Array<{ id: ViewId; label: string; icon: LucideIcon }> = [
  { id: "recent", label: "Recently Added", icon: Clock },
  { id: "albums", label: "Albums", icon: Disc3 },
  { id: "artists", label: "Artists", icon: Mic2 },
  { id: "songs", label: "Songs", icon: Music },
];

const player: Array<{ id: ViewId; label: string; icon: LucideIcon }> = [
  { id: "now-playing", label: "Now Playing", icon: AudioLines },
  { id: "settings", label: "Settings", icon: Settings },
];

function NavItem({
  label,
  icon: Icon,
  active,
  onClick,
}: {
  label: string;
  icon: LucideIcon;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={active ? "page" : undefined}
      className={cx(
        "flex w-full items-center gap-3 rounded-lg px-3 text-left transition-colors",
        active
          ? "h-[38px] border border-line bg-raised text-nav font-semibold text-ink"
          : "h-9 border border-transparent text-nav text-ink-muted hover:bg-white/[0.04]",
      )}
    >
      <Icon size={12} strokeWidth={1.5} className={active ? "text-accent-icon" : "text-ink-dim"} />
      <span className="truncate">{label}</span>
    </button>
  );
}

export function Sidebar({
  activeView,
  onNavigate,
  onImport,
  onImportFolder,
  importing,
  query,
  onQueryChange,
}: {
  activeView: ViewId;
  onNavigate: (view: ViewId) => void;
  onImport: () => void;
  onImportFolder: () => void;
  importing: boolean;
  query: string;
  onQueryChange: (query: string) => void;
}) {
  return (
    <aside className="flex w-60 shrink-0 flex-col gap-5 border-r border-line bg-sidebar px-4 pb-5 pt-4">
      <div className="flex h-8 items-center gap-3 px-1 select-none" data-tauri-drag-region>
        <div
          className="grid h-6 w-6 shrink-0 place-items-center rounded-lg bg-accent"
          aria-hidden="true"
        >
          <Music2 size={12} strokeWidth={2} className="text-white" />
        </div>
        <span className="text-app text-ink">FlacBox</span>
      </div>

      <label className="flex h-9 items-center gap-2 rounded-lg border border-line bg-canvas px-3 focus-within:border-line-bright">
        <Search size={13} strokeWidth={1.5} className="shrink-0 text-ink-faint" />
        <input
          value={query}
          onChange={(event) => onQueryChange(event.target.value)}
          placeholder="Search local library"
          aria-label="Search local library"
          className="min-w-0 flex-1 bg-transparent text-body text-ink placeholder:text-ink-faint focus:outline-none"
        />
      </label>

      <nav className="flex flex-col gap-1" aria-label="Library">
        <span className="h-4 text-eyebrow text-ink-faint">LIBRARY</span>
        {library.map((item) => (
          <NavItem
            key={item.id}
            label={item.label}
            icon={item.icon}
            active={activeView === item.id}
            onClick={() => onNavigate(item.id)}
          />
        ))}
      </nav>

      <nav className="flex min-h-0 flex-1 flex-col gap-1" aria-label="Player">
        <span className="h-4 text-eyebrow text-ink-faint">PLAYER</span>
        {player.map((item) => (
          <NavItem
            key={item.id}
            label={item.label}
            icon={item.icon}
            active={activeView === item.id}
            onClick={() => onNavigate(item.id)}
          />
        ))}
      </nav>

      <div className="flex flex-col gap-2">
        <button
          type="button"
          onClick={onImport}
          disabled={importing}
          className="flex h-9 items-center justify-center gap-2 rounded-lg border border-line bg-white/[0.04] text-body font-medium text-ink-soft transition-colors hover:bg-white/[0.07] disabled:opacity-60"
        >
          <FolderPlus size={13} strokeWidth={1.5} />
          {importing ? "Importing…" : "Import Files"}
        </button>
        <button
          type="button"
          onClick={onImportFolder}
          disabled={importing}
          className="flex h-9 items-center justify-center gap-2 rounded-lg border border-line bg-white/[0.04] text-body font-medium text-ink-soft transition-colors hover:bg-white/[0.07] disabled:opacity-60"
        >
          <FolderOpen size={13} strokeWidth={1.5} />
          Import Folder
        </button>
      </div>
    </aside>
  );
}
