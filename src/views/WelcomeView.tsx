import { FolderPlus, Music, Loader2 } from "lucide-react";
import { cx } from "../lib/cx";

interface WelcomeViewProps {
  onImport: () => void;
  importing: boolean;
  scanProgress?: {
    current: number;
    total: number;
    currentFile?: string;
  } | null;
}

export function WelcomeView({ onImport, importing, scanProgress }: WelcomeViewProps) {
  const supportedFormats = ["FLAC", "WAV", "MP3", "M4A", "AAC", "OGG", "OPUS", "ALAC", "AIFF"];

  if (scanProgress) {
    const pct = scanProgress.total > 0 ? (scanProgress.current / scanProgress.total) * 100 : 0;
    return (
      <div className="flex min-h-0 flex-col items-center justify-center gap-6 px-8">
        <div className="flex flex-col items-center gap-4 w-full max-w-md">
          <div className="flex h-12 w-12 items-center justify-center rounded-[16px] bg-accent/10">
            <Loader2 className="h-7 w-7 text-accent-bright animate-spin" />
          </div>
          <div className="text-center">
            <h2 className="text-title text-ink">Scanning Library</h2>
            <p className="mt-1 text-body text-ink-dim">
              {scanProgress.current} / {scanProgress.total} files
            </p>
          </div>
          <div className="w-full rounded-[14px] bg-[#1C1C1E] p-4 border border-line">
            <div className="flex items-center justify-between gap-4 mb-3">
              <span className="text-body text-ink-dim">Scanning</span>
              <span className="text-meta text-ink-faint">{Math.round(pct)}%</span>
            </div>
            <div className="h-2 w-full rounded-full bg-white/[0.04] overflow-hidden">
              <div
                className="h-full rounded-full bg-accent-bright transition-all duration-300"
                style={{ width: `${pct}%` }}
              />
            </div>
            {scanProgress.currentFile && (
              <p className="mt-2 text-micro text-ink-faint truncate">{scanProgress.currentFile}</p>
            )}
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-col items-center justify-center gap-8 px-8">
      <div className="flex flex-col items-center gap-6 w-full max-w-md">
        <div className="flex h-64 w-64 items-center justify-center rounded-[20px] bg-gradient-to-br from-accent/20 to-accent/5">
          <Music className="h-28 w-28 text-accent-bright/60" />
        </div>

        <div className="text-center">
          <h1 className="text-page text-ink">Welcome to FlacBox</h1>
          <p className="mt-2 text-body text-ink-dim">
            A local listening player for your music. No streaming, no accounts — just your files.
          </p>
        </div>

        <div className="w-full rounded-[20px] border border-line bg-[#1C1C1E]/80 p-6 backdrop-blur-[16px]">
          <h3 className="text-section text-ink">Supported Formats</h3>
          <div className="mt-3 flex flex-wrap items-center gap-2">
            {supportedFormats.map((fmt) => (
              <span
                key={fmt}
                className="rounded-full border border-line bg-white/[0.04] px-3 py-1 text-meta font-medium text-ink-soft"
              >
                {fmt}
              </span>
            ))}
          </div>
        </div>

        <div className="w-full max-w-md">
          <button
            type="button"
            onClick={onImport}
            disabled={importing}
            className={cx(
              "flex w-full h-12 items-center justify-center gap-2 rounded-[14px] border border-line bg-white/[0.04] text-body font-semibold text-ink-soft hover:bg-white/[0.07] disabled:opacity-60 transition-colors",
              importing && "cursor-wait"
            )}
          >
            <FolderPlus className="h-5 w-5" />
            {importing ? "Scanning…" : "Import Music Folder"}
          </button>
          <p className="mt-3 text-center text-meta text-ink-faint">
            Select a folder containing your music files. FlacBox will scan recursively
            and build your library.
          </p>
        </div>

        <div className="w-full max-w-md text-center text-meta text-ink-faint">
          <p>Privacy-first • Local-only • No telemetry</p>
        </div>
      </div>
    </div>
  );
}
