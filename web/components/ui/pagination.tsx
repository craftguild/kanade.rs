import { ChevronLeft, ChevronRight } from "lucide-react";
import { useI18n } from "@/lib/i18n/provider";
import { IconButton } from "./buttons";
export function Pagination({
  page,
  total,
  onChange,
}: {
  page: number;
  total: number;
  onChange(page: number): void;
}) {
  const { t } = useI18n(),
    count = Math.max(1, Math.ceil(total / 50));
  const pages = Array.from(
    new Set([
      0,
      count - 1,
      ...[page - 1, page, page + 1].filter((p) => p >= 0 && p < count),
    ]),
  ).sort((a, b) => a - b);
  return (
    <nav
      aria-label={t("pagination")}
      className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 p-5 text-sm text-slate-400"
    >
      <span>
        {t("pageItems", {
          start: total ? page * 50 + 1 : 0,
          end: Math.min((page + 1) * 50, total),
          total,
        })}
      </span>
      <div className="flex items-center gap-1">
        <IconButton
          aria-label={t("previousPage")}
          disabled={page <= 0}
          onClick={() => onChange(page - 1)}
        >
          <ChevronLeft size={14} />
        </IconButton>
        {pages.map((value, i) => (
          <span key={value} className="inline-flex items-center gap-1">
            {i > 0 && pages[i - 1] < value - 1 && (
              <span className="px-1" aria-hidden="true">
                …
              </span>
            )}
            <button
              aria-label={t("pageNumber", { page: value + 1 })}
              aria-current={value === page ? "page" : undefined}
              onClick={() => onChange(value)}
              className={`size-8 rounded-md text-sm outline-none ${value === page ? "bg-violet-50 text-violet-700" : "text-slate-500 hover:bg-slate-100"}`}
            >
              {value + 1}
            </button>
          </span>
        ))}
        <IconButton
          aria-label={t("nextPage")}
          disabled={page >= count - 1}
          onClick={() => onChange(page + 1)}
        >
          <ChevronRight size={14} />
        </IconButton>
      </div>
    </nav>
  );
}
