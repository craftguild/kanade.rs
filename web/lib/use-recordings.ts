"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import { createClient } from "graphql-ws";
import { graphql } from "./client";
import { recordingApi } from "./recording-api";
import { useRecordingSession } from "./recording-session";
import {
  statusFields,
  type Page,
  type RecordRequest,
  type RecordingFile,
  type RecordingStatus,
  type Schedule,
  type ScheduleInput,
  type View,
} from "./recording-types";
export function useRecordings(view: View, enabled = true) {
  const requestIds = useRecordingSession((session) => session.requestIds);
  const [status, setStatus] = useState<RecordingStatus | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const [schedulePage, setSchedulePage] = useState(0),
    [filePage, setFilePage] = useState(0);
  const [schedules, setSchedules] = useState<Page<Schedule>>({
    page: 0,
    total: 0,
    items: [],
  });
  const [files, setFiles] = useState<Page<RecordingFile>>({
    page: 0,
    total: 0,
    items: [],
  });
  const operation = useRef(false);
  const seenWarning = useRef("");
  const refresh = useRef<(() => void) | null>(null);
  useEffect(() => {
    if (!enabled) return;
    void useRecordingSession.persist.rehydrate();
    let lastFailureId: string | null | undefined;
    const client = createClient({
      url: `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}/graphql`,
      retryAttempts: 3,
      on: { connected: () => setStatus(null) },
    });
    const cancel = client.subscribe<{ recordingEvents: RecordingStatus }>(
      { query: `subscription { recordingEvents { ${statusFields} } }` },
      {
        next: (result) => {
          if (result.errors?.length)
            setError(
              new Error(result.errors.map((e) => e.message).join(" / ")),
            );
          else if (result.data) {
            const failure = result.data.recordingEvents.lastFailure;
            const warning = result.data.recordingEvents.scheduleWarning;
            const notices: string[] = [];
            if (
              failure?.error &&
              lastFailureId !== undefined &&
              lastFailureId !== failure.id
            ) {
              notices.push(failure.error);
            }
            lastFailureId = failure?.id ?? null;
            if (warning && seenWarning.current !== warning)
              notices.push(warning);
            seenWarning.current = warning ?? "";
            if (notices.length) setError(new Error(notices.join(" / ")));
            setStatus((current) =>
              !current ||
              result.data!.recordingEvents.revision >= current.revision
                ? result.data!.recordingEvents
                : current,
            );
          }
        },
        error: (error) =>
          setError(
            error instanceof Error
              ? error
              : new Error("Recording status connection failed"),
          ),
        complete: () => {},
      },
    );
    return () => {
      cancel();
      void client.dispose();
    };
  }, [enabled]);
  useEffect(() => {
    if (!enabled || view === "listen") return;
    let current = true,
      loading = false,
      pending = false;
    const load = async () => {
      if (!current) return;
      if (loading) {
        pending = true;
        return;
      }
      loading = true;
      try {
        if (view === "schedules") {
          const result = await recordingApi.RecordingSchedules({
            page: schedulePage,
          });
          if (current) {
            setSchedules(result.recordingSchedules);
            if (result.recordingSchedules.page !== schedulePage)
              setSchedulePage(result.recordingSchedules.page);
          }
        } else {
          const result = await recordingApi.RecordedFiles({ page: filePage });
          if (current) {
            setFiles(result.recordings);
            if (result.recordings.page !== filePage)
              setFilePage(result.recordings.page);
          }
        }
      } catch (error) {
        if (current) setError(error);
      } finally {
        loading = false;
        if (pending && current) {
          pending = false;
          void load();
        }
      }
    };
    refresh.current = () => void load();
    void load();
    return () => {
      current = false;
      refresh.current = null;
    };
  }, [view, schedulePage, filePage, enabled]);
  useEffect(() => {
    refresh.current?.();
  }, [status?.revision, revision]);
  const action = useCallback(async (task: () => Promise<unknown>) => {
    if (operation.current) return false;
    operation.current = true;
    setBusy(true);
    setError(null);
    try {
      await task();
      setRevision((r) => r + 1);
      return true;
    } catch (error) {
      setError(error);
      return false;
    } finally {
      operation.current = false;
      setBusy(false);
    }
  }, []);
  return {
    status,
    ownRuns:
      status?.activeRuns.filter(
        (run) =>
          run.clientRequestId !== null &&
          requestIds.includes(run.clientRequestId),
      ) ?? [],
    error,
    busy,
    schedules,
    files,
    setSchedulePage,
    setFilePage,
    dismissError: () => setError(null),
    start: (request: RecordRequest, requestId: string) =>
      action(async () => {
        useRecordingSession.getState().remember(requestId);
        await recordingApi.StartRecording({
          configuration: request,
          requestId,
        });
      }),
    stop: (ids: readonly string[]) =>
      action(async () => {
        const results = await Promise.allSettled(
          ids.map((id) =>
            graphql("mutation($id:String!){stopRecording(id:$id)}", { id }),
          ),
        );
        const failures = results.filter(
          (result) => result.status === "rejected",
        );
        if (failures.length) {
          throw new Error(
            failures
              .map((failure) =>
                failure.reason instanceof Error
                  ? failure.reason.message
                  : String(failure.reason),
              )
              .join(" / "),
          );
        }
      }),
    save: (input: ScheduleInput, id?: string) =>
      action(() => {
        const configuration = { ...input, requestId: input.requestId ?? null };
        return id
          ? recordingApi.UpdateRecordingSchedule({ id, configuration })
          : recordingApi.CreateRecordingSchedule({ configuration });
      }),
    deleteSchedule: (id: string) =>
      action(() =>
        graphql("mutation($id:String!){deleteRecordingSchedule(id:$id)}", {
          id,
        }),
      ),
    deleteFile: (id: string) =>
      action(() =>
        graphql("mutation($id:String!){deleteRecording(id:$id)}", { id }),
      ),
  };
}
export type RecordingsModel = ReturnType<typeof useRecordings>;
