import {
  EPOCH,
  READ,
  UNDERRUN,
  WRITE,
  PLAYED,
  PEAK,
  LEVEL_LEFT,
  LEVEL_RIGHT,
  PEAK_LEFT,
  PEAK_RIGHT,
  ringViews,
  type Ring,
} from "../lib/ring";
import { ChannelMeter } from "../lib/audio-meter";

declare const sampleRate: number;
declare function registerProcessor(
  name: string,
  processor: typeof AudioWorkletProcessor,
): void;
declare class AudioWorkletProcessor {
  readonly port: MessagePort;
  constructor(options?: AudioWorkletNodeOptions);
}

class PcmOutput extends AudioWorkletProcessor {
  ring: Ring;
  epoch = 0;
  buffering = true;
  meters = [new ChannelMeter(), new ChannelMeter()];
  constructor(options: AudioWorkletNodeOptions) {
    super(options);
    this.ring = ringViews(options.processorOptions.buffer);
  }
  process(_inputs: Float32Array[][], outputs: Float32Array[][]) {
    const [left, right] = outputs[0];
    const { control, samples, capacity } = this.ring;
    const epoch = Atomics.load(control, EPOCH);
    const write = Atomics.load(control, WRITE) >>> 0;
    let read = Atomics.load(control, READ) >>> 0;
    if (epoch !== this.epoch) {
      this.epoch = epoch;
      this.buffering = true;
      for (const meter of this.meters) meter.reset();
      this.publishMeters();
      Atomics.store(control, READ, write | 0);
      return true;
    }
    const available = (write - read + capacity * 2) % (capacity * 2);
    if (this.buffering && available < sampleRate * 0.12) {
      for (const meter of this.meters)
        meter.advance(0, 0, left.length / sampleRate);
      this.publishMeters();
      return true;
    }
    this.buffering = false;
    let played = 0;
    let leftPower = 0,
      rightPower = 0,
      leftPeak = 0,
      rightPeak = 0;
    for (let i = 0; i < left.length; i++) {
      if (i >= available) {
        this.buffering = true;
        Atomics.add(control, UNDERRUN, 1);
        break;
      }
      const index = (read % capacity) * 2;
      left[i] = samples[index];
      right[i] = samples[index + 1];
      played++;
      leftPower += left[i] * left[i];
      rightPower += right[i] * right[i];
      leftPeak = Math.max(leftPeak, Math.abs(left[i]));
      rightPeak = Math.max(rightPeak, Math.abs(right[i]));
      read = (read + 1) % (capacity * 2);
    }
    Atomics.store(control, READ, read | 0);
    Atomics.add(control, PLAYED, played);
    const seconds = left.length / sampleRate;
    this.meters[0].advance(
      Math.sqrt(leftPower / left.length),
      leftPeak,
      seconds,
    );
    this.meters[1].advance(
      Math.sqrt(rightPower / left.length),
      rightPeak,
      seconds,
    );
    this.publishMeters();
    return true;
  }
  publishMeters() {
    const control = this.ring.control;
    Atomics.store(control, LEVEL_LEFT, Math.round(this.meters[0].level * 1e6));
    Atomics.store(control, LEVEL_RIGHT, Math.round(this.meters[1].level * 1e6));
    Atomics.store(control, PEAK_LEFT, Math.round(this.meters[0].peak * 1e6));
    Atomics.store(control, PEAK_RIGHT, Math.round(this.meters[1].peak * 1e6));
    Atomics.store(
      control,
      PEAK,
      Math.round(Math.max(this.meters[0].peak, this.meters[1].peak) * 1e6),
    );
  }
}
registerProcessor("kanade-pcm", PcmOutput);
