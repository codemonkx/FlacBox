import {
  closeWindow,
  minimizeWindow,
  toggleMaximizeWindow,
} from "../lib/window";

const controls = [
  {
    label: "Close",
    dot: "bg-window-close",
    action: closeWindow,
  },
  {
    label: "Minimize",
    dot: "bg-window-min",
    action: minimizeWindow,
  },
  {
    label: "Maximize",
    dot: "bg-window-max",
    action: toggleMaximizeWindow,
  },
];

export function WindowControls() {
  return (
    <div className="flex items-center gap-2 pl-2">
      {controls.map(({ label, dot, action }) => (
        <button
          key={label}
          type="button"
          aria-label={label}
          title={label}
          onClick={(event) => {
            event.stopPropagation();
            void action();
          }}
          className="group relative h-3 w-3 rounded-full outline-none after:absolute after:-inset-2 after:content-[''] focus-visible:ring-2 focus-visible:ring-white/60"
        >
          <span
            className={`block h-3 w-3 rounded-full ${dot} transition group-hover:brightness-110`}
          />
        </button>
      ))}
    </div>
  );
}
