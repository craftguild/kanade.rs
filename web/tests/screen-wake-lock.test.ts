import { afterEach, expect, it, vi } from "vitest";
import { keepScreenAwake } from "../lib/screen-wake-lock";

afterEach(() => vi.unstubAllGlobals());

function setup() {
  const page = Object.assign(new EventTarget(), { visibilityState: "visible" });
  const lifecycle = new EventTarget();
  const lock = () =>
    Object.assign(new EventTarget(), { released: false, release: vi.fn() });
  const request = vi.fn(async () => lock());
  vi.stubGlobal("document", page);
  vi.stubGlobal("window", lifecycle);
  vi.stubGlobal("navigator", { wakeLock: { request } });
  function visibility(state: string) {
    page.visibilityState = state;
    page.dispatchEvent(new Event("visibilitychange"));
  }
  return { request, lock, visibility, lifecycle };
}

it("holds one lock only during visible listening and releases it on cleanup", async () => {
  const { request, visibility, lifecycle } = setup();
  visibility("hidden");
  const stop = keepScreenAwake()!;
  expect(request).not.toHaveBeenCalled();
  visibility("visible");
  visibility("visible");
  expect(request).toHaveBeenCalledExactlyOnceWith("screen");
  const first = await request.mock.results[0].value;
  visibility("hidden");
  await Promise.resolve();
  expect(first.release).toHaveBeenCalledOnce();

  visibility("visible");
  const second = await request.mock.results[1].value;
  lifecycle.dispatchEvent(new Event("pagehide"));
  await Promise.resolve();
  expect(second.release).toHaveBeenCalledOnce();
  lifecycle.dispatchEvent(new Event("pageshow"));
  const third = await request.mock.results[2].value;
  stop();
  await Promise.resolve();
  expect(third.release).toHaveBeenCalledOnce();
  visibility("visible");
  expect(request).toHaveBeenCalledTimes(3);
});

it("releases a late grant without clearing the next listening interval", async () => {
  const { request, lock, visibility } = setup();
  const late = lock();
  let grant!: () => void;
  request.mockImplementationOnce(
    () => new Promise((resolve) => (grant = () => resolve(late))),
  );
  const stop = keepScreenAwake()!;
  visibility("hidden");
  visibility("visible");
  const current = await request.mock.results[1].value;
  grant();
  await Promise.resolve();
  late.dispatchEvent(new Event("release"));
  visibility("visible");
  expect(late.release).toHaveBeenCalledOnce();
  expect(request).toHaveBeenCalledTimes(2);
  expect(current.release).not.toHaveBeenCalled();
  stop();
});

it("handles unavailable, denied and system-released locks without retry loops", async () => {
  vi.stubGlobal("navigator", {});
  expect(keepScreenAwake()).toBeUndefined();
  const { request, visibility } = setup();
  request.mockRejectedValueOnce(new DOMException("Denied", "NotAllowedError"));
  const stop = keepScreenAwake()!;
  await Promise.resolve();
  expect(request).toHaveBeenCalledOnce();
  visibility("hidden");
  visibility("visible");
  const granted = await request.mock.results[1].value;
  granted.dispatchEvent(new Event("release"));
  expect(request).toHaveBeenCalledTimes(2);
  visibility("hidden");
  visibility("visible");
  expect(request).toHaveBeenCalledTimes(3);
  stop();
});
