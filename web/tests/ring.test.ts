import { describe, expect, it } from "vitest";
import {
  CONTROL_BYTES,
  EPOCH,
  READ,
  WRITE,
  ringViews,
  writePcm,
} from "../lib/ring";

describe("PCM transport", () => {
  it("keeps frame order when bounded counters wrap", () => {
    const ring = ringViews(new SharedArrayBuffer(CONTROL_BYTES + 3 * 8));
    Atomics.store(ring.control, READ, 5);
    Atomics.store(ring.control, WRITE, 5);
    expect(writePcm(ring, new Float32Array([0.1, 0.2, 0.3, 0.4]))).toBe(true);
    expect(Atomics.load(ring.control, WRITE)).toBe(1);
    expect(ring.samples[4]).toBeCloseTo(0.1);
    expect(ring.samples[0]).toBeCloseTo(0.3);
  });
  it("preserves interleaved channels across the ring boundary", () => {
    const ring = ringViews(new SharedArrayBuffer(CONTROL_BYTES + 4 * 8));
    Atomics.store(ring.control, READ, 3);
    Atomics.store(ring.control, WRITE, 3);
    expect(writePcm(ring, new Float32Array([0.1, 0.2, 0.3, 0.4]))).toBe(true);
    expect(Atomics.load(ring.control, WRITE)).toBe(5);
    expect(ring.samples[6]).toBeCloseTo(0.1);
    expect(ring.samples[0]).toBeCloseTo(0.3);
  });
  it("bounds queued PCM and requests an epoch reset on overflow", () => {
    const ring = ringViews(new SharedArrayBuffer(CONTROL_BYTES + 4 * 8));
    expect(writePcm(ring, new Float32Array(8))).toBe(true);
    expect(writePcm(ring, new Float32Array([1, 1]))).toBe(false);
    expect(Atomics.load(ring.control, WRITE)).toBe(4);
    expect(Atomics.load(ring.control, EPOCH)).toBe(1);
  });
});
