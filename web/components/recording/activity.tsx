"use client";
import { useState } from "react";
import { useI18n, errorText } from "@/lib/i18n/provider";
import { formatFrequency } from "@/lib/frequency";
import { timestamp } from "@/lib/recording-types";
import type { RecordingsModel } from "@/lib/use-recordings";
import { Dialog } from "../ui/dialog";
import { Button } from "../ui/buttons";

export function RecordingActivity({
  model,
  disabled = false,
}: {
  model: RecordingsModel;
  disabled?: boolean;
}) {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const runs = model.status?.activeRuns ?? [];
  const recording = runs.length > 0;
  return (
    <>
      <button
        type="button"
        disabled={disabled}
        data-testid="recording-activity"
        data-recording={recording}
        aria-label={t("recordingActivity")}
        aria-description={t(recording ? "recordingActive" : "recordingIdle")}
        aria-haspopup={recording ? "dialog" : undefined}
        aria-disabled={!recording}
        className={`inline-flex h-8 shrink-0 items-center gap-2.5 rounded-md px-1 text-sm outline-none disabled:cursor-not-allowed disabled:opacity-50 ${recording ? "text-red-700" : "text-slate-600"}`}
        onClick={(event) => {
          if (!recording) return;
          event.currentTarget.focus();
          setOpen(true);
        }}
      >
        <span
          aria-hidden="true"
          className={`relative inline-flex size-[9px] shrink-0 ${recording ? "" : "text-slate-400"}`}
        >
          {recording && (
            <span className="absolute inline-flex size-full animate-ping rounded-full bg-current opacity-75 motion-reduce:animate-none" />
          )}
          <span className="relative inline-flex size-full rounded-full bg-current" />
        </span>
        {t("rec")}
      </button>
      {open && (
        <Dialog
          wide
          title={t("currentRecordings")}
          onClose={() => setOpen(false)}
          footer={t("stopScheduledNotice")}
        >
          {model.error ? (
            <p role="alert" className="mb-4 text-sm text-amber-800">
              {errorText(model.error, t)}
            </p>
          ) : null}
          {!runs.length && (
            <p className="text-sm text-slate-400">{t("noActiveRecordings")}</p>
          )}
          <div className="divide-y divide-slate-100">
            {runs.map((run) => (
              <div
                key={run.id}
                data-testid="active-recording"
                data-run-id={run.id}
                className="flex items-center justify-between gap-4 py-4 first:pt-0 last:pb-0"
              >
                <div className="min-w-0 text-sm text-slate-600">
                  <p className="truncate">
                    {run.scheduleName ?? t("manualRecording")}
                  </p>
                  <p className="mt-1 truncate text-slate-400">
                    {run.deviceName}
                  </p>
                  <p className="mt-1 tabular-nums">
                    {formatFrequency(run.frequency)} Hz
                  </p>
                  {run.plannedEnd && (
                    <p className="mt-1 text-sm text-slate-400">
                      {timestamp(
                        run.plannedEnd,
                        model.status?.timezone ?? "UTC",
                      )}
                    </p>
                  )}
                </div>
                <Button
                  variant="record"
                  className="h-[38px] shrink-0"
                  aria-label={t("stopRecording")}
                  disabled={model.busy}
                  onClick={() => void model.stop([run.id])}
                >
                  {t("stop")}
                </Button>
              </div>
            ))}
          </div>
        </Dialog>
      )}
    </>
  );
}
