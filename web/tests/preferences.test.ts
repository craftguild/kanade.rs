import { describe, expect, it, vi } from "vitest";
import {
  restorePreferences,
  preferenceDefaults,
} from "../lib/preferences-values";
import { usePreferences } from "../lib/preferences";

describe("saved receiver preferences", () => {
  it("round-trips every preference while excluding live sessions and actions", async () => {
    const values = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
    });
    const saved = {
      ...preferenceDefaults,
      device: "serial:chosen",
      volume: 0.23,
      span: 500000,
      centered: true,
      settings: {
        ...preferenceDefaults.settings,
        frequency: 101300000,
        bandwidth: 150000,
        emphasis: 75,
        squelch: -42,
        squelchMode: "noise" as const,
        audioMode: "force-stereo" as const,
        decimation: 4,
        iqCorrection: false,
        invertIq: true,
        noiseReduction: true,
        highPass: 400,
        lowPass: 12000,
        offsetMode: "manual" as const,
        offset: 250000,
      },
      source: { ...preferenceDefaults.source, gainDb: 23.4, ppm: -7 },
    };
    usePreferences.getState().update(saved);
    const encoded = values.get("kanade.preferences")!;
    expect(JSON.parse(encoded)).toEqual({ state: saved, version: 2 });
    usePreferences.setState(preferenceDefaults);
    values.set("kanade.preferences", encoded);
    await usePreferences.persist.rehydrate();
    expect(usePreferences.getState()).toMatchObject(saved);
    vi.unstubAllGlobals();
  });
  it("rejects unsafe saved fields and retains valid individual values", () => {
    const restored = restorePreferences({
      settings: {
        frequency: 3.5,
        mode: "unknown",
        audioMode: "unknown",
        bandwidth: Infinity,
        emphasis: 999,
        decimation: 3,
        highPass: -1,
        invertIq: true,
      },
      source: { sampleRateHz: 0, ppm: 201, gainDb: null },
      volume: 4,
      span: 123,
      device: ["invalid"],
    });
    expect(restored).toEqual({
      ...preferenceDefaults,
      settings: { ...preferenceDefaults.settings, invertIq: true },
    });
    expect(restorePreferences(null)).toEqual(preferenceDefaults);
    expect(preferenceDefaults.source.sampleRateHz).toBe(2_000_000);
    expect(preferenceDefaults.span).toBe(2_000_000);
    expect(restorePreferences({ span: 2048000 }).span).toBe(2_000_000);
  });
  it("recovers from corrupt JSON or unavailable storage without blocking reception setup", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    vi.stubGlobal("localStorage", {
      getItem: () => "{broken",
      setItem: () => {
        throw new Error("blocked");
      },
      removeItem: () => {},
    });
    usePreferences.setState(preferenceDefaults);
    await usePreferences.persist.rehydrate();
    expect(usePreferences.getState().settings).toEqual(
      preferenceDefaults.settings,
    );
    usePreferences.getState().update({ volume: 0.4 });
    expect(usePreferences.getState().volume).toBe(0.4);
    expect(warn).toHaveBeenCalled();
    vi.unstubAllGlobals();
    warn.mockRestore();
  });
});
