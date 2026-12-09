import { expect, type Page, type TestInfo } from "@playwright/test";

const MIN_OBSERVATION_MS = 3200;
const MAX_OBSERVATION_MS = 12_000;
const MIN_DB_RANGE = 12;
const MIN_FILL_RANGE = 0.2;
const MIN_PEAK_ABOVE_LIVE_DB = 6;

export async function measureAudioDynamics(page: Page, info: TestInfo) {
  await page.bringToFront();
  const observation = await page.evaluate(
    async (limits) => {
      const meters = Array.from(
        document.querySelectorAll<HTMLElement>('[role="meter"]'),
      );
      const samples: { db: number; fill: number; peak: number }[][] = [[], []];
      const started = performance.now();
      const summary = () =>
        samples.map((values) => ({
          count: values.length,
          dbRange:
            Math.max(...values.map((v) => v.db)) -
            Math.min(...values.map((v) => v.db)),
          fillRange:
            Math.max(...values.map((v) => v.fill)) -
            Math.min(...values.map((v) => v.fill)),
          peakAboveLive: Math.max(
            ...values.map(
              (v) => 20 * Math.log10(Math.max(v.peak, 1e-6)) - v.db,
            ),
          ),
        }));
      await new Promise<void>((resolve) => {
        let frame = 0;
        const finish = () => {
          cancelAnimationFrame(frame);
          clearTimeout(deadline);
          resolve();
        };
        const deadline = setTimeout(finish, limits.maximumMs);
        function sample() {
          meters.forEach((meter, channel) => {
            const mask = meter.firstElementChild!;
            const scale = new DOMMatrixReadOnly(
              getComputedStyle(mask).transform,
            ).a;
            samples[channel].push({
              db: +meter.getAttribute("aria-valuenow")!,
              fill: 1 - scale,
              peak: +(meter.dataset.peak ?? 0),
            });
          });
          const observed = summary().every(
            (channel) =>
              channel.dbRange > limits.dbRange &&
              channel.fillRange > limits.fillRange &&
              channel.peakAboveLive > limits.peakAboveLive,
          );
          // A slow compositor can paint only a few frames in 3.2 seconds.
          // Keep the same assertions while allowing it to observe a full change.
          if (performance.now() - started >= limits.minimumMs && observed)
            finish();
          else frame = requestAnimationFrame(sample);
        }
        frame = requestAnimationFrame(sample);
      });
      return { elapsedMs: performance.now() - started, channels: summary() };
    },
    {
      minimumMs: MIN_OBSERVATION_MS,
      maximumMs: MAX_OBSERVATION_MS,
      dbRange: MIN_DB_RANGE,
      fillRange: MIN_FILL_RANGE,
      peakAboveLive: MIN_PEAK_ABOVE_LIVE_DB,
    },
  );
  console.info(`Audio dynamics: ${JSON.stringify(observation)}`);
  await info.attach("audio-dynamics", {
    body: JSON.stringify(observation),
    contentType: "application/json",
  });
  for (const channel of observation.channels) {
    expect(
      channel.dbRange,
      "RMS must follow the changing program",
    ).toBeGreaterThan(MIN_DB_RANGE);
    expect(
      channel.fillRange,
      "The visible meter fill must move with RMS",
    ).toBeGreaterThan(MIN_FILL_RANGE);
    expect(
      channel.peakAboveLive,
      "The held peak must remain above a falling live level",
    ).toBeGreaterThan(MIN_PEAK_ABOVE_LIVE_DB);
  }
}
