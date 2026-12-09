"use client";
import {
  Antenna,
  CalendarPlus,
  Circle,
  LoaderCircle,
  Play,
  Square,
  Wrench,
} from "lucide-react";
import type { RadioModel } from "@/lib/use-radio";
import type { RecordingsModel } from "@/lib/use-recordings";
import { useI18n } from "@/lib/i18n/provider";
import FrequencyInput from "./frequency-input";
import { Select } from "./ui/fields";
import { Button, IconButton } from "./ui/buttons";
export function ReceptionHeader({
  standalone = false,
  radio,
  recordings,
  onSettings,
  onRecord,
  onSchedule,
}: {
  standalone?: boolean;
  radio: RadioModel;
  recordings: RecordingsModel;
  onSettings(): void;
  onRecord(): void;
  onSchedule(): void;
}) {
  const { t } = useI18n();
  const deviceAvailable = radio.devices.some((d) => d.id === radio.device);
  const ownRuns = recordings.ownRuns.filter(
    (run) => run.deviceId === radio.device,
  );
  const recording = ownRuns.length > 0;
  return (
    <section
      className="mb-5 rounded-md bg-white shadow-sm"
      aria-label={t("receptionControls")}
    >
      <div
        data-testid="device-controls"
        className="flex min-w-0 items-center gap-2 p-4 sm:p-5"
      >
        <Antenna
          size={14}
          className="shrink-0 text-slate-400"
          aria-hidden="true"
        />
        <div className="min-w-0 flex-1">
          <Select
            compact
            label={t("device")}
            value={
              radio.devices.some((d) => d.id === radio.device)
                ? radio.device
                : ""
            }
            disabled={radio.active || radio.busy}
            options={
              radio.devices.length
                ? radio.devices.map((d) => ({ value: d.id, label: d.name }))
                : [{ value: "", label: t("noDevice") }]
            }
            onChange={radio.setDevice}
          />
        </div>
      </div>
      <div
        className="border-t border-slate-100 sm:flex sm:items-center sm:justify-between"
        data-testid="frequency-controls"
      >
        <div className="min-w-0 p-4 sm:flex-1 sm:p-5">
          <div className="flex w-fit max-w-full items-center gap-3">
            <FrequencyInput
              frequency={radio.settings.frequency}
              disabled={radio.busy}
              onTune={(frequency) =>
                void radio.configure({ ...radio.settings, frequency })
              }
            />
            <IconButton
              aria-label={t("sourceSettings")}
              title={t("sourceSettings")}
              aria-haspopup="dialog"
              disabled={radio.busy}
              onClick={(event) => {
                event.currentTarget.focus();
                onSettings();
              }}
            >
              <Wrench size={15} />
            </IconButton>
          </div>
        </div>
        <div
          data-testid="reception-actions"
          className="flex shrink-0 flex-nowrap items-center justify-end gap-1 border-t border-slate-100 p-4 min-[360px]:gap-3 sm:border-t-0 sm:p-5 sm:pl-0"
        >
          <Button
            className="h-[38px] shrink-0 whitespace-nowrap max-sm:gap-1 max-sm:[&>svg]:size-3 sm:min-w-24"
            variant="primary"
            disabled={
              radio.busy ||
              (!radio.active && (recordings.busy || !deviceAvailable))
            }
            aria-busy={radio.busy}
            onClick={() => void radio.toggle()}
          >
            {radio.busy ? (
              <LoaderCircle size={14} className="animate-spin" />
            ) : radio.active ? (
              <Square size={14} fill="currentColor" />
            ) : (
              <Play size={14} fill="currentColor" />
            )}
            {t(radio.active ? "stop" : "start")}
          </Button>
          <Button
            variant="record"
            data-testid="recording-control"
            className={`h-[38px] shrink-0 whitespace-nowrap max-sm:gap-1 ${standalone ? "disabled:cursor-not-allowed!" : ""}`}
            data-recording={recording}
            title={t(recording ? "stopRecording" : "recordDialog")}
            aria-label={t(recording ? "stopRecording" : "rec")}
            aria-busy={recordings.busy}
            aria-description={t(
              recording ? "recordingActive" : "recordingIdle",
            )}
            disabled={
              standalone ||
              radio.busy ||
              recordings.busy ||
              !recordings.status ||
              (!recording && !deviceAvailable)
            }
            aria-haspopup={recording ? undefined : "dialog"}
            onClick={(event) => {
              event.currentTarget.focus();
              if (recording) void recordings.stop(ownRuns.map((run) => run.id));
              else onRecord();
            }}
          >
            <Circle size={12} className="fill-current" />
            {t(recording ? "stop" : "rec")}
          </Button>
          <Button
            className={`h-[38px] min-w-0 whitespace-nowrap max-sm:gap-1 max-sm:[&>svg]:size-3 ${standalone ? "disabled:cursor-not-allowed!" : ""}`}
            title={t("createSchedule")}
            disabled={
              standalone || radio.busy || recordings.busy || !recordings.status
            }
            aria-haspopup="dialog"
            onClick={(event) => {
              event.currentTarget.focus();
              onSchedule();
            }}
          >
            <CalendarPlus size={14} className="shrink-0" />
            <span className="min-w-0 truncate">{t("createSchedule")}</span>
          </Button>
        </div>
      </div>
    </section>
  );
}
