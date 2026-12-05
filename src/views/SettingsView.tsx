import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  AudioLines,
  Check,
  FolderPlus,
  FolderMinus,
  HardDrive,
  Keyboard,
  Monitor,
  RefreshCw,
  RotateCcw,
  Trash2,
} from "lucide-react";
import type { CacheStats } from "../lib/library";
import { formatBytes } from "../lib/library";
import type { ShortcutAction, Shortcuts } from "../lib/shortcuts";
import {
  SHORTCUT_LABELS,
  formatShortcut,
  keyFromEvent,
} from "../lib/shortcuts";
import { cx } from "../lib/cx";

function ShortcutRow({
  action,
  value,
  conflict,
  onChange,
}: {
  action: ShortcutAction;
  value: string;
  conflict: string | null;
  onChange: (key: string) => void;
}) {
  const [recording, setRecording] = useState(false);
  const buttonRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (recording) buttonRef.current?.focus();
  }, [recording]);

  return (
    <div className="flex flex-col gap-1 rounded-lg border border-line bg-white/[0.03] px-2.5 py-1.5">
      <div className="flex items-center justify-between gap-2">
        <span className="text-meta text-ink-dim">{SHORTCUT_LABELS[action]}</span>
        <button
          ref={buttonRef}
          type="button"
          aria-label={`Change ${SHORTCUT_LABELS[action]} shortcut`}
          onClick={() => setRecording(true)}
          onKeyDown={(event) => {
            if (!recording) return;
            event.preventDefault();
            event.stopPropagation();
            if (event.key === "Escape") {
              setRecording(false);
              return;
            }
            const binding = keyFromEvent(event.nativeEvent);
            if (!binding) return;
            onChange(binding);
            setRecording(false);
          }}
          className={cx(
            "min-w-[68px] rounded-md border px-2 py-0.5 text-center text-meta font-medium transition-colors",
            recording
              ? "border-accent-bright bg-accent/10 text-accent-bright"
              : "border-line bg-white/[0.04] text-ink-soft hover:bg-white/[0.07]",
          )}
        >
          {recording ? "Press…" : formatShortcut(value)}
        </button>
      </div>
      {conflict ? <span className="text-micro text-amber-200">Conflicts with {conflict}</span> : null}
    </div>
  );
}

function ToggleSwitch({
  checked,
  onChange,
  label,
  description,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  description?: string;
}) {
  return (
    <div className="flex items-center gap-3">
      <label className="flex items-center gap-2.5 cursor-pointer select-none">
        <input
          type="checkbox"
          checked={checked}
          onChange={(e) => onChange(e.target.checked)}
          className="peer sr-only"
        />
        <span
          className={cx(
            "grid h-4 w-4 shrink-0 place-items-center rounded border transition-colors peer-focus-visible:ring-2 peer-focus-visible:ring-accent/50",
            checked
              ? "border-accent-bright bg-accent-bright text-white"
              : "border-line-bright bg-white/[0.04] text-transparent",
          )}
          aria-hidden="true"
        >
          <Check size={11} strokeWidth={2.5} />
        </span>
        <span className="text-body text-ink-dim">{label}</span>
      </label>
      {description ? <span className="text-micro text-ink-faint">{description}</span> : null}
    </div>
  );
}

/** One card matching the FigCraft Settings columns (557×472, radius 16, #252528). */
function SettingsCard({
  children,
  className,
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <section
      className={cx(
        "flex min-w-0 flex-col gap-3 rounded-[16px] border border-line bg-[#252528] p-5",
        className,
      )}
    >
      {children}
    </section>
  );
}

