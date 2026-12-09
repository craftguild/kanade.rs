import { describe, expect, it, vi } from "vitest";
import type { RtlDevice, SampleBlock } from "@jtarrio/webrtlsdr/rtlsdr.js";
import { WebUsbSource, type UsbFrame } from "../lib/usb/source";
import { defaultRf, defaultSettings, type Receiver } from "../lib/types";

function receiver() {
  let resolveRead: (block: SampleBlock) => void = () => {};
  let rejectRead: (error: Error) => void = () => {};
  const device = {
    opened: true,
    close: vi.fn(async () => {
      device.opened = false;
      rejectRead(new Error("USB closed"));
    }),
  };
  const rtl = {
    setSampleRate: vi.fn(async (rate: number) => rate),
    setFrequencyCorrection: vi.fn(async () => {}),
    setGain: vi.fn(async () => {}),
    setCenterFrequency: vi.fn(async (frequency: number) => frequency - 11),
    resetBuffer: vi.fn(async () => {}),
    readSamples: vi.fn(
      () =>
        new Promise<SampleBlock>((resolve, reject) => {
          resolveRead = resolve;
          rejectRead = reject;
        }),
    ),
    close: vi.fn(() => device.close()),
  };
  const snapshots: Receiver[] = [],
    frames: UsbFrame[] = [];
  const failure = vi.fn();
  const source = new WebUsbSource(
    Promise.resolve(device as unknown as USBDevice),
    (snapshot) => snapshots.push(snapshot),
    async (frame) => {
      frames.push(frame);
    },
    failure,
    async () => rtl as unknown as RtlDevice,
  );
  return {
    source,
    rtl,
    device,
    snapshots,
    frames,
    failure,
    send: () =>
      resolveRead({
        frequency: 80e6,
        data: new ArrayBuffer(65536),
        directSampling: false,
      }),
    unplug: () => rejectRead(new Error("USB removed")),
  };
}
describe("browser-owned receiver", () => {
  it("reports claim context and the original WebUSB failure, then releases USB", async () => {
    const reason = "Unable to claim interface: device is already in use.";
    const device = {
      opened: false,
      configuration: {},
      open: async () => {
        device.opened = true;
      },
      claimInterface: vi.fn(async () => {
        throw new DOMException(reason, "NetworkError");
      }),
      close: vi.fn(async () => {
        device.opened = false;
      }),
    };
    const source = new WebUsbSource(
      Promise.resolve(device as unknown as USBDevice),
      () => {},
      async () => {},
      () => {},
    );
    await expect(source.operation("connectReceiver")).rejects.toMatchObject({
      key: "errUsbClaim",
      values: { reason },
    });
    expect(device.claimInterface).toHaveBeenCalledWith(0);
    expect(device.close).toHaveBeenCalledOnce();
    expect(source.snapshot().state).toBe("disconnected");
  });
  it("releases a stalled USB read instead of leaving a retune active", async () => {
    vi.useFakeTimers();
    const r = receiver();
    try {
      await r.source.operation("connectReceiver");
      await r.source.configure(defaultRf);
      await r.source.operation("startReceiver");
      const retune = expect(
        r.source.configure({ ...defaultRf, centerHz: 90e6 }),
      ).rejects.toThrow("errUsbReadTimeout");
      await vi.advanceTimersByTimeAsync(3000);
      await retune;
      expect(r.device.opened).toBe(false);
      expect(r.source.snapshot().state).toBe("disconnected");
      expect(
        r.source
          .snapshot()
          .history.some(
            (h) => h.to === "error" && h.reason === "configuration_failed",
          ),
      ).toBe(true);
    } finally {
      await r.source.close();
      vi.useRealTimers();
    }
  });
  it("records transient transitions and discards an in-flight old RF block on retune", async () => {
    const r = receiver();
    try {
      await r.source.operation("connectReceiver");
      await r.source.configure({ ...defaultRf, gainDb: 25, ppm: 7 });
      expect(r.rtl.setGain).toHaveBeenCalledWith(25);
      expect(r.rtl.setFrequencyCorrection).toHaveBeenCalledWith(7);
      await r.source.operation("startReceiver");
      const before = r.source.snapshot();
      const retuning = r.source.tune({ ...defaultSettings, frequency: 90e6 });
      r.send();
      await retuning;
      const after = r.source.snapshot();
      expect(after.state).toBe("receiving");
      expect(after.generation).toBeGreaterThan(before.generation);
      expect(r.frames).toHaveLength(0);
      for (let i = 0; i < 13; i++) {
        r.send();
        await Promise.resolve();
      }
      await vi.waitFor(() => expect(r.frames.length).toBeGreaterThan(0));
      expect(r.frames[0].generation).toBe(after.generation);
      expect(r.frames[0].centerHz).toBe(after.centerHz);
      expect(r.frames[0].centerHz).not.toBe(before.centerHz);
      const history = after.history;
      expect(history[0]).toMatchObject({ from: null, to: "disconnected" });
      for (let i = 1; i < history.length; i++) {
        expect(history[i].from).toBe(history[i - 1].to);
        expect(history[i].id).toBeGreaterThan(history[i - 1].id);
        expect(Number.isFinite(Date.parse(history[i].at))).toBe(true);
      }
    } finally {
      await r.source.close();
    }
    expect(r.device.opened).toBe(false);
    expect(r.failure).not.toHaveBeenCalled();
  });
  it("reports device removal, releases USB and keeps the error transition", async () => {
    const r = receiver();
    await r.source.operation("connectReceiver");
    await r.source.configure(defaultRf);
    await r.source.operation("startReceiver");
    r.unplug();
    await vi.waitFor(() => expect(r.device.opened).toBe(false));
    expect(r.failure).toHaveBeenCalledWith(
      expect.objectContaining({ message: "USB removed" }),
    );
    expect(
      r.source
        .snapshot()
        .history.some(
          (h) => h.to === "error" && h.reason === "hardware_failure",
        ),
    ).toBe(true);
    expect(r.source.snapshot().state).toBe("disconnected");
    await r.source.close();
    expect(r.rtl.close).toHaveBeenCalledTimes(1);
  });
});
