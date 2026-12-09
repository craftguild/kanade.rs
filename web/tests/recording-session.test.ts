import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { useRecordingSession } from "../lib/recording-session";
const id = "d68a66b8-c253-4c31-a494-f3a65e0256ba";
let values: Map<string, string>;
beforeEach(() => {
  values = new Map();
  vi.stubGlobal("sessionStorage", {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => values.set(key, value),
    removeItem: (key: string) => values.delete(key),
  });
  useRecordingSession.setState({ requestIds: [] });
});
afterEach(() => vi.unstubAllGlobals());
it("keeps manual request claims across reload without storing active run state", async () => {
  useRecordingSession.getState().remember(id);
  useRecordingSession.getState().remember(id);
  const saved = values.get("kanade.recording.session")!;
  expect(JSON.parse(saved)).toEqual({
    version: 1,
    state: { requestIds: [id] },
  });
  useRecordingSession.setState({ requestIds: [] });
  values.set("kanade.recording.session", saved);
  await useRecordingSession.persist.rehydrate();
  expect(useRecordingSession.getState().requestIds).toEqual([id]);
});
it("does not claim another independently opened tab's requests", async () => {
  useRecordingSession.getState().remember(id);
  values = new Map();
  await useRecordingSession.persist.rehydrate();
  expect(useRecordingSession.getState().requestIds).toEqual([]);
});
it("rejects corrupt request claims and remains usable without session storage", async () => {
  values.set(
    "kanade.recording.session",
    JSON.stringify({
      version: 1,
      state: {
        requestIds: [id, id, null, 42, "scheduled:other"],
      },
    }),
  );
  await useRecordingSession.persist.rehydrate();
  expect(useRecordingSession.getState().requestIds).toEqual([id]);
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  vi.stubGlobal("sessionStorage", {
    setItem: () => {
      throw new Error("unavailable");
    },
  });
  expect(() =>
    useRecordingSession
      .getState()
      .remember("f639315c-a4c2-45ba-9bd3-e6fbd0ab94aa"),
  ).not.toThrow();
  expect(warn).toHaveBeenCalled();
  warn.mockRestore();
});
