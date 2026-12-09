"use client";
import { useId, useState } from "react";
import { useI18n, errorText } from "@/lib/i18n/provider";
import type { RecordingsModel } from "@/lib/use-recordings";
import type { Device } from "@/lib/types";
import {
  nextStart,
  type RecordRequest,
  type Schedule,
  type ScheduleInput,
} from "@/lib/recording-types";
import { useRecordingPreferences } from "@/lib/recording-preferences";
import { Dialog } from "../ui/dialog";
import { Button } from "../ui/buttons";
import { SelectField } from "../ui/fields";
import { FieldLabel } from "../ui/field-label";
import { EncodingFields } from "./encoding-fields";
import { ReceptionSummary } from "./reception-summary";
import { CalendarFields, textInput } from "./calendar-fields";
export function RecordDialog({
  initial,
  devices,
  model,
  onClose,
}: {
  initial: RecordRequest;
  devices: Device[];
  model: RecordingsModel;
  onClose(): void;
}) {
  const { t } = useI18n(),
    [request, setRequest] = useState(() => structuredClone(initial));
  const [requestId] = useState(() => crypto.randomUUID());
  const deviceAvailable = devices.some((d) => d.id === request.deviceId);
  return (
    <Dialog
      wide
      title={t("recordDialog")}
      onClose={onClose}
      footer={t("recordingIndependent")}
    >
      <form
        className="space-y-5"
        onSubmit={async (event) => {
          event.preventDefault();
          if (model.busy || !deviceAvailable) return;
          if (await model.start(request, requestId)) {
            useRecordingPreferences
              .getState()
              .update({ encoding: request.encoding });
            onClose();
          }
        }}
      >
        <EncodingFields
          value={request.encoding}
          disabled={model.busy}
          onChange={(encoding) => setRequest({ ...request, encoding })}
        />
        {model.error ? (
          <p role="alert" className="text-sm text-amber-800">
            {errorText(model.error, t)}
          </p>
        ) : null}
        <div className="flex justify-end">
          <Button
            type="submit"
            variant="primary"
            disabled={model.busy || !deviceAvailable}
          >
            {t("startRecording")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
export function ScheduleDialog({
  initial,
  schedule,
  devices,
  model,
  onClose,
}: {
  initial: RecordRequest;
  schedule?: Schedule;
  devices: Device[];
  model: RecordingsModel;
  onClose(): void;
}) {
  const { t } = useI18n();
  const formId = useId();
  const timezone = model.status?.timezone ?? "UTC";
  const [input, setInput] = useState<ScheduleInput>(() =>
    schedule
      ? JSON.parse(schedule.configuration)
      : {
          requestId: crypto.randomUUID(),
          name: "",
          request: structuredClone(initial),
          revision: null,
          calendar: {
            start: nextStart(timezone),
            frequency: "weekly",
            interval: 1,
            weekdays: [],
            monthDay: null,
            nth: null,
            until: null,
            durationMinutes: 60,
          },
        },
  );
  const request = input.request;
  const validDevice =
    devices.filter((d) => d.id === request.deviceId).length === 1;
  const options = devices.map((d) => ({ value: d.id, label: d.name }));
  if (!validDevice) options.unshift({ value: "", label: t("noDevice") });
  return (
    <Dialog
      wide
      title={t(schedule ? "editSchedule" : "createSchedule")}
      onClose={onClose}
      footer={
        <div className="flex justify-end gap-2">
          <Button type="button" onClick={onClose}>
            {t("cancel")}
          </Button>
          <Button
            type="submit"
            form={formId}
            variant="primary"
            disabled={model.busy || (!schedule && !validDevice)}
          >
            {t("saveSchedule")}
          </Button>
        </div>
      }
    >
      <form
        id={formId}
        className="space-y-5"
        onSubmit={async (event) => {
          event.preventDefault();
          if (model.busy || (!schedule && !validDevice)) return;
          if (await model.save(input, schedule?.id)) onClose();
        }}
      >
        {schedule ? (
          <p className="text-sm leading-relaxed text-slate-500">
            {t("savedReceptionParameters")}
          </p>
        ) : (
          <div className="grid gap-5 sm:grid-cols-2">
            <label className="text-sm text-slate-500">
              <FieldLabel label={t("scheduleName")} required />
              <input
                className={textInput}
                aria-label={t("scheduleName")}
                required
                maxLength={160}
                disabled={model.busy}
                value={input.name}
                onChange={(e) => setInput({ ...input, name: e.target.value })}
              />
            </label>
            <SelectField
              required
              label={t("device")}
              value={validDevice ? request.deviceId : ""}
              options={options}
              disabled={model.busy || devices.length === 0}
              onChange={(deviceId) =>
                setInput({
                  ...input,
                  request: {
                    ...request,
                    deviceId,
                    deviceName:
                      devices.find((d) => d.id === deviceId)?.name ??
                      request.deviceName,
                  },
                })
              }
            />
          </div>
        )}
        <CalendarFields
          value={input.calendar}
          timezone={timezone}
          disabled={model.busy}
          onChange={(calendar) => setInput({ ...input, calendar })}
        />
        {!schedule && (
          <>
            <section
              aria-label={t("encodingSettings")}
              className="border-t border-slate-100 pt-5"
            >
              <EncodingFields
                value={request.encoding}
                disabled={model.busy}
                onChange={(encoding) =>
                  setInput({ ...input, request: { ...request, encoding } })
                }
              />
            </section>
            <ReceptionSummary value={request} />
          </>
        )}
        {model.error ? (
          <p role="alert" className="text-sm text-amber-800">
            {errorText(model.error, t)}
          </p>
        ) : null}
      </form>
    </Dialog>
  );
}
export function DeleteDialog({
  kind,
  model,
  onClose,
  onDelete,
}: {
  kind: "schedule" | "file";
  model: RecordingsModel;
  onClose(): void;
  onDelete(): Promise<boolean>;
}) {
  const { t } = useI18n();
  return (
    <Dialog
      title={t(kind === "schedule" ? "deleteScheduleTitle" : "deleteFileTitle")}
      onClose={onClose}
    >
      <p className="text-sm leading-relaxed text-slate-600">
        {t(kind === "schedule" ? "confirmDeleteSchedule" : "confirmDeleteFile")}
      </p>
      {model.error ? (
        <p role="alert" className="mt-3 text-sm text-amber-800">
          {errorText(model.error, t)}
        </p>
      ) : null}
      <div className="mt-5 flex justify-end gap-2">
        <Button onClick={onClose}>{t("cancel")}</Button>
        <Button
          className="bg-red-800 text-white hover:bg-red-900"
          disabled={model.busy}
          onClick={async () => {
            if (await onDelete()) onClose();
          }}
        >
          {t("delete")}
        </Button>
      </div>
    </Dialog>
  );
}
