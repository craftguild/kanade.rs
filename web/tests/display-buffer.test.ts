import { describe, expect, it } from "vitest";
import { DisplayBuffer } from "../lib/display-buffer";
import type { Metrics } from "../lib/types";

function frame(epoch: number, signal: number): Metrics {
  return {
    epoch,
    signal,
    bins: new Float32Array(),
    center: 80e6,
    sampleRate: 2048e3,
    stereo: false,
    resets: 0,
    underruns: 0,
    audioDrops: 0,
    pcmFrames: 0,
    playedFrames: 0,
    audioPeak: 0,
  };
}

describe("burst display buffer", () => {
  it("retains distinct FFT windows from a USB burst for successive display frames", () => {
    const buffer = new DisplayBuffer();
    for (let window = 0; window < 4; window++) buffer.push(frame(1, window));
    expect([0, 1, 2, 3].map(() => buffer.take(1)?.signal)).toEqual([
      0, 1, 2, 3,
    ]);
    expect(buffer.take(1)).toBeUndefined();
  });
  it("bounds visual backlog and drops the oldest images", () => {
    const buffer = new DisplayBuffer();
    for (let window = 0; window < 20; window++) buffer.push(frame(1, window));
    expect(buffer.length).toBe(8);
    expect(buffer.take(1)?.signal).toBe(12);
  });
  it("replaces old windows when a new playback epoch arrives", () => {
    const buffer = new DisplayBuffer();
    buffer.push(frame(1, 10));
    buffer.push(frame(2, 20));
    expect(buffer.take(2)?.signal).toBe(20);
    expect(buffer.take(2)).toBeUndefined();
  });
  it("rejects queued windows after a retune and cancels pending presentation on clear", () => {
    const buffer = new DisplayBuffer();
    buffer.push(frame(1, 10));
    expect(buffer.take(2)).toBeUndefined();
    buffer.push(frame(2, 20));
    buffer.clear();
    expect(buffer.length).toBe(0);
    expect(buffer.take(2)).toBeUndefined();
  });
});
