import { afterEach, expect, it, vi } from "vitest";
import { timestamp } from "../lib/recording-types";

const instant = "2026-12-07T15:04:59Z";
afterEach(() => vi.unstubAllGlobals());

it.each([
  [["ja-JP", "en-US"], "2026/12/08 00:04"],
  [["en-US", "ja-JP"], "12/08/2026, 12:04 AM"],
  [["en-GB"], "08/12/2026, 00:04"],
])("uses browser language preferences %j", (languages, expected) => {
  vi.stubGlobal("navigator", { languages });
  expect(timestamp(instant, "Asia/Tokyo")).toBe(expected);
});

it("preserves the recording server's zone across a date boundary", () => {
  vi.stubGlobal("navigator", { languages: ["ja-JP"] });
  expect(timestamp(instant, "UTC")).toBe("2026/12/07 15:04");
  expect(timestamp(instant, "Asia/Tokyo")).toBe("2026/12/08 00:04");
});

it("keeps missing dates empty and supports static rendering without a browser", () => {
  vi.stubGlobal("navigator", undefined);
  expect(timestamp(null, "UTC")).toBe("—");
  expect(() => timestamp(instant, "UTC")).not.toThrow();
});
