import type { ReactNode } from "react";
import type { ArtVariant } from "../types";
import { cx } from "../lib/cx";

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

export function AlbumArt({
  variant,
  coverDataUrl,
  className,
}: {
  variant: ArtVariant;
  coverDataUrl?: string;
  className?: string;
}) {
  return (
    <div className={cx("relative overflow-hidden bg-canvas", className)} aria-hidden="true">
      {coverDataUrl ? (
        <img
          src={coverDataUrl}
          alt=""
          className="absolute inset-0 h-full w-full object-cover"
          loading="lazy"
        />
      ) : (
        art[variant]
      )}
    </div>
  );
}