export function SettingsView({
  trackCount,
  queueCount,
  onImport,
  onClearLibrary,
  importing,
  missingPaths,
  onRemoveMissing,
  onRescanMissing,
  devices,
  outputDevice,
  onSelectDevice,
  onRefreshDevices,
  cacheStats,
  onRefreshCache,
  onClearCache,
  shortcuts,
  onChangeShortcut,
  onResetShortcuts,
  useAlbumGain,
  onToggleReplayGainMode,
  showDynamicMesh,
  onToggleDynamicMesh,
  showCodecBadges,
  onToggleCodecBadges,
  enableMediaKeys,
  onToggleMediaKeys,
  enableScrobbling,
  onToggleScrobbling,
  watchedFolders,
  onAddWatchedFolder,
  onRemoveWatchedFolder,
}: {
  trackCount: number;
  queueCount: number;
  onImport: () => void;
  onClearLibrary: () => void;
  importing: boolean;
  missingPaths: string[];
  onRemoveMissing: () => void;
  onRescanMissing: () => void;
  devices: string[];
  outputDevice: string | null;
  onSelectDevice: (device: string | null) => void;
  onRefreshDevices: () => void;
  cacheStats: CacheStats | null;
  onRefreshCache: () => void;
  onClearCache: () => void;
  shortcuts: Shortcuts;
  onChangeShortcut: (action: ShortcutAction, key: string) => void;
  onResetShortcuts: () => void;
  useAlbumGain: boolean;
  onToggleReplayGainMode: (checked: boolean) => void;
  showDynamicMesh: boolean;
  onToggleDynamicMesh: (checked: boolean) => void;
  showCodecBadges: boolean;
  onToggleCodecBadges: (checked: boolean) => void;
  enableMediaKeys: boolean;
  onToggleMediaKeys: (checked: boolean) => void;
  enableScrobbling: boolean;
  onToggleScrobbling: (checked: boolean) => void;
  watchedFolders: string[];
  onAddWatchedFolder: () => void;
  onRemoveWatchedFolder: (folder: string) => void;
}) {
  const deviceOptions =
    outputDevice && !devices.includes(outputDevice)
      ? [outputDevice, ...devices]
      : devices;

  return (
    <div className="flex flex-col gap-6 px-8 pb-7 pt-6">
      <h1 className="text-page text-ink">Settings</h1>

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
        <SettingsCard>
          <div className="flex items-center gap-2 text-row-strong text-ink">
            <AudioLines size={14} strokeWidth={1.5} className="text-ink-dim" />
            Audio Playback
          </div>
          <p className="text-body text-ink-dim">
            Playback uses <span className="text-ink-soft">WASAPI</span> on Windows
            and <span className="text-ink-soft">PipeWire</span> on Linux through
            the native audio backend. Switching devices keeps the current track
            and position.
          </p>
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={outputDevice ?? ""}
              onChange={(event) => onSelectDevice(event.target.value || null)}
              aria-label="Output device"
              className="h-9 min-w-0 flex-1 rounded-lg border border-line bg-white/[0.04] px-3 text-body text-ink-soft focus:border-line-bright focus:outline-none"
            >
              <option value="">System default</option>
              {deviceOptions.map((device) => (
                <option key={device} value={device}>
                  {device}
                </option>
              ))}
            </select>
            <button
              type="button"
              onClick={onRefreshDevices}
              className="grid h-9 w-9 place-items-center rounded-lg border border-line text-ink-dim hover:bg-white/[0.07] hover:text-ink-soft"
              aria-label="Refresh output devices"
              title="Refresh output devices"
            >
              <RefreshCw size={13} strokeWidth={1.5} />
            </button>
          </div>
          {outputDevice && !devices.includes(outputDevice) ? (
            <span className="text-meta text-amber-200">
              Saved device “{outputDevice}” is unavailable; playback uses the system default until it returns.
            </span>
          ) : null}
          {devices.length === 0 ? (
            <span className="text-meta text-ink-faint">
              No selectable output devices reported by the system.
            </span>
          ) : null}

          <div className="flex items-center gap-3">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={useAlbumGain}
                onChange={(e) => onToggleReplayGainMode(e.target.checked)}
                className="h-4 w-4 rounded border-line bg-white/[0.04] text-accent-bright focus:ring-accent/50"
              />
              <span className="text-body text-ink-dim">Use album gain (ReplayGain)</span>
            </label>
            <span className="text-micro text-ink-faint">When off, uses track gain</span>
          </div>

          <div className="mt-1 h-px w-full bg-line" />

          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2 text-row-strong text-ink">
              <Keyboard size={14} strokeWidth={1.5} className="text-ink-dim" />
              Shortcuts
            </div>
            <button
              type="button"
              onClick={onResetShortcuts}
              className="flex h-8 items-center gap-2 rounded-lg border border-line px-3 text-meta font-medium text-ink-dim hover:bg-white/[0.07] hover:text-ink-soft"
            >
              <RotateCcw size={12} strokeWidth={1.5} /> Reset
            </button>
          </div>
          <p className="text-body text-ink-dim">
            Click a shortcut, then press a key to rebind it. Shortcuts are
            disabled while typing in search or text fields.
          </p>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            {(Object.keys(shortcuts) as ShortcutAction[]).map((action) => {
              const conflict = (Object.keys(shortcuts) as ShortcutAction[]).find(
                (other) => other !== action && shortcuts[other] === shortcuts[action],
              );
              return (
                <ShortcutRow
                  key={action}
                  action={action}
                  value={shortcuts[action]}
                  conflict={conflict ? SHORTCUT_LABELS[conflict] : null}
                  onChange={(key) => onChangeShortcut(action, key)}
                />
              );
            })}
          </div>
        </SettingsCard>

        <SettingsCard>
          <div className="flex items-center gap-2 text-row-strong text-ink">
            <Monitor size={14} strokeWidth={1.5} className="text-ink-dim" />
            Interface &amp; Controls
          </div>
          <p className="text-body text-ink-dim">
            Visual and interaction preferences for the player interface.
          </p>
          <div className="grid grid-cols-1 gap-3">
            <div className="rounded-lg border border-line bg-[#1C1C1E] p-3">
              <ToggleSwitch
                checked={showDynamicMesh}
                onChange={onToggleDynamicMesh}
                label="Dynamic Mesh Background in Lyrics"
                description="Animated gradient mesh behind lyrics view"
              />
            </div>
            <div className="rounded-lg border border-line bg-[#1C1C1E] p-3">
              <ToggleSwitch
                checked={showCodecBadges}
                onChange={onToggleCodecBadges}
                label="Show Audio Codec Badges in Lists"
                description="Display FLAC/MP3/etc. tags in track rows"
              />
            </div>
            <div className="rounded-lg border border-line bg-[#1C1C1E] p-3">
              <ToggleSwitch
                checked={enableMediaKeys}
                onChange={onToggleMediaKeys}
                label="System Media Keys"
                description="Use keyboard media keys for playback control"
              />
            </div>
            <div className="rounded-lg border border-line bg-[#1C1C1E] p-3">
              <ToggleSwitch
                checked={enableScrobbling}
                onChange={onToggleScrobbling}
                label="Last.fm Scrobbling"
                description="Send played tracks to Last.fm (requires login)"
              />
            </div>
          </div>
        </SettingsCard>

        <SettingsCard>
          <div className="flex items-center gap-2 text-row-strong text-ink">
            <HardDrive size={14} strokeWidth={1.5} className="text-ink-dim" />
            Library &amp; Storage
          </div>
          <p className="text-body text-ink-dim">
            FlacBox is a local-only player. Import audio files from your machine.
            No playlists, folder-tree browsing, or metadata/tag editing.
          </p>
          <div className="flex items-center gap-3 text-meta text-ink-faint">
            <span>{trackCount} tracks</span>
            <span>•</span>
            <span>{queueCount} queued</span>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={onImport}
              disabled={importing}
              className="flex h-9 items-center gap-2 rounded-lg border border-line bg-white/[0.04] px-4 text-body font-medium text-ink-soft hover:bg-white/[0.07] disabled:opacity-60"
            >
              <FolderPlus size={13} strokeWidth={1.5} />{" "}
              {importing ? "Importing…" : "Import Files"}
            </button>
            <button
              type="button"
              onClick={onClearLibrary}
              className="flex h-9 items-center gap-2 rounded-lg border border-line px-4 text-body font-medium text-accent-bright hover:bg-accent/10"
            >
              <Trash2 size={13} strokeWidth={1.5} /> Clear Local Library
            </button>
          </div>

          {missingPaths.length > 0 ? (
            <div className="flex flex-col gap-2 rounded-lg border border-amber-400/25 bg-amber-400/[0.06] p-3">
              <div className="flex items-center justify-between gap-3">
                <span className="flex items-center gap-2 text-body font-medium text-amber-200">
                  <AlertTriangle size={13} strokeWidth={1.5} />
                  {missingPaths.length} missing{" "}
                  {missingPaths.length === 1 ? "file" : "files"}
                </span>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={onRescanMissing}
                    className="rounded-md border border-line px-2.5 py-1 text-meta font-medium text-ink-soft hover:bg-white/[0.07]"
                  >
                    Rescan
                  </button>
                  <button
                    type="button"
                    onClick={onRemoveMissing}
                    className="rounded-md border border-line px-2.5 py-1 text-meta font-medium text-accent-bright hover:bg-accent/10"
                  >
                    Remove from library
                  </button>
                </div>
              </div>
              <ul className="scrollbar-slim max-h-24 overflow-y-auto text-meta text-ink-faint">
                {missingPaths.slice(0, 20).map((path) => (
                  <li key={path} className="truncate" title={path}>
                    {path}
                  </li>
                ))}
              </ul>
              {missingPaths.length > 20 ? (
                <span className="text-micro text-ink-faint">
                  and {missingPaths.length - 20} more…
                </span>
              ) : null}
            </div>
          ) : null}

          <div className="mt-1 h-px w-full bg-line" />

          <div className="flex items-center justify-between gap-3 text-row-strong text-ink">
            <div className="flex items-center gap-2">
              <FolderPlus size={14} strokeWidth={1.5} className="text-ink-dim" />
              Music Folders
            </div>
            <button
              type="button"
              onClick={onAddWatchedFolder}
              className="flex h-8 items-center gap-2 rounded-lg border border-line px-3 text-meta font-medium text-ink-dim hover:bg-white/[0.07] hover:text-ink-soft"
            >
              <FolderPlus size={12} strokeWidth={1.5} /> Add Folder
            </button>
          </div>
          <p className="text-body text-ink-dim">
            Folders are watched for changes. New files are added automatically; removed files are cleaned up on next launch.
          </p>
          {watchedFolders.length > 0 ? (
            <ul className="space-y-1 max-h-40 overflow-y-auto">
              {watchedFolders.map((folder) => (
                <li key={folder} className="flex items-center justify-between gap-2 rounded-lg border border-line bg-[#1C1C1E] p-3">
                  <span className="text-body text-ink-dim truncate" title={folder}>{folder}</span>
                  <button
                    type="button"
                    onClick={() => onRemoveWatchedFolder(folder)}
                    className="flex h-7 w-7 items-center justify-center rounded-md border border-line text-ink-dim hover:bg-white/[0.07] hover:text-ink-soft"
                    aria-label={`Remove ${folder}`}
                    title="Remove folder"
                  >
                    <FolderMinus size={12} strokeWidth={1.5} />
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <div className="rounded-lg border border-line bg-[#1C1C1E] p-3 text-center">
              <span className="text-body text-ink-faint">No music folders configured</span>
            </div>
          )}

          <div className="mt-1 h-px w-full bg-line" />

          <div className="flex items-center gap-2 text-row-strong text-ink">
            <HardDrive size={14} strokeWidth={1.5} className="text-ink-dim" />
            Metadata Cache
          </div>
          <p className="text-body text-ink-dim">
            Metadata and embedded artwork are cached by file path, size, and
            modified time, so reopening a library does not re-read every audio
            file.
          </p>
          <div className="flex items-center gap-3 text-meta text-ink-faint">
            <span>
              {cacheStats
                ? `${cacheStats.entries} cached ${
                    cacheStats.entries === 1 ? "file" : "files"
                  }`
                : "Cache unavailable"}
            </span>
            {cacheStats ? (
              <>
                <span>•</span>
                <span>{formatBytes(cacheStats.bytes)}</span>
              </>
            ) : null}
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={onRefreshCache}
              className="flex h-9 items-center gap-2 rounded-lg border border-line bg-white/[0.04] px-4 text-body font-medium text-ink-soft hover:bg-white/[0.07]"
            >
              <RefreshCw size={13} strokeWidth={1.5} /> Refresh
            </button>
            <button
              type="button"
              onClick={onClearCache}
              className="flex h-9 items-center gap-2 rounded-lg border border-line px-4 text-body font-medium text-accent-bright hover:bg-accent/10"
            >
              <Trash2 size={13} strokeWidth={1.5} /> Clear Cache
            </button>
          </div>
        </SettingsCard>
      </div>
    </div>
  );
}