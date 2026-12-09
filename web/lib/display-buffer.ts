import type { Metrics } from "./types";

export class DisplayBuffer {
  private frames: Metrics[] = [];
  private epoch: number | undefined;

  get length() {
    return this.frames.length;
  }

  push(frame: Metrics) {
    if (frame.epoch !== this.epoch) {
      this.frames = [];
      this.epoch = frame.epoch;
    }
    this.frames.push(frame);
    if (this.frames.length > 8) this.frames.shift();
  }

  take(epoch: number): Metrics | undefined {
    while (this.frames.length) {
      const frame = this.frames.shift()!;
      if (frame.epoch === epoch) return frame;
    }
  }

  clear() {
    this.frames = [];
    this.epoch = undefined;
  }
}
