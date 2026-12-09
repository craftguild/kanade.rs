import {
  defaultRf,
  defaultSettings,
  audioModes,
  modeDefault,
  modes,
  MIN_FREQUENCY_HZ,
  MAX_FREQUENCY_HZ,
  type Rf,
  type Settings,
} from "./types";

export interface Preferences {
  device: string;
  settings: Settings;
  source: Rf;
  volume: number;
  span: number;
  centered: boolean;
}
export const preferenceDefaults: Preferences = {
  device: "",
  settings: defaultSettings,
  source: defaultRf,
  volume: 0.65,
  span: 2_000_000,
  centered: false,
};
const object = (value: unknown): Record<string, unknown> =>
  value !== null && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {};
const number = (
  value: unknown,
  fallback: number,
  min: number,
  max: number,
  integer = false,
) =>
  typeof value === "number" &&
  Number.isFinite(value) &&
  value >= min &&
  value <= max &&
  (!integer || Number.isInteger(value))
    ? value
    : fallback;
const boolean = (value: unknown, fallback: boolean) =>
  typeof value === "boolean" ? value : fallback;
const choice = <T extends string | number>(
  value: unknown,
  choices: readonly T[],
  fallback: T,
): T => (choices.includes(value as T) ? (value as T) : fallback);

export function restorePreferences(value: unknown): Preferences {
  const saved = object(value),
    s = object(saved.settings),
    r = object(saved.source);
  const mode = choice(s.mode, modes, defaultSettings.mode);
  const source: Rf = {
    centerHz: number(
      r.centerHz,
      defaultRf.centerHz,
      MIN_FREQUENCY_HZ,
      MAX_FREQUENCY_HZ,
      true,
    ),
    sampleRateHz: number(
      r.sampleRateHz,
      defaultRf.sampleRateHz,
      900001,
      2400000,
      true,
    ),
    gainDb:
      typeof r.gainDb === "number" &&
      Number.isFinite(r.gainDb) &&
      r.gainDb >= 0 &&
      r.gainDb <= 49.6
        ? r.gainDb
        : defaultRf.gainDb,
    ppm: number(r.ppm, defaultRf.ppm, -200, 200, true),
  };
  const settings: Settings = {
    frequency: number(
      s.frequency,
      defaultSettings.frequency,
      MIN_FREQUENCY_HZ,
      MAX_FREQUENCY_HZ,
      true,
    ),
    mode,
    bandwidth: number(
      s.bandwidth,
      modeDefault[mode],
      100,
      ["wfm", "raw"].includes(mode) ? 220000 : 32000,
      true,
    ),
    emphasis: choice(s.emphasis, [0, 50, 75], defaultSettings.emphasis),
    squelch: number(s.squelch, defaultSettings.squelch, -120, 0),
    squelchMode: choice(
      s.squelchMode,
      ["off", "power", "noise"],
      defaultSettings.squelchMode,
    ),
    audioMode: choice(s.audioMode, audioModes, defaultSettings.audioMode),
    decimation: choice(
      s.decimation,
      [0, 1, 2, 4, 8, 16, 32, 64, 128],
      defaultSettings.decimation,
    ),
    iqCorrection: boolean(s.iqCorrection, defaultSettings.iqCorrection),
    invertIq: boolean(s.invertIq, defaultSettings.invertIq),
    noiseReduction: boolean(s.noiseReduction, defaultSettings.noiseReduction),
    highPass: number(s.highPass, defaultSettings.highPass, 0, 192000),
    lowPass: number(s.lowPass, defaultSettings.lowPass, 0, 192000),
    offsetMode: choice(
      s.offsetMode,
      ["off", "auto", "manual"],
      defaultSettings.offsetMode,
    ),
    offset: number(s.offset, defaultSettings.offset, -800000, 800000, true),
  };
  if (settings.squelchMode === "noise" && !["nfm", "wfm"].includes(mode))
    settings.squelchMode = "power";
  const required =
    mode === "wfm" ? 256000 : Math.max(16000, settings.bandwidth * 2.2);
  if (
    settings.decimation &&
    source.sampleRateHz / settings.decimation < required
  )
    settings.decimation = 0;
  if (
    Math.abs(settings.offset) + settings.bandwidth / 2 >
    source.sampleRateHz * 0.44
  )
    settings.offsetMode = "auto";
  return {
    device:
      typeof saved.device === "string" && saved.device.length <= 512
        ? saved.device
        : "",
    settings,
    source,
    volume: number(saved.volume, preferenceDefaults.volume, 0, 1),
    span: choice(
      saved.span === 2048000 ? 2000000 : saved.span,
      [0, 2000000, 1000000, 500000, 100000],
      preferenceDefaults.span,
    ),
    centered: boolean(saved.centered, false),
  };
}
