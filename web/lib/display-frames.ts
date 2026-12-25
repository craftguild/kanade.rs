export const DISPLAY_FPS = 60;
const NARROW_DISPLAY_FPS = 15;

export function watchDisplayFps(update: (fps: number) => void) {
  const narrow = window.matchMedia("(width < 40rem)");
  const apply = () => update(narrow.matches ? NARROW_DISPLAY_FPS : DISPLAY_FPS);
  narrow.addEventListener("change", apply);
  apply();
  return () => narrow.removeEventListener("change", apply);
}

export class DisplayFrames {
  private previous: number | undefined;
  private interval = 1000 / DISPLAY_FPS;

  constructor(private readonly toleranceMs = 0) {}

  reset(fps?: number) {
    if (fps !== undefined) this.interval = 1000 / fps;
    this.previous = undefined;
  }

  due(now: number): boolean {
    if (this.previous === undefined) {
      this.previous = now;
      return true;
    }
    const elapsed = Math.floor(
      (now - this.previous + this.toleranceMs + 0.001) / this.interval,
    );
    if (elapsed < 1) return false;
    // Keep the frame phase; rounding each interval to an input event drifts.
    this.previous += elapsed * this.interval;
    return true;
  }
}
