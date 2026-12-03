import { cx } from "../lib/cx";

export function Equalizer({
  className,
  animated = true,
}: {
  className?: string;
  animated?: boolean;
}) {
  return (
    <div
      className={cx("flex h-3.5 items-end gap-0.5", className)}
      aria-hidden="true"
    >
      {[7, 14, 10].map((height, index) => (
        <span
          key={index}
          className="eq-bar w-0.5 rounded-full bg-accent-bright"
          style={{ height, animation: animated ? undefined : "none" }}
        />
      ))}
    </div>
  );
}
