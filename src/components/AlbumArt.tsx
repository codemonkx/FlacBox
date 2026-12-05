import type { ReactNode } from "react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ArtVariant } from "../types";
import { cx } from "../lib/cx";
import { isTauri } from "../lib/window";
import { extractAlbumCover } from "../lib/library";
import { convertFileSrc } from "@tauri-apps/api/core";

const art: Record<ArtVariant, ReactNode> = {
  sunset: (
    <div className="absolute inset-0" style={{ background: "#0e1324" }}>
      <div
        className="absolute left-[17%] top-[12%] h-[62%] w-[62%] rounded-full"
        style={{
          background:
            "radial-gradient(circle at 50% 45%, #2a0b18 0 34%, #ff2d55 34% 62%, #ff5477 62% 100%)",
        }}
      />
      <div
        className="absolute inset-x-0 bottom-0 h-[30%]"
        style={{
          background:
            "repeating-linear-gradient(0deg, rgba(30,27,75,0.95) 0 16%, rgba(14,19,36,0.35) 16% 32%)",
        }}
      />
    </div>
  ),
  blonde: (
    <div className="absolute inset-0" style={{ background: "#f5f5f5" }}>
      <div className="absolute inset-[19%] rounded-[18%] bg-[#163d34]">
        <div className="absolute left-1/2 top-1/2 h-[38%] w-[38%] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#34d399]" />
      </div>
    </div>
  ),
  currents: (
    <div className="absolute inset-0" style={{ background: "#25193e" }}>
      <div className="absolute left-[26%] top-[28%] h-[66%] w-[66%] rounded-full bg-[#5e5ce6]" />
      <div className="absolute left-[38%] top-[40%] h-[44%] w-[44%] rounded-full bg-[#bf5af2]" />
      <div className="absolute left-[15%] top-[18%] h-[24%] w-[24%] rounded-full bg-[#ff375f]" />
    </div>
  ),
  "after-hours": (
    <div className="absolute inset-0" style={{ background: "#0b0b0c" }}>
      <div className="absolute left-1/2 top-1/2 h-[64%] w-[64%] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#fa243c]">
        <div className="absolute inset-[22%] rounded-full bg-[#0b0b0c]" />
        <div className="absolute left-1/2 top-1/2 h-[22%] w-[22%] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#fbbf24]" />
      </div>
    </div>
  ),
  orange: (
    <div className="absolute inset-0" style={{ background: "#f97316" }}>
      <div className="absolute left-1/2 top-1/2 h-[20%] w-[46%] -translate-x-1/2 -translate-y-1/2 rounded-full bg-white" />
    </div>
  ),
  spaces: (
    <div
      className="absolute inset-0"
      style={{
        background: "linear-gradient(145deg, #1d4ed8 0%, #2563eb 45%, #0f172a 100%)",
      }}
    >
      <div className="absolute left-[22%] top-[22%] h-[48%] w-[52%] rounded-full bg-[#2563eb]/80" />
      <div className="absolute left-[52%] top-[52%] h-[38%] w-[42%] rounded-full bg-[#2dd4bf]/80" />
    </div>
  ),
  violet: (
    <div
      className="absolute inset-0"
      style={{ background: "linear-gradient(145deg, #6d28d9, #3b0764)" }}
    >
      <div className="absolute left-1/2 top-1/2 h-[44%] w-[44%] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#a78bfa]/80" />
    </div>
  ),
  gold: (
    <div
      className="absolute inset-0"
      style={{ background: "linear-gradient(145deg, #fbbf24, #b45309)" }}
    >
      <div className="absolute inset-[24%] rounded-md bg-[#fde68a]/70" />
    </div>
  ),
  mint: (
    <div
      className="absolute inset-0"
      style={{ background: "linear-gradient(145deg, #10b981, #065f46)" }}
    >
      <div className="absolute left-1/2 top-1/2 h-[42%] w-[42%] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#a7f3d0]/80" />
    </div>
  ),
  ember: (
    <div
      className="absolute inset-0"
      style={{ background: "linear-gradient(145deg, #ef4444, #7f1d1d)" }}
    >
      <div className="absolute inset-[26%] rounded-full border-[3px] border-white/50" />
    </div>
  ),
  ocean: (
    <div
      className="absolute inset-0"
      style={{ background: "linear-gradient(145deg, #0284c7, #0c4a6e)" }}
    >
      <div className="absolute left-[18%] top-[26%] h-[52%] w-[52%] rounded-full bg-[#7dd3fc]/60" />
    </div>
  ),
};

function albumCacheKey(album: string, highRes: boolean): string {
  const base = album.trim().toLowerCase() || "unknown album";
  return highRes ? `${base}::640` : `${base}::180`;
}

/// Resolved thumbnails (including misses) so a remount never re-invokes IPC.
const coverCache = new Map<string, string | null>();
/// One in-flight request per album, so a grid of cards only extracts once.
const coverRequests = new Map<string, Promise<string | null>>();

/// Cover extraction decodes the full-size embedded image, so cap how many run
/// at once — a grid of newly imported albums must not spike the CPU.
const MAX_COVER_JOBS = 4;
let activeCoverJobs = 0;
const coverJobs: Array<() => void> = [];

