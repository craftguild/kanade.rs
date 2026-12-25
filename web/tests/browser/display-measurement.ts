import { expect, type Page, type TestInfo } from "@playwright/test";

export async function measureDisplay(page: Page, info: TestInfo) {
  const result = await page.evaluate(async () => {
    const canvas = document.querySelector<HTMLCanvasElement>(
      'canvas[aria-label="Spectrum · click to tune"]',
    )!;
    const context = canvas.getContext("2d")!;
    const original = context.clearRect;
    const audio = document.querySelector<HTMLElement>(
      '[data-testid="audio-levels"]',
    )!;
    const counters = () => {
      return {
        underruns: +(audio.dataset.underruns ?? 0),
        audioDrops: +(audio.dataset.audioDrops ?? 0),
        iqDrops: +(
          document.querySelector<HTMLElement>('[data-testid="iq-drops"]')
            ?.dataset.value ?? 0
        ),
        playedFrames: +(audio.dataset.playedFrames ?? 0),
      };
    };
    let frames = 0,
      rafFrames = 0,
      audioFrames = 0,
      animation = 0;
    const observer = new MutationObserver((records) => {
      audioFrames += records.length;
    });
    observer.observe(audio, {
      attributes: true,
      attributeFilter: ["data-played-frames"],
    });
    function repaint() {
      rafFrames++;
      animation = requestAnimationFrame(repaint);
    }
    animation = requestAnimationFrame(repaint);
    context.clearRect = (
      ...args: Parameters<CanvasRenderingContext2D["clearRect"]>
    ) => {
      frames++;
      original.apply(context, args);
    };
    const before = counters();
    const start = performance.now();
    try {
      await new Promise((resolve) => setTimeout(resolve, 3000));
      return {
        frames,
        rafFrames,
        audioFrames,
        seconds: (performance.now() - start) / 1000,
        before,
        after: counters(),
      };
    } finally {
      context.clearRect = original;
      cancelAnimationFrame(animation);
      observer.disconnect();
    }
  });
  expect(result.frames).toBeGreaterThan(0);
  expect(result.after.playedFrames).toBeGreaterThan(result.before.playedFrames);
  console.info(
    `Display refresh: ${(result.frames / result.seconds).toFixed(1)} fps; audio: ${(result.audioFrames / result.seconds).toFixed(1)} fps; rAF: ${(result.rafFrames / result.seconds).toFixed(1)} fps; interruptions: ${JSON.stringify(
      {
        underruns: result.after.underruns - result.before.underruns,
        audioDrops: result.after.audioDrops - result.before.audioDrops,
        iqDrops: result.after.iqDrops - result.before.iqDrops,
      },
    )}`,
  );
  await info.attach("display-refresh", {
    body: JSON.stringify(result),
    contentType: "application/json",
  });
  return result;
}
