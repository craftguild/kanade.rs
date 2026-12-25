import { expect, test, type Page } from "@playwright/test";
import { measureDisplay } from "./display-measurement";
import { measureAudioDynamics } from "./audio-dynamics";
import { enterFrequency } from "./tuning";
test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Synthetic source acceptance only",
);

async function choose(page: Page, label: string, option: string) {
  await page.getByRole("combobox", { name: label, exact: true }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

test("generic settings, keyboard controls and dynamic title", async ({
  page,
}) => {
  await page.goto("/");
  await expect(
    page.getByText("CRAFTGUILD · SOFTWARE DEFINED RADIO", { exact: true }),
  ).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready);
  expect(
    await page
      .locator("body")
      .evaluate((element) => getComputedStyle(element).fontFamily),
  ).toContain("IBM Plex Mono");
  await page.getByLabel("Volume", { exact: true }).fill("0");
  for (const name of ["Direct sampling", "Bias T", "RTL AGC"])
    await expect(page.getByLabel(name, { exact: true })).toHaveCount(0);
  await page
    .getByRole("button", { name: "Source settings", exact: true })
    .click();
  await expect(
    page.getByRole("checkbox", { name: "Tuner AGC", exact: true }),
  ).toBeEnabled();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await choose(page, "Decimation", "1 / 4");
  await expect(
    page.getByRole("combobox", { name: "Decimation", exact: true }),
  ).toHaveText("1 / 4");
  await page
    .getByRole("button", { name: "Close source settings", exact: true })
    .click();
  await expect(
    page.getByRole("checkbox", { name: "Decode RDS", exact: true }),
  ).toHaveCount(0);
  const reduction = page.getByRole("checkbox", {
    name: "Noise reduction",
    exact: true,
  });
  await reduction.click();
  await expect(reduction).toBeChecked();
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  for (const mode of [
    "Narrowband FM (NFM)",
    "Amplitude modulation (AM)",
    "Double sideband (DSB)",
    "Upper sideband (USB)",
    "Continuous wave (CW)",
    "Lower sideband (LSB)",
    "Raw I/Q (RAW)",
    "Wideband FM (WFM)",
  ]) {
    await choose(page, "Demodulation", mode);
    await expect(
      page.getByRole("combobox", { name: "Demodulation", exact: true }),
    ).toHaveText(mode);
    await expect(
      page.getByRole("button", { name: "Stop", exact: true }),
    ).toBeEnabled();
  }
  await expect(page.getByText("STEREO", { exact: true })).toBeVisible();
  const combo = page.getByRole("combobox", {
    name: "Demodulation",
    exact: true,
  });
  await combo.focus();
  await combo.press("ArrowDown");
  await expect(combo).toHaveAttribute("aria-expanded", "true");
  await combo.press("Escape");
  await expect(combo).toHaveAttribute("aria-expanded", "false");
  await page
    .getByRole("spinbutton", {
      name: "Frequency digit · 100000 Hz",
      exact: true,
    })
    .press("ArrowUp");
  await expect(page).toHaveTitle("kanade.rs ･ 000.080.100.000 Hz");
  await expect
    .poll(
      async () =>
        +(await page
          .getByTestId("audio-levels")
          .getAttribute("data-played-frames"))!,
    )
    .toBeGreaterThan(1000);
  await expect(page.getByTestId("receiver-error")).not.toBeVisible();
  await enterFrequency(page, "1000000000");
  await expect(page).toHaveTitle("kanade.rs ･ 001.000.000.000 Hz");
  await enterFrequency(page, "001.766.000.000");
  await expect(page).toHaveTitle("kanade.rs ･ 001.766.000.000 Hz");
  await expect(
    page.getByRole("button", { name: "Stop", exact: true }),
  ).toBeEnabled();
  await expect(page.getByTestId("receiver-error")).not.toBeVisible();
  await expect(
    page.getByRole("combobox", { name: "Demodulation", exact: true }),
  ).toHaveText("Wideband FM (WFM)");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(
    page.getByRole("combobox", { name: "Receiver device", exact: true }),
  ).toBeEnabled();
});

test("receives IQ through Wasm, plays PCM, retunes and reconnects", async ({
  page,
}) => {
  // Test audio-time ballistics and visible values without the decorative
  // 17 ms CSS interpolation aliasing a slow headless compositor's frames.
  await page.emulateMedia({ reducedMotion: "reduce" });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/");
  await expect(page).toHaveTitle("kanade.rs ･ 000.080.000.000 Hz");
  await expect(
    page.getByText("Connection and audio diagnostics", { exact: true }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("region", { name: "Audio levels", exact: true }),
  ).toBeVisible();
  await expect(
    page
      .getByRole("region", { name: "Spectrum analyzer", exact: true })
      .getByRole("meter"),
  ).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "kanade.rs", exact: true }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await page.getByLabel("Volume", { exact: true }).fill("0");
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Stop", exact: true }),
  ).toBeEnabled();
  await expect
    .poll(
      async () =>
        +(await page
          .getByTestId("audio-levels")
          .getAttribute("data-played-frames"))!,
    )
    .toBeGreaterThan(1000);
  await expect
    .poll(
      async () =>
        +(await page
          .getByRole("meter", { name: "Left audio level", exact: true })
          .getAttribute("data-peak"))!,
    )
    .toBeGreaterThan(0.01);
  await expect(page.getByText("STEREO", { exact: true })).toBeVisible();
  await expect
    .poll(async () => {
      const left = +(await page
        .getByRole("meter", { name: "Left audio level", exact: true })
        .getAttribute("data-peak"))!;
      const right = +(await page
        .getByRole("meter", { name: "Right audio level", exact: true })
        .getAttribute("data-peak"))!;
      return left > right * 1.2 && right > 0.01;
    })
    .toBe(true);
  await measureDisplay(page, test.info());
  await measureAudioDynamics(page, test.info());
  const waterfall = page.locator('canvas[aria-label="Waterfall"]');
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  const rows = (await waterfall.getAttribute("data-history-rows"))!;
  expect(+rows).toBeGreaterThan(0);
  const originalSize = page.viewportSize()!;
  await page.setViewportSize({ width: 1024, height: 900 });
  await expect
    .poll(async () =>
      waterfall.evaluate((canvas: HTMLCanvasElement) =>
        Math.abs(
          canvas.width - Math.round(canvas.clientWidth * devicePixelRatio),
        ),
      ),
    )
    .toBe(0);
  await expect(waterfall).toHaveAttribute("data-history-rows", rows);
  const colors = await waterfall.evaluate((canvas: HTMLCanvasElement) => {
    const row = +canvas.dataset.historyRows! * 2 - 1;
    const pixels = canvas
      .getContext("2d")!
      .getImageData(0, row, canvas.width, 1).data;
    const colors = new Set<string>();
    for (let x = 0; x < pixels.length; x += 4)
      colors.add(`${pixels[x]},${pixels[x + 1]},${pixels[x + 2]}`);
    return colors.size;
  });
  expect(
    colors,
    "Retained waterfall data must be repainted after an idle resize",
  ).toBeGreaterThan(1);
  await page.screenshot({
    path: `test-results/resized-history-${test.info().project.name}.png`,
    fullPage: true,
  });
  await page.setViewportSize(originalSize);
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Stop", exact: true }),
  ).toBeEnabled();
  await expect
    .poll(
      async () =>
        +(await page
          .getByTestId("audio-levels")
          .getAttribute("data-played-frames"))!,
    )
    .toBeGreaterThan(1000);
  await page.screenshot({
    path: `test-results/display-${test.info().project.name}.png`,
    fullPage: true,
  });
  await choose(page, "Demodulation", "Amplitude modulation (AM)");
  await enterFrequency(page, "594000");
  await expect(page).toHaveTitle("kanade.rs ･ 000.000.594.000 Hz");
  await expect(page.getByText("MONO", { exact: true })).toBeVisible();
  await enterFrequency(page, "9595000");
  await expect(page).toHaveTitle("kanade.rs ･ 000.009.595.000 Hz");
  await enterFrequency(page, "128800000");
  await expect(page).toHaveTitle("kanade.rs ･ 000.128.800.000 Hz");
  await expect(
    page.getByRole("combobox", { name: "Demodulation", exact: true }),
  ).toHaveText("Amplitude modulation (AM)");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Stop", exact: true }),
  ).toBeEnabled();
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await expect(
    page.getByRole("combobox", { name: "Receiver device", exact: true }),
  ).toBeEnabled();
  await expect(page.getByTestId("receiver-error")).not.toBeVisible();
  expect(errors).toEqual([]);
});

