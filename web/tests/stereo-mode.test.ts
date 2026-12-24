import { expect, it } from "vitest";
import { supportsStereo, defaultSettings } from "../lib/types";
import { recordingRequest, defaultEncoding } from "../lib/recording-types";

it("preserves AM stereo selection in native recording requests", () => {
  const source = { centerHz: 1e6, sampleRateHz: 2400000, gainDb: null, ppm: 0 };
  for (const mode of [
    "wfm",
    "am",
    "nfm",
    "dsb",
    "usb",
    "lsb",
    "cw",
    "raw",
  ] as const) {
    const request = recordingRequest(
      "device",
      "test",
      {
        ...defaultSettings,
        mode,
        audioMode: "force-stereo",
      },
      source,
      defaultEncoding,
    );
    expect(request.tuning.audioMode).toBe(
      mode === "wfm" || mode === "am" ? "force-stereo" : "mono",
    );
    expect(supportsStereo(mode)).toBe(mode === "wfm" || mode === "am");
  }
});
