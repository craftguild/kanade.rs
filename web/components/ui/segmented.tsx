import { useI18n } from "@/lib/i18n/provider";
import type { View } from "@/lib/recording-types";
import { CalendarClock, FileMusic, Headphones } from "lucide-react";
const views: View[] = ["listen", "schedules", "recordings"];
const icons = {
  listen: Headphones,
  schedules: CalendarClock,
  recordings: FileMusic,
};
export function Segmented({
  standalone = false,
  value,
  onChange,
}: {
  standalone?: boolean;
  value: View;
  onChange(value: View): void;
}) {
  const { t } = useI18n();
  const available = standalone ? (["listen"] as View[]) : views;
  return (
    <div
      role="tablist"
      aria-label={t("workspaceView")}
      className="inline-flex min-w-0 max-w-full items-center gap-1 rounded-md bg-slate-100 p-1"
    >
      {views.map((view) => {
        const Icon = icons[view];
        const label = t(
          view === "listen"
            ? "listenView"
            : view === "schedules"
              ? "schedulesView"
              : "recordingsView",
        );
        return (
          <button
            key={view}
            role="tab"
            disabled={!available.includes(view)}
            id={`view-${view}`}
            aria-controls={`panel-${view}`}
            aria-selected={value === view}
            tabIndex={value === view ? 0 : -1}
            title={label}
            className={`inline-flex h-8 ${view === "listen" ? "shrink-0" : "min-w-0"} items-center gap-1 whitespace-nowrap rounded-md px-1.5 text-sm font-normal outline-none transition-colors disabled:cursor-not-allowed disabled:opacity-50 sm:gap-2 sm:px-3 ${value === view ? "bg-white text-violet-700 shadow-sm" : "text-slate-500 hover:text-violet-700"}`}
            onClick={() => onChange(view)}
            onKeyDown={(event) => {
              const index = available.indexOf(view);
              let next = index;
              if (event.key === "ArrowRight")
                next = (index + 1) % available.length;
              else if (event.key === "ArrowLeft")
                next = (index + available.length - 1) % available.length;
              else if (event.key === "Home") next = 0;
              else if (event.key === "End") next = available.length - 1;
              else return;
              event.preventDefault();
              onChange(available[next]);
              document.getElementById(`view-${available[next]}`)?.focus();
            }}
          >
            <Icon aria-hidden="true" className="size-3.5 shrink-0" />
            <span className="min-w-0 truncate">{label}</span>
          </button>
        );
      })}
    </div>
  );
}