test("changes display cadence across the phone breakpoint during reception", async ({
  page,
}, info) => {
  await page.setViewportSize({ width: 639, height: 900 });
  await page.goto("/");
  await page.getByLabel("Volume", { exact: true }).fill("0");
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect(page.getByText("STEREO", { exact: true })).toBeVisible();

  const first = await measureDisplay(page, info);
  await page.setViewportSize({ width: 640, height: 900 });
  const wide = await measureDisplay(page, info);
  await page.setViewportSize({ width: 639, height: 900 });
  const last = await measureDisplay(page, info);

  for (const narrow of [first, last]) {
    expect(narrow.frames / narrow.seconds).toBeLessThanOrEqual(18);
    expect(narrow.audioFrames / narrow.seconds).toBeLessThanOrEqual(18);
  }
  // A slow headless compositor can limit desktop presentation below its target.
  if (wide.rafFrames / wide.seconds >= 40) {
    expect(wide.frames / wide.seconds).toBeGreaterThan(20);
    expect(wide.audioFrames / wide.seconds).toBeGreaterThan(20);
  }
  expect(wide.before.playedFrames).toBeGreaterThanOrEqual(
    first.after.playedFrames,
  );
  expect(last.before.playedFrames).toBeGreaterThanOrEqual(
    wide.after.playedFrames,
  );
  await page.getByRole("button", { name: "Stop", exact: true }).click();
});

