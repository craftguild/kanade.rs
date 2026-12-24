import { describe, expect, it, vi } from "vitest";
import type { RtlDevice, SampleBlock } from "@jtarrio/webrtlsdr/rtlsdr.js";
import { WebUsbSource, type UsbFrame } from "../lib/usb/source";
import { defaultRf, defaultSettings, type Receiver } from "../lib/types";

function receiver() {
  const reads: {
    settled: boolean;
    resolve(block: SampleBlock): void;
    reject(error: Error): void;
  }[] = [];
  const complete = (index: number, marker = 0) => {
    reads[index].settled = true;
    reads[index].resolve({
      frequency: 80e6,
      data: new Uint8Array(65536).fill(marker).buffer,
      directSampling: false,
    });
  };
  const reject = (index: number, error: Error) => {
    reads[index].settled = true;
    reads[index].reject(error);
  };
  const device = {
    opened: true,
    close: vi.fn(async () => {
      device.opened = false;
      reads.forEach((read, index) => {
        if (!read.settled) reject(index, new Error("USB closed"));
      });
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
          reads.push({ settled: false, resolve, reject });
        }),
    ),
    close: vi.fn(() => device.close()),
  };
  const snapshots: Receiver[] = [],
    frames: UsbFrame[] = [],
    feedTimes: number[] = [];
  const failure = vi.fn();
  const source = new WebUsbSource(
    Promise.resolve(device as unknown as USBDevice),
    (snapshot) => snapshots.push(snapshot),
    async (frame) => {
      frames.push(frame);
      feedTimes.push(performance.now());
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
    feedTimes,
    complete,
    reject,
    pendingReads: () => reads.filter((read) => !read.settled).length,
    send: (marker = 0) =>
      complete(
        reads.findIndex((read) => !read.settled),
        marker,
      ),
    unplug: () =>
      reject(
        reads.findIndex((read) => !read.settled),
        new Error("USB removed"),
      ),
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
    vi.useFakeTimers();
    const r = receiver();
    try {
      await r.source.operation("connectReceiver");
      await r.source.configure({ ...defaultRf, gainDb: 25, ppm: 7 });
      expect(r.rtl.setGain).toHaveBeenCalledWith(25);
      expect(r.rtl.setFrequencyCorrection).toHaveBeenCalledWith(7);
      await r.source.operation("startReceiver");
      const before = r.source.snapshot();
      const retuning = r.source.tune({ ...defaultSettings, frequency: 90e6 });
      // Completing the first transfer must not let RF settings change while
      // the second old-generation transfer is still outstanding.
      r.complete(0);
      await vi.advanceTimersByTimeAsync(8);
      expect(r.rtl.setCenterFrequency).toHaveBeenCalledTimes(1);
      expect(r.rtl.resetBuffer).toHaveBeenCalledTimes(1);
      r.complete(1);
      await retuning;
      const after = r.source.snapshot();
      expect(after.state).toBe("receiving");
      expect(after.generation).toBeGreaterThan(before.generation);
      expect(r.frames).toHaveLength(0);
      for (let i = 0; i < 13; i++) {
        r.send();
        await Promise.resolve();
      }
      await vi.advanceTimersByTimeAsync(4);
      expect(r.frames.length).toBeGreaterThan(0);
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
      await vi.runOnlyPendingTimersAsync();
      vi.useRealTimers();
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

  it("keeps two reads queued and preserves request order when completions arrive out of order", async () => {
    const r = receiver();
    try {
      await r.source.operation("connectReceiver");
      await r.source.configure(defaultRf);
      await r.source.operation("startReceiver");
      expect(r.rtl.readSamples).toHaveBeenCalledTimes(2);
      r.complete(1, 22);
      await Promise.resolve();
      expect(r.source.snapshot().receivedBytes).toBe(0);
      expect(r.rtl.readSamples).toHaveBeenCalledTimes(2);
      r.complete(0, 11);
      await vi.waitFor(() =>
        expect(r.rtl.readSamples).toHaveBeenCalledTimes(4),
      );
      expect(r.pendingReads()).toBe(2);
      for (let i = 0; i < 11; i++) {
        r.send(33);
        await Promise.resolve();
      }
      await vi.waitFor(() => expect(r.frames.length).toBeGreaterThanOrEqual(2));
      expect(new Uint8Array(r.frames[0].data)[0]).toBe(11);
      expect(new Uint8Array(r.frames[1].data)[0]).toBe(22);
      expect(r.pendingReads()).toBe(2);
    } finally {
      await r.source.close();
    }
  });

  it("releases both transfers if the later read fails while the first is still pending", async () => {
    const r = receiver();
    try {
      await r.source.operation("connectReceiver");
      await r.source.configure(defaultRf);
      await r.source.operation("startReceiver");
      r.reject(1, new Error("USB transfer failed"));
      await vi.waitFor(() => expect(r.device.opened).toBe(false));
      expect(r.pendingReads()).toBe(0);
      expect(r.failure).toHaveBeenCalledTimes(1);
      expect(r.failure).toHaveBeenCalledWith(
        expect.objectContaining({ message: "USB transfer failed" }),
      );
      expect(r.source.snapshot().state).toBe("disconnected");
    } finally {
      await r.source.close();
    }
  });

  it("overlaps USB completion latency to sustain capture without repeated rebuffering", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
    const r = receiver();
    let wireReady = 0;
    r.rtl.readSamples.mockImplementation(() => {
      // Each block takes 16 ms on the simulated endpoint. Browser completion
      // delivery takes another 4 ms, which must overlap the next USB transfer.
      wireReady = Math.max(wireReady, performance.now()) + 16;
      return new Promise<SampleBlock>((resolve) =>
        setTimeout(
          () =>
            resolve({
              frequency: 80e6,
              data: new ArrayBuffer(65536),
              directSampling: false,
            }),
          wireReady - performance.now() + 4,
        ),
      );
    });
    try {
      await r.source.operation("connectReceiver");
      await r.source.configure(defaultRf);
      await r.source.operation("startReceiver");
      await vi.advanceTimersByTimeAsync(2000);
      expect(r.source.snapshot().receivedBytes).toBeGreaterThanOrEqual(
        defaultRf.sampleRateHz * 2 * 1.95,
      );
      expect(r.source.snapshot().droppedBlocks).toBe(0);
      expect(r.feedTimes.length).toBeGreaterThan(90);
      const gaps = r.feedTimes.slice(1).map((time, i) => time - r.feedTimes[i]);
      expect(Math.max(...gaps)).toBeLessThanOrEqual(20);
    } finally {
      await r.source.close();
      await vi.runOnlyPendingTimersAsync();
      vi.useRealTimers();
    }
  });
});
