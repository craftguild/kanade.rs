import { expect, test } from "@playwright/test";
test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Synthetic audio policy acceptance only",
);

test("audio mode controls WFM/AM output, persists and remains unavailable for mono-only demodulators", async ({
  page,
}) => {
  await page.goto("/");
  const mode = page.getByRole("combobox", { name: "Audio mode", exact: true });
  const choose = async (value: string) => {
    await mode.click();
    await page.getByRole("option", { name: value, exact: true }).click();
  };
  await expect(mode).toHaveText("Auto");
  await choose("Mono");
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect(page.getByText("MONO", { exact: true })).toBeVisible();
  await choose("Force Stereo");
  await expect(page.getByText("STEREO", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await page.reload();
  await expect(mode).toHaveText("Force Stereo");
  await page
    .getByRole("combobox", { name: "Demodulation", exact: true })
    .click();
  await page
    .getByRole("option", { name: "Amplitude modulation (AM)", exact: true })
    .click();
  await expect(mode).toBeEnabled();
  await expect(mode).toHaveText("Force Stereo");
  await page
    .getByRole("combobox", { name: "Demodulation", exact: true })
    .click();
  await page
    .getByRole("option", { name: "Narrowband FM (NFM)", exact: true })
    .click();
  await expect(mode).toBeDisabled();
  await expect(mode).toHaveText("Mono");
  await page
    .getByRole("combobox", { name: "Demodulation", exact: true })
    .click();
  await page
    .getByRole("option", { name: "Wideband FM (WFM)", exact: true })
    .click();
  await expect(mode).toBeEnabled();
  await expect(mode).toHaveText("Force Stereo");
  await choose("Auto");
});
