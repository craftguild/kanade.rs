import type { MessageKey } from "./i18n/en";
export type Mode = "nfm" | "wfm" | "am" | "dsb" | "usb" | "cw" | "lsb" | "raw";
export const audioModes = ["auto", "mono", "force-stereo"] as const;
export function supportsStereo(mode: Mode): boolean {
  return mode === "wfm" || mode === "am";
}
export type AudioMode = (typeof audioModes)[number];
export const audioModeLabels: Record<AudioMode, MessageKey> = {
  auto: "audioModeAuto",
  mono: "audioModeMono",
  "force-stereo": "audioModeForceStereo",
};
export const MIN_FREQUENCY_HZ = 100_000;
export const MAX_FREQUENCY_HZ = 1_766_000_000;
export interface Device {
  id: string;
  name: string;
  serial: string;
}
export interface Rf {
  centerHz: number;
  sampleRateHz: number;
  gainDb: number | null;
  ppm: number;
}
export interface Capabilities {
  tunerAgc: boolean | null;
  maxSampleRateHz: number | null;
}
export interface Transition {
  id: number;
  from: string | null;
  to: string;
  at: string;
  reason: string;
}
export interface Receiver extends Rf {
  revision: number;
  controller: boolean;
  recordingLocked: boolean;
  suspensionReason: string | null;
  subscriberCount: number;
  tuningMinHz: number;
  tuningMaxHz: number;
  streamId: string;
  state: string;
  generation: number;
  error: string | null;
  receivedBytes: number;
  droppedBlocks: number;
  history: Transition[];
  tuner: string;
  supportsHf: boolean;
  capabilities: Capabilities;
}
export interface Settings {
  frequency: number;
  mode: Mode;
  bandwidth: number;
  emphasis: number;
  squelch: number;
  squelchMode: "off" | "power" | "noise";
  audioMode: AudioMode;
  decimation: number;
  iqCorrection: boolean;
  invertIq: boolean;
  noiseReduction: boolean;
  highPass: number;
  lowPass: number;
  offsetMode: "off" | "auto" | "manual";
  offset: number;
}
export interface Metrics {
  epoch: number;
  bins: Float32Array;
  center: number;
  sampleRate: number;
  signal: number;
  stereo: boolean;
  resets: number;
  underruns: number;
  audioDrops: number;
  pcmFrames: number;
  playedFrames: number;
  audioPeak: number;
}
export const modes: Mode[] = [
  "nfm",
  "wfm",
  "am",
  "dsb",
  "usb",
  "cw",
  "lsb",
  "raw",
];
export const modeWidths: Record<Mode, number[]> = {
  wfm: [100e3, 150e3, 180e3, 200e3, 220e3],
  nfm: [6e3, 8e3, 10e3, 12.5e3, 16e3, 20e3, 25e3],
  am: [3e3, 6e3, 9e3, 10e3, 12e3, 16e3],
  dsb: [3e3, 6e3, 9e3, 12e3],
  usb: [1800, 2400, 2700, 3000, 4000, 6000],
  lsb: [1800, 2400, 2700, 3000, 4000, 6000],
  cw: [100, 200, 500, 1000, 2000],
  raw: [6e3, 12e3, 24e3, 48e3, 96e3, 192e3],
};
export const modeDefault: Record<Mode, number> = {
  wfm: 200e3,
  nfm: 12.5e3,
  am: 9e3,
  dsb: 6e3,
  usb: 2400,
  lsb: 2400,
  cw: 500,
  raw: 48e3,
};
export const defaultSettings: Settings = {
  frequency: 80e6,
  mode: "wfm",
  bandwidth: 200e3,
  emphasis: 50,
  squelch: -80,
  squelchMode: "off",
  audioMode: "auto",
  decimation: 0,
  iqCorrection: true,
  invertIq: false,
  noiseReduction: false,
  highPass: 0,
  lowPass: 0,
  offsetMode: "auto",
  offset: 500e3,
};
export const defaultRf: Rf = {
  centerHz: 80500e3,
  sampleRateHz: 2048e3,
  gainDb: null,
  ppm: 0,
};
export function rfFields(value: Rf): Rf {
  const { centerHz, sampleRateHz, gainDb, ppm } = value;
  return {
    centerHz,
    sampleRateHz,
    gainDb,
    ppm,
  };
}
export const receiverFields =
  "streamId revision state generation controller recordingLocked suspensionReason subscriberCount tuningMinHz tuningMaxHz centerHz sampleRateHz gainDb ppm error tuner supportsHf receivedBytes droppedBlocks capabilities { tunerAgc maxSampleRateHz } history { id from to at reason }";
export const transitionNames: Record<string, MessageKey> = {
  session_created: "transitionCreated",
  connect_requested: "transitionConnect",
  usb_connected: "transitionReady",
  configuration_requested: "transitionConfigure",
  configuration_applied: "transitionApplied",
  reception_started: "transitionStart",
  stop_requested: "transitionStop",
  reception_stopped: "transitionStopped",
  disconnect_requested: "transitionDisconnect",
  hardware_failure: "transitionFailure",
  server_shutdown: "transitionShutdown",
  service_stopped: "transitionShutdown",
  socket_closed: "transitionReleased",
};
