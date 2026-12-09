export type UsbBlock = { data: ArrayBuffer; sequence: number };

/** Bounded I/Q pacing pool; all durations derive from the actual capture rate. */
export class UsbIqBuffer {
  private blocks: UsbBlock[] = [];
  private samples = 0;
  private flowing = false;
  private deadline = 0;
  constructor(private rate: number) {}
  reset(rate = this.rate) {
    this.blocks = [];
    this.samples = 0;
    this.flowing = false;
    this.deadline = 0;
    this.rate = rate;
  }
  push(block: UsbBlock) {
    this.blocks.push(block);
    this.samples += block.data.byteLength / 2;
    let dropped = 0;
    while (this.samples > this.rate * 0.4 && this.blocks.length > 1) {
      this.samples -= this.blocks.shift()!.data.byteLength / 2;
      dropped++;
    }
    return dropped;
  }
  take(now: number): UsbBlock | undefined {
    if (!this.flowing) {
      if (this.samples < this.rate * 0.2) return;
      this.flowing = true;
      this.deadline = now;
    }
    if (now < this.deadline) return;
    const block = this.blocks.shift();
    if (!block) {
      this.flowing = false;
      return;
    }
    const samples = block.data.byteLength / 2;
    this.samples -= samples;
    // Preserve sample time through ordinary timer jitter. Limit catch-up after
    // a long scheduling stall so old I/Q cannot flood the audio worker.
    this.deadline =
      Math.max(now - 50, this.deadline) + (samples * 1000) / this.rate;
    return block;
  }
}