test("reports invalid frequency and renders a narrow layout", async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 1000 });
  await page.goto("/");
  for (const name of [
    "FM broadcast",
    "Medium wave",
    "Shortwave",
    "Airband",
    "Custom",
  ])
    await expect(page.getByRole("tab", { name, exact: true })).toHaveCount(0);
  await expect(page.getByLabel("Snap interval", { exact: true })).toHaveCount(
    0,
  );
  await enterFrequency(page, "1766000001");
  await expect(page.getByTestId("receiver-error")).toContainText("between");
  await expect(page).toHaveTitle("kanade.rs ･ 000.080.000.000 Hz");
  await enterFrequency(page, "000.999.999.999");
  const ones = page.getByRole("spinbutton", {
    name: "Frequency digit · 1 Hz",
    exact: true,
  });
  const box = (await ones.boundingBox())!;
  await ones.click({ position: { x: box.width / 2, y: box.height / 4 } });
  await expect(page).toHaveTitle("kanade.rs ･ 001.000.000.000 Hz");
  await ones.click({ position: { x: box.width / 2, y: (box.height * 3) / 4 } });
  await expect(page).toHaveTitle("kanade.rs ･ 000.999.999.999 Hz");
  await ones.press("ArrowUp");
  await expect(page).toHaveTitle("kanade.rs ･ 001.000.000.000 Hz");
  await page
    .getByRole("spinbutton", {
      name: "Frequency digit · 100000 Hz",
      exact: true,
    })
    .press("ArrowDown");
  await expect(page).toHaveTitle("kanade.rs ･ 000.999.900.000 Hz");
  await enterFrequency(page, "100000");
  await expect(ones).toHaveAttribute("aria-valuenow", "100000");
  await ones.press("ArrowDown");
  await expect(page).toHaveTitle("kanade.rs ･ 000.000.100.000 Hz");
  await enterFrequency(page, "1766000000");
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(overflow).toBe(false);
  await page.screenshot({
    path: `test-results/tuning-${test.info().project.name}.png`,
    fullPage: true,
  });
});
