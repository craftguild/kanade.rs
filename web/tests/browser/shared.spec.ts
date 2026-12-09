import { expect, test, type Page } from "@playwright/test";
import { enterFrequency } from "./tuning";
import { observeReceiver } from "./receiver-events";
import { observePlayback } from "./audio-playback";
test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Synthetic shared-source acceptance only",
);
const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });

test("shares capture, subscribes to tuning limits and keeps independent audio after peer retunes or disconnects", async ({
  page,
  context,
}) => {
  const played = await observePlayback(context);
  const other = await context.newPage();
  const events = [observeReceiver(page), observeReceiver(other)];
  const errors: string[] = [];
  for (const view of [page, other]) {
    view.on("pageerror", (error) => errors.push(error.message));
    await view.goto("/");
    await view.bringToFront();
    await expect(button(view, "Listen")).toBeEnabled();
    await view.getByLabel("Volume", { exact: true }).fill("0");
  }
  try {
    await page.bringToFront();
    await page
      .getByRole("combobox", { name: "Display span", exact: true })
      .click();
    await page
      .getByRole("option", { name: "Full capture", exact: true })
      .click();
    await button(page, "Listen").click();
    await expect(page.getByTestId("tuning-range")).toHaveCount(0);
    await expect.poll(() => events[0]()?.subscriberCount).toBe(1);
    expect(events[0]()?.tuningMinHz).toBe(100000);
    expect(events[0]()?.tuningMaxHz).toBe(1766000000);
    await other.bringToFront();
    await enterFrequency(other, "80700000");
    await button(other, "Listen").click();
    await expect(button(other, "Stop")).toBeEnabled();
    await expect.poll(() => events[0]()?.subscriberCount).toBe(2);
    expect(events[0]()?.tuningMinHz).toBe(78788000);
    expect(events[0]()?.tuningMaxHz).toBe(82612000);
    for (const view of [page, other]) {
      await view.bringToFront();
      await expect.poll(() => played(view)).toBeGreaterThan(1000);
    }
    await button(other, "Source settings").click();
    await expect(
      other.getByLabel("PPM correction", { exact: true }),
    ).toBeDisabled();
    await expect(
      other.getByRole("checkbox", { name: "I/Q correction", exact: true }),
    ).toBeEnabled();
    await button(other, "Close source settings").click();
    await enterFrequency(other, "81900000");
    await expect(other).toHaveTitle("kanade.rs ･ 000.081.900.000 Hz");
    await expect(page).toHaveTitle("kanade.rs ･ 000.080.000.000 Hz");
    await expect.poll(() => events[0]()?.tuningMinHz).toBe(79988000);
    const spectrum = page.locator(
      'canvas[aria-label="Spectrum · click to tune"]',
    );
    await page.bringToFront();
    await expect(spectrum).toHaveAttribute("data-center", "80944000");
    await other.bringToFront();
    await button(other, "Center on tuned frequency").click();
    await page.bringToFront();
    await expect(spectrum).toHaveAttribute("data-center", "80956000");
    const before = await played(page);
    await expect.poll(() => played(page)).toBeGreaterThan(before + 1000);
    await other.bringToFront();
    await enterFrequency(other, "90000000");
    await expect(other.getByTestId("receiver-error")).toContainText(
      "000.078.088.000 and 000.081.912.000 Hz",
    );
    await expect(other).toHaveTitle("kanade.rs ･ 000.081.900.000 Hz");
    await expect(page.getByTestId("receiver-error")).toHaveCount(0);
    await page.bringToFront();
    await button(page, "Stop").click();
    await expect.poll(() => events[1]()?.subscriberCount).toBe(1);
    expect(events[1]()?.tuningMinHz).toBe(100000);
    expect(events[1]()?.tuningMaxHz).toBe(1766000000);
    await other.bringToFront();
    const continuing = await played(other);
    await expect.poll(() => played(other)).toBeGreaterThan(continuing + 1000);
    await button(other, "Source settings").click();
    const ppm = other.getByLabel("PPM correction", { exact: true });
    await expect(ppm).toBeEnabled();
    await ppm.fill("4");
    await ppm.press("Enter");
    await expect(ppm).toHaveValue("4");
    await button(other, "Close source settings").click();
    await enterFrequency(other, "101300000");
    await expect(other).toHaveTitle("kanade.rs ･ 000.101.300.000 Hz");
    await expect(other.getByTestId("receiver-error")).toHaveCount(0);
    expect(errors).toEqual([]);
  } finally {
    await other.close();
  }
});
