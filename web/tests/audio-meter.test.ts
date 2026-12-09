import { describe, expect, it } from "vitest";
import { ChannelMeter } from "../lib/audio-meter";

describe("audio level and peak hold", () => {
  it("captures a transient immediately, holds it for 500 ms, then falls at 18 dB/s", () => {
    const meter = new ChannelMeter();
    meter.advance(0.2, 0.8, 128 / 48000);
    expect(meter.peak).toBe(0.8);
    meter.advance(0, 0, 0.499);
    expect(meter.peak).toBe(0.8);
    meter.advance(0, 0, 0.001);
    expect(meter.peak).toBeCloseTo(0.8, 10);
    meter.advance(0, 0, 0.1);
    expect(meter.peak).toBeCloseTo(0.8 * 10 ** (-1.8 / 20), 10);
    meter.advance(0.3, 0.9, 128 / 44100);
    expect(meter.peak).toBe(0.9);
    meter.advance(0, 0, 0.5);
    expect(meter.peak).toBeCloseTo(0.9, 10);
  });

  it("follows real-time RMS independently of the held peak and resets on retuning", () => {
    const meter = new ChannelMeter();
    meter.advance(0.2, 0.9, 0.02);
    expect(meter.level).toBeGreaterThan(0.15);
    meter.advance(0, 0, 0.2);
    expect(meter.level).toBeLessThan(0.05);
    expect(meter.peak).toBe(0.9);
    meter.reset();
    expect(meter.level).toBe(0);
    expect(meter.peak).toBe(0);
  });

  it("uses audio time rather than display refresh or processing block size", () => {
    const whole = new ChannelMeter(),
      split = new ChannelMeter();
    whole.advance(0.2, 0.7, 0.01);
    split.advance(0.2, 0.7, 0.01);
    whole.advance(0, 0, 1);
    for (const seconds of [0.2, 0.3, 0.5]) split.advance(0, 0, seconds);
    expect(split.level).toBeCloseTo(whole.level, 10);
    expect(split.peak).toBeCloseTo(whole.peak, 10);
  });
});
