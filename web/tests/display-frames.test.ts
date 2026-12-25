import { describe, expect, it } from "vitest";
import { DisplayFrames } from "../lib/display-frames";

describe("display cadence", () => {
  it("keeps the narrow rate across playback resets and restores 60 fps on widening", () => {
    const frames = new DisplayFrames();
    const count = (start: number) => {
      let updates = 0;
      for (let time = start; time < start + 2000; time += 16)
        if (frames.due(time)) updates++;
      return updates;
    };
    frames.reset(15);
    expect(count(0)).toBe(30);
    frames.reset();
    expect(count(0)).toBe(30);
    frames.reset(60);
    expect(count(2000)).toBe(120);
    frames.reset(15);
    expect(count(4000)).toBe(30);
  });

  it("keeps 60 fps on 60/75/120/144 Hz displays without interval rounding drift", () => {
    for (const refresh of [60, 75, 120, 144]) {
      const frames = new DisplayFrames(1);
      let count = 0;
      for (let tick = 0; tick < refresh * 2; tick++) {
        if (frames.due((tick * 1000) / refresh)) count++;
      }
      expect(count, `${refresh} Hz display`).toBe(120);
    }
  });

  it("does not skip animation frames when 60 Hz timestamps jitter around the deadline", () => {
    const frames = new DisplayFrames(1);
    let count = 0;
    for (let tick = 0; tick < 120; tick++) {
      const jitter = tick % 2 ? -0.4 : 0.4;
      if (frames.due((tick * 1000) / 60 + jitter)) count++;
    }
    expect(count).toBe(120);
  });

  it("keeps 60 fps with IQ frames arriving every 16 ms", () => {
    const frames = new DisplayFrames();
    let count = 0;
    for (let time = 0; time < 2000; time += 16) if (frames.due(time)) count++;
    expect(count).toBe(120);
  });

  it("skips missed display frames instead of replaying a backlog after a pause", () => {
    const frames = new DisplayFrames();
    expect(frames.due(100)).toBe(true);
    expect(frames.due(3110)).toBe(true);
    expect(frames.due(3110)).toBe(false);
    expect(frames.due(3115)).toBe(false);
    expect(frames.due(3117)).toBe(true);
  });
});