/// Shared passive scroll tracker: defer cover extraction IPC until scrolling pauses (150ms).
let isScrolling = false;
let scrollIdleTimer: number | null = null;
const scrollIdleWaiters = new Set<() => void>();
let scrollListenerAttached = false;

function ensureScrollListener() {
  if (scrollListenerAttached || typeof window === "undefined") return;
  scrollListenerAttached = true;
  window.addEventListener(
    "scroll",
    () => {
      isScrolling = true;
      if (scrollIdleTimer !== null) {
        window.clearTimeout(scrollIdleTimer);
      }
      scrollIdleTimer = window.setTimeout(() => {
        isScrolling = false;
        scrollIdleTimer = null;
        const waiters = Array.from(scrollIdleWaiters);
        scrollIdleWaiters.clear();
        for (const fn of waiters) fn();
      }, 150);
    },
    { capture: true, passive: true },
  );
}

function whenScrollIdle(cb: () => void): () => void {
  ensureScrollListener();
  if (!isScrolling) {
    cb();
    return () => {};
  }
  scrollIdleWaiters.add(cb);
  return () => {
    scrollIdleWaiters.delete(cb);
  };
}

function runCoverJob<T>(job: () => Promise<T>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const start = () => {
      activeCoverJobs += 1;
      job()
        .then(resolve, reject)
        .finally(() => {
          activeCoverJobs -= 1;
          coverJobs.shift()?.();
        });
    };
    if (activeCoverJobs < MAX_COVER_JOBS) start();
    else coverJobs.push(start);
  });
}

function requestAlbumCover(album: string, highRes: boolean): Promise<string | null> {
  const key = albumCacheKey(album, highRes);
  if (coverCache.has(key)) return Promise.resolve(coverCache.get(key) ?? null);
  const pending = coverRequests.get(key);
  if (pending) return pending;

  const request = runCoverJob(() => extractAlbumCover(album, highRes))
    .then((path) => {
      coverCache.set(key, path);
      return path;
    })
    .catch(() => null)
    .finally(() => {
      coverRequests.delete(key);
    });
  coverRequests.set(key, request);
  return request;
}

export function AlbumArt({
  variant,
  coverFile,
  album,
  className,
  loading = "lazy",
  decoding = "async",
  size = "grid",
}: {
  variant: ArtVariant;
  /// Absolute path to a cached thumbnail (see library.rs), or null.
  coverFile?: string | null;
  /// Album title used to lazily extract a cover the first time it is visible.
  album?: string | null;
  className?: string;
  loading?: "lazy" | "eager";
  decoding?: "async" | "sync";
  size?: "grid" | "large";
}) {
  const highRes = size === "large";
  const [resolved, setResolved] = useState<string | null>(coverFile ?? null);
  const [imgError, setImgError] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    setResolved(coverFile ?? null);
    setImgError(false);
  }, [coverFile]);

  useEffect(() => {
    if (!isTauri || !album || !album.trim()) return;
    if (highRes) {
      if (resolved && resolved.endsWith("_640.jpg")) return;
    } else if (resolved) {
      return;
    }
    const target = containerRef.current;
    if (!target) return;

    let cancelled = false;
    let timer: number | undefined;
    let cancelScrollWait: (() => void) | undefined;
    const load = () => {
      // Delay cover extraction 300 ms so WebKitGTK completes initial paint first,
      // and wait until active scrolling pauses before firing IPC.
      timer = window.setTimeout(() => {
        if (cancelled) return;
        cancelScrollWait = whenScrollIdle(() => {
          if (cancelled) return;
          void requestAlbumCover(album, highRes).then((path) => {
            if (!cancelled && path) {
              setImgError(false);
              setResolved(path);
            }
          });
        });
      }, 300);
    };

    // Fall back to an immediate request where IntersectionObserver is absent.
    if (typeof IntersectionObserver === "undefined") {
      load();
      return () => {
        cancelled = true;
        if (timer !== undefined) window.clearTimeout(timer);
        cancelScrollWait?.();
      };
    }

    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        observer.disconnect();
        load();
      },
      { rootMargin: "300px" },
    );
    observer.observe(target);
    return () => {
      cancelled = true;
      if (timer !== undefined) window.clearTimeout(timer);
      cancelScrollWait?.();
      observer.disconnect();
    };
  }, [album, highRes, resolved]);

  const src = useMemo(() => {
    if (!resolved || !isTauri) return undefined;
    try {
      // Convert an absolute app_data_dir file to an asset:// URL for the WebView.
      return convertFileSrc(resolved);
    } catch {
      return undefined;
    }
  }, [resolved]);

  return (
    <div
      ref={containerRef}
      className={cx("relative bg-canvas", className)}
      aria-hidden="true"
    >
      {src && !imgError ? (
        <img
          src={src}
          alt=""
          onError={() => setImgError(true)}
          className="h-full w-full rounded-md object-cover"
          loading={loading}
          decoding={decoding}
        />
      ) : (
        <div className="relative h-full w-full overflow-hidden rounded-md">
          {art[variant]}
        </div>
      )}
    </div>
  );
}
