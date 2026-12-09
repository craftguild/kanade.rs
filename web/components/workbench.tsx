"use client";
import { useEffect, useState } from "react";
import { X } from "lucide-react";
import { useRadio } from "@/lib/use-radio";
import { formatFrequency } from "@/lib/frequency";
import { errorText, useI18n } from "@/lib/i18n/provider";
import Controls from "./controls";
import SourceDialog from "./source-dialog";
import Spectrum from "./spectrum";
import AudioLevels from "./audio-levels";
import { ReceptionHeader } from "./reception-header";
import { Segmented } from "./ui/segmented";
import { useRecordingPreferences } from "@/lib/recording-preferences";
import { useRecordings } from "@/lib/use-recordings";
import {
  recordingRequest,
  timestamp,
  type Schedule,
} from "@/lib/recording-types";
import { RecordDialog, ScheduleDialog } from "./recording/dialogs";
import { RecordingActivity } from "./recording/activity";
import {
  ScheduleManagement,
  RecordingManagement,
} from "./recording/management";

export default function Workbench({
  standalone = false,
}: {
  standalone?: boolean;
}) {
  const radio = useRadio(standalone),
    { t } = useI18n();
  const [sourceOpen, setSourceOpen] = useState(false);
  const [recordOpen, setRecordOpen] = useState(false);
  const [editing, setEditing] = useState<Schedule | null | undefined>(
    undefined,
  );
  const preferences = useRecordingPreferences();
  const view = standalone ? "listen" : preferences.view;
  const recordings = useRecordings(view, !standalone);
  useEffect(() => {
    void useRecordingPreferences.persist.rehydrate();
  }, []);
  const initial = recordingRequest(
    radio.device,
    radio.devices.find((d) => d.id === radio.device)?.name ?? radio.device,
    radio.settings,
    radio.status ?? radio.source,
    preferences.encoding,
  );
  const deadline = recordings.status?.activeRuns.find(
    (r) => r.deviceId === radio.device && !r.scheduleName && r.plannedEnd,
  )?.plannedEnd;
  const active = radio.active;
  const tune = (frequency: number, center = false) =>
    void radio.configure({ ...radio.settings, frequency }, center);
  return (
    <main className="mx-auto max-w-[1440px] px-4 py-5 md:px-8">
      <title>{`kanade.rs ･ ${formatFrequency(radio.settings.frequency)} Hz`}</title>
      <h1 className="sr-only">{t("receiver")}</h1>
      <div className="mb-5 flex min-w-0 items-center justify-between gap-2 sm:gap-3">
        <Segmented
          standalone={standalone}
          value={view}
          onChange={(view) => preferences.update({ view })}
        />
        <RecordingActivity model={recordings} disabled={standalone} />
      </div>
      {!!recordings.error && (
        <div
          role="alert"
          className="mb-4 flex items-start justify-between gap-3 rounded-md border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900"
        >
          <span>{errorText(recordings.error, t)}</span>
          <button
            aria-label={t("closeError")}
            className="outline-none"
            onClick={recordings.dismissError}
          >
            <X size={15} />
          </button>
        </div>
      )}
      {!!radio.error && (
        <div
          role="alert"
          data-testid="receiver-error"
          className="mb-4 flex items-start justify-between gap-3 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900"
        >
          <span>{errorText(radio.error, t)}</span>
          <button
            className="outline-none"
            aria-label={t("closeError")}
            onClick={radio.dismissError}
          >
            <X size={15} />
          </button>
        </div>
      )}
      <div
        role="tabpanel"
        id="panel-listen"
        aria-labelledby="view-listen"
        hidden={view !== "listen"}
      >
        <ReceptionHeader
          standalone={standalone}
          radio={radio}
          recordings={recordings}
          onSettings={() => setSourceOpen(true)}
          onRecord={() => setRecordOpen(true)}
          onSchedule={() => setEditing(null)}
        />
        {radio.status?.suspensionReason && (
          <p
            role="status"
            className="mb-4 rounded-md border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900"
          >
            {radio.status.suspensionReason}
          </p>
        )}
        {deadline && (
          <p
            role="status"
            className="mb-4 rounded-md border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900"
          >
            {t("recordingDeadline", {
              time: timestamp(deadline, recordings.status?.timezone ?? "UTC"),
            })}
          </p>
        )}
        <div className="grid items-start gap-5 sm:grid-cols-3">
          <div
            data-testid="reception-displays"
            className="min-w-0 space-y-4 sm:order-2 sm:col-span-2"
          >
            <AudioLevels
              read={radio.readAudioLevels}
              audioDrops={radio.metrics?.audioDrops ?? 0}
            />
            <Spectrum
              metrics={radio.metrics}
              frequency={radio.settings.frequency}
              bandwidth={radio.settings.bandwidth}
              active={active}
              onTune={(frequency) => tune(frequency, true)}
              onCenter={() => void radio.center()}
              busy={radio.busy}
            />
            <div
              data-testid="signal-metrics"
              className="grid grid-cols-3 gap-3"
            >
              <Metric
                label={t("signal")}
                value={radio.metrics ? radio.metrics.signal.toFixed(1) : "—"}
                unit="dBFS"
              />
              <Metric
                label={t("audio")}
                value={
                  radio.settings.mode === "raw"
                    ? t("rawStatus")
                    : radio.metrics?.stereo
                      ? t("stereoStatus")
                      : radio.metrics
                        ? t("monoStatus")
                        : "—"
                }
                unit={active ? "" : t("standby")}
              />
              <Metric
                label={t("iqDrops")}
                value={String(radio.status?.droppedBlocks ?? 0)}
                unit=""
                id="iq-drops"
                warning={(radio.status?.droppedBlocks ?? 0) > 0}
              />
            </div>
          </div>
          <section
            aria-label={t("receiverSettings")}
            data-testid="receiver-settings"
            className="min-w-0 rounded-md bg-white p-5 shadow-sm sm:order-1"
          >
            <Controls radio={radio} />
          </section>
        </div>
      </div>
      {view === "schedules" && (
        <div
          role="tabpanel"
          id="panel-schedules"
          aria-labelledby="view-schedules"
        >
          <ScheduleManagement model={recordings} onEdit={setEditing} />
        </div>
      )}
      {view === "recordings" && (
        <div
          role="tabpanel"
          id="panel-recordings"
          aria-labelledby="view-recordings"
        >
          <RecordingManagement model={recordings} />
        </div>
      )}
      {recordOpen && (
        <RecordDialog
          initial={initial}
          devices={radio.devices}
          model={recordings}
          onClose={() => setRecordOpen(false)}
        />
      )}
      {editing !== undefined && (
        <ScheduleDialog
          initial={initial}
          schedule={editing ?? undefined}
          devices={radio.devices}
          model={recordings}
          onClose={() => setEditing(undefined)}
        />
      )}
      {sourceOpen && (
        <SourceDialog
          radio={radio}
          locked={recordings.status?.activeRuns.some(
            (r) => r.deviceId === radio.device,
          )}
          onClose={() => setSourceOpen(false)}
        />
      )}
    </main>
  );
}
function Metric({
  label,
  value,
  unit,
  id,
  warning = false,
}: {
  label: string;
  value: string;
  unit: string;
  id?: string;
  warning?: boolean;
}) {
  return (
    <div
      data-testid={id}
      data-value={value}
      className="min-w-0 rounded-md bg-white shadow-sm p-3"
    >
      <p className="text-sm font-medium uppercase tracking-wider text-slate-400">
        {label}
      </p>
      <p
        className={
          "mt-2 text-base " + (warning ? "text-amber-600" : "text-slate-700")
        }
      >
        <span>{value}</span>
        <span className="ml-1.5 text-sm text-slate-400">{unit}</span>
      </p>
    </div>
  );
}
