import { expect, test, type Page } from "@playwright/test";
import { enterFrequency } from "./tuning";
test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Synthetic preference acceptance only",
);

async function choose(page: Page, label: string, value: string) {
  await page.getByRole("combobox", { name: label, exact: true }).click();
  await page.getByRole("option", { name: value, exact: true }).click();
}
test("restores receiver, source, device, volume and spectrum preferences without restarting reception", async ({
  page,
}) => {
  await page.goto("/");
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await page.getByLabel("Volume", { exact: true }).fill("0");
  await enterFrequency(page, "101300000");
  await choose(page, "Audio mode", "Mono");
  await choose(page, "Demodulation", "Narrowband FM (NFM)");
  await page.getByLabel("Bandwidth", { exact: true }).fill("18000");
  await page.getByLabel("Bandwidth", { exact: true }).press("Enter");
  await choose(page, "De-emphasis", "75 µs");
  await page
    .getByRole("checkbox", { name: "Noise reduction", exact: true })
    .check();
  await page.getByRole("checkbox", { name: "High pass", exact: true }).check();
  await page.getByLabel("High pass Hz", { exact: true }).fill("450");
  await page.getByLabel("High pass Hz", { exact: true }).press("Enter");
  await page
    .getByRole("button", { name: "Source settings", exact: true })
    .click();
  await page
    .getByRole("checkbox", { name: "Tuner AGC", exact: true })
    .uncheck();
  const gain = page.getByLabel("Gain", { exact: true });
  await gain.fill("21.3");
  await gain.press("ArrowRight");
  await page.getByLabel("PPM correction", { exact: true }).fill("-7");
  await page.getByLabel("PPM correction", { exact: true }).press("Enter");
  await page
    .getByRole("checkbox", { name: "I/Q correction", exact: true })
    .uncheck();
  await choose(page, "Decimation", "1 / 4");
  await page
    .getByRole("button", { name: "Close source settings", exact: true })
    .click();
  await choose(page, "Display span", "500 kHz");
  await page
    .getByRole("button", { name: "Center on tuned frequency", exact: true })
    .click();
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
  await page.reload();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await expect(
    page.getByRole("button", { name: "Stop", exact: true }),
  ).toHaveCount(0);
  await expect(page).toHaveTitle("kanade.rs ･ 000.101.300.000 Hz");
  await expect(
    page.getByRole("combobox", { name: "Demodulation", exact: true }),
  ).toHaveText("Narrowband FM (NFM)");
  await expect(
    page.getByRole("combobox", { name: "Audio mode", exact: true }),
  ).toHaveText("Mono");
  await expect(
    page.getByRole("combobox", { name: "Audio mode", exact: true }),
  ).toBeDisabled();
  await expect(page.getByLabel("Bandwidth", { exact: true })).toHaveValue(
    "18000",
  );
  await expect(page.getByLabel("Volume", { exact: true })).toHaveValue("0");
  await expect(
    page.getByRole("combobox", { name: "De-emphasis", exact: true }),
  ).toHaveText("75 µs");
  await expect(page.getByLabel("High pass Hz", { exact: true })).toHaveValue(
    "450",
  );
  await expect(
    page.getByRole("checkbox", { name: "Noise reduction", exact: true }),
  ).toBeChecked();
  await expect(
    page.getByRole("combobox", { name: "Display span", exact: true }),
  ).toHaveText("500 kHz");
  await expect(
    page.locator('canvas[aria-label="Spectrum · click to tune"]'),
  ).toHaveAttribute("data-center", "101300000");
  await page.getByLabel("Volume", { exact: true }).fill("0.23");
  await page
    .getByRole("button", { name: "Source settings", exact: true })
    .click();
  await expect(page.getByLabel("PPM correction", { exact: true })).toHaveValue(
    "-7",
  );
  await expect(gain).toHaveValue("21.4");
  await expect(
    page.getByRole("checkbox", { name: "I/Q correction", exact: true }),
  ).not.toBeChecked();
  await expect(
    page.getByRole("combobox", { name: "Decimation", exact: true }),
  ).toHaveText("1 / 4");
  await page
    .getByRole("button", { name: "Close source settings", exact: true })
    .click();
  await page.reload();
  await expect(page.getByLabel("Volume", { exact: true })).toHaveValue("0.23");
  await enterFrequency(page, "1766000001");
  await expect(page.getByTestId("receiver-error")).toContainText("between");
  await page.reload();
  await expect(page).toHaveTitle("kanade.rs ･ 000.101.300.000 Hz");
  const saved = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("kanade.preferences")!),
  );
  expect(saved.state.device).toBe("test-iq");
  expect(Object.keys(saved.state).sort()).toEqual([
    "centered",
    "device",
    "settings",
    "source",
    "span",
    "volume",
  ]);
  await page.evaluate(() =>
    localStorage.setItem("kanade.preferences", "{broken"),
  );
  await page.reload();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await expect(page).toHaveTitle("kanade.rs ･ 000.080.000.000 Hz");
});
