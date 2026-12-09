export const DISPLAY_FPS = 60;
const INTERVAL = 1000 / DISPLAY_FPS;

export class DisplayFrames {
  private previous: number | undefined;

  constructor(private readonly toleranceMs = 0) {}

  due(now: number): boolean {
    if (this.previous === undefined) {
      this.previous = now;
      return true;
    }
    const elapsed = Math.floor(
      (now - this.previous + this.toleranceMs + 0.001) / INTERVAL,
    );
    if (elapsed < 1) return false;
    // Keep the frame phase; rounding each interval to an input event drifts.
    this.previous += elapsed * INTERVAL;
    return true;
  }
}
