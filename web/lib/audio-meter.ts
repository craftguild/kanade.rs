export interface AudioMeterValues {
  levels: [number, number];
  peaks: [number, number];
  underruns: number;
  playedFrames: number;
}

export class ChannelMeter {
  level = 0;
  peak = 0;
  private hold = 0;

  advance(rms: number, peak: number, seconds: number) {
    const time = rms > this.level ? 0.01 : 0.15;
    this.level += (1 - Math.exp(-seconds / time)) * (rms - this.level);
    if (peak >= this.peak) {
      this.peak = peak;
      this.hold = 0.5;
    } else {
      const falling = Math.max(0, seconds - this.hold);
      this.hold = Math.max(0, this.hold - seconds);
      this.peak = Math.max(peak, this.peak * 10 ** ((-18 * falling) / 20));
    }
  }

  reset() {
    this.level = this.peak = this.hold = 0;
  }
}
