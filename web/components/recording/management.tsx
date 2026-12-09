"use client";
import { useState } from "react";
import { Download, Pencil, Trash2 } from "lucide-react";
import type { RecordingsModel } from "@/lib/use-recordings";
import type { Schedule } from "@/lib/recording-types";
import { RecordingFormat, timestamp } from "@/lib/recording-types";
import { useI18n } from "@/lib/i18n/provider";
import { formatFrequency } from "@/lib/frequency";
import { IconButton } from "../ui/buttons";
import { Pagination } from "../ui/pagination";
import { DeleteDialog } from "./dialogs";
const cell = "whitespace-nowrap px-5 py-4 text-left text-sm font-normal";
export function ScheduleManagement({
  model,
  onEdit,
}: {
  model: RecordingsModel;
  onEdit(schedule: Schedule): void;
}) {
  const { t } = useI18n(),
    [deleting, setDeleting] = useState<string | null>(null);
  const page = model.schedules;
  return (
    <section
      className="rounded-md bg-white shadow-sm"
      aria-label={t("schedulesView")}
    >
      <header className="flex items-center justify-between gap-3 p-5">
        <h2 className="font-semibold">{t("schedulesView")}</h2>
      </header>
      <div className="overflow-x-auto">
        <table className="w-full min-w-[580px] border-collapse text-slate-600">
          <thead className="border-y border-slate-100 bg-gray-50 text-slate-400">
            <tr>
              {[
                t("columnName"),
                t("columnDevice"),
                t("nextRecording"),
                t("lastRecording"),
                "",
              ].map((name, i) => (
                <th className={cell} key={i}>
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {page.items.map((item) => (
              <tr key={item.id}>
                <td className={cell}>
                  <p>{item.name}</p>
                  {item.status === "needs_attention" && (
                    <p className="mt-1 text-sm text-amber-700">
                      {t("needsAttention")}
                    </p>
                  )}
                  {item.error && (
                    <p className="mt-1 text-sm leading-relaxed text-amber-700">
                      {item.error}
                    </p>
                  )}
                </td>
                <td className={cell}>{item.deviceName}</td>
                <td className={cell}>
                  {timestamp(item.nextStartAt, model.status?.timezone ?? "UTC")}
                </td>
                <td className={cell}>
                  {item.recording ? (
                    <span className="text-red-800">{t("recordingActive")}</span>
                  ) : (
                    timestamp(item.lastEndedAt, model.status?.timezone ?? "UTC")
                  )}
                </td>
                <td className={cell}>
                  <div className="flex justify-end gap-1">
                    <IconButton
                      aria-label={`${t("edit")} ${item.name}`}
                      disabled={model.busy}
                      onClick={() => onEdit(item)}
                    >
                      <Pencil size={14} />
                    </IconButton>
                    <IconButton
                      aria-label={`${t("delete")} ${item.name}`}
                      disabled={model.busy}
                      onClick={() => setDeleting(item.id)}
                    >
                      <Trash2 size={14} />
                    </IconButton>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!page.items.length && (
        <p className="p-5 text-sm text-slate-400">{t("noSchedules")}</p>
      )}
      <Pagination
        page={page.page}
        total={page.total}
        onChange={model.setSchedulePage}
      />
      {deleting && (
        <DeleteDialog
          kind="schedule"
          model={model}
          onClose={() => setDeleting(null)}
          onDelete={() => model.deleteSchedule(deleting)}
        />
      )}
    </section>
  );
}
export function RecordingManagement({ model }: { model: RecordingsModel }) {
  const { t } = useI18n(),
    [deleting, setDeleting] = useState<string | null>(null);
  const page = model.files;
  return (
    <section
      className="rounded-md bg-white shadow-sm"
      aria-label={t("recordingsView")}
    >
      <header className="p-5">
        <h2 className="font-semibold">{t("recordingsView")}</h2>
      </header>
      <div className="overflow-x-auto">
        <table className="w-full min-w-[760px] border-collapse text-slate-600">
          <thead className="border-y border-slate-100 bg-gray-50 text-slate-400">
            <tr>
              {[
                t("startedAt"),
                t("columnFrequency"),
                t("length"),
                t("format"),
                t("columnDevice"),
                t("schedule"),
                "",
              ].map((name, i) => (
                <th className={cell} key={i}>
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {page.items.map((item) => (
              <tr key={item.id}>
                <td className={cell}>
                  {timestamp(item.startedAt, model.status?.timezone ?? "UTC")}
                  {(item.state === "deleting" ||
                    item.state === "incomplete") && (
                    <p className="mt-1 text-sm text-slate-400">
                      {t(
                        item.state === "deleting"
                          ? "deletionPending"
                          : "incomplete",
                      )}
                    </p>
                  )}
                  {item.error && (
                    <p className="mt-1 text-sm text-amber-700">{item.error}</p>
                  )}
                </td>
                <td className={cell}>{formatFrequency(item.frequency)} Hz</td>
                <td className={cell}>
                  {item.state === "writing" ? (
                    <span className="text-red-800">{t("recordingActive")}</span>
                  ) : (
                    duration(item.duration)
                  )}
                </td>
                <td className={cell}>
                  {item.format === RecordingFormat.Iq
                    ? t("iqRaw")
                    : item.format}
                </td>
                <td className={cell}>{item.deviceName}</td>
                <td className={cell}>
                  {item.scheduleName ?? t("manualRecording")}
                </td>
                <td className={cell}>
                  <div className="flex justify-end gap-1">
                    {item.state === "ready" && (
                      <a
                        className="inline-flex size-8 items-center justify-center rounded-md text-slate-400 hover:bg-violet-50 hover:text-violet-600 outline-none"
                        href={`/recordings/${item.id}/download`}
                        download
                        aria-label={t("download")}
                      >
                        <Download size={14} />
                      </a>
                    )}
                    <IconButton
                      aria-label={t("delete")}
                      disabled={model.busy || item.state === "writing"}
                      onClick={() => setDeleting(item.id)}
                    >
                      <Trash2 size={14} />
                    </IconButton>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!page.items.length && (
        <p className="p-5 text-sm text-slate-400">{t("noRecordings")}</p>
      )}
      <Pagination
        page={page.page}
        total={page.total}
        onChange={model.setFilePage}
      />
      {deleting && (
        <DeleteDialog
          kind="file"
          model={model}
          onClose={() => setDeleting(null)}
          onDelete={() => model.deleteFile(deleting)}
        />
      )}
    </section>
  );
}
function duration(seconds: number) {
  const value = Math.round(seconds);
  return (
    `${Math.floor(value / 3600)
      .toString()
      .padStart(2, "0")}:${Math.floor(value / 60) % 60}`.replace(
      /:(\d)$/,
      ":0$1",
    ) + `:${(value % 60).toString().padStart(2, "0")}`
  );
}
