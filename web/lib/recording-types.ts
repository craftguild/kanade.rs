import { supportsStereo, type Settings, type Rf } from "./types";
import {
  RecordingFormat,
  type RecordingEncodingInput,
  type RecordingFileFieldsFragment,
} from "../generated/recording/schema";
export { RecordingFormat };
export type View = "listen" | "schedules" | "recordings";
export interface Encoding extends Omit<RecordingEncodingInput, "bitrateMode"> {
  bitrateMode: "cbr" | "abr" | "vbr";
}
export const defaultEncoding: Encoding = {
  format: RecordingFormat.Wav,
  bitrateMode: "vbr",
  bitrate: 192,
  quality: 2,
  compression: 5,
};
export type RecordingTuning = Pick<
  Settings,
  | "frequency"
  | "mode"
  | "bandwidth"
  | "emphasis"
  | "squelch"
  | "squelchMode"
  | "audioMode"
  | "noiseReduction"
  | "highPass"
  | "lowPass"
  | "decimation"
  | "iqCorrection"
  | "invertIq"
>;
export interface RecordRequest {
  deviceId: string;
  deviceName: string;
  tuning: RecordingTuning;
  source: Pick<Rf, "gainDb" | "ppm">;
  encoding: Encoding;
}
export interface CalendarSpec {
  start: string;
  frequency: "once" | "daily" | "weekly" | "monthly" | "yearly";
  interval: number;
  weekdays: string[];
  monthDay: number | null;
  nth: number | null;
  until: string | null;
  durationMinutes: number;
}
export interface ScheduleInput {
  requestId?: string;
  name: string;
  request: RecordRequest;
  calendar: CalendarSpec;
  revision: number | null;
}
export interface Schedule {
  id: string;
  name: string;
  deviceName: string;
  revision: number;
  status: string;
  configuration: string;
  nextStartAt: string | null;
  lastEndedAt: string | null;
  recording: boolean;
  checkedUntil: string;
  error: string | null;
}
export interface RecordingRun {
  id: string;
  clientRequestId: string | null;
  deviceId: string;
  deviceName: string;
  frequency: number;
  state: string;
  plannedEnd: string | null;
  scheduleName: string | null;
  error: string | null;
}
export type RecordingFile = RecordingFileFieldsFragment;
export interface RecordingStatus {
  revision: number;
  timezone: string;
  activeRuns: RecordingRun[];
  lastFailure: RecordingRun | null;
  scheduleWarning: string | null;
}
export interface Page<T> {
  page: number;
  total: number;
  items: T[];
}
export const runFields =
  "id clientRequestId deviceId deviceName frequency state plannedEnd scheduleName error";
export const statusFields = `revision timezone activeRuns { ${runFields} } lastFailure { ${runFields} } scheduleWarning`;
export const scheduleFields =
  "id name deviceName revision status configuration nextStartAt lastEndedAt recording checkedUntil error";
export const fileFields =
  "id runId startedAt frequency duration bytes deviceName scheduleName format state error";
export function timestamp(value: string | null, timezone: string) {
  return value
    ? new Intl.DateTimeFormat(globalThis.navigator?.languages, {
        timeZone: timezone,
        year: "numeric",
        month: "2-digit",
        day: "2-digit",
        hour: "2-digit",
        minute: "2-digit",
      }).format(new Date(value))
    : "—";
}
export function nextStart(timezone: string) {
  return (
    new Intl.DateTimeFormat("sv-SE", {
      timeZone: timezone,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    })
      .format(new Date(Date.now() + 300_000))
      .replace(" ", "T") + ":00"
  );
}
export function recordingRequest(
  deviceId: string,
  deviceName: string,
  settings: Settings,
  source: Rf,
  encoding: Encoding,
): RecordRequest {
  const {
    frequency,
    mode,
    bandwidth,
    emphasis,
    squelch,
    squelchMode,
    audioMode,
    noiseReduction,
    highPass,
    lowPass,
    decimation,
    iqCorrection,
    invertIq,
  } = settings;
  return {
    deviceId,
    deviceName,
    tuning: {
      frequency,
      mode,
      bandwidth,
      emphasis,
      squelch,
      squelchMode,
      audioMode: supportsStereo(mode) ? audioMode : "mono",
      noiseReduction,
      highPass,
      lowPass,
      decimation,
      iqCorrection,
      invertIq,
    },
    source: { gainDb: source.gainDb, ppm: source.ppm },
    encoding,
  };
}
