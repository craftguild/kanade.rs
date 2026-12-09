import { expect, test, type Locator } from "@playwright/test";

test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Uses isolated synthetic reception",
);

async function expectForeground(option: Locator) {
  await expect
    .poll(() =>
      option.evaluate((element) => {
        const box = element.getBoundingClientRect();
        const hit = document.elementFromPoint(
          box.left + box.width / 2,
          box.top + box.height / 2,
        );
        return hit !== null && element.contains(hit);
      }),
    )
    .toBe(true);
}

test("recording formats remain selectable over the modal footer", async ({
  page,
}) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Rec", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Record", exact: true });
  const format = dialog.getByRole("combobox", { name: "Format", exact: true });
  for (const name of ["I/Q (RAW)", "FLAC", "MP3", "WAV"]) {
    await format.click();
    const option = page.getByRole("option", { name, exact: true });
    await expectForeground(option);
    if (name === "I/Q (RAW)")
      await page.screenshot({
        path: test.info().outputPath("record-format-foreground.png"),
      });
    await option.click();
    await expect(format).toHaveText(name);
    await expect(page.getByRole("listbox")).toHaveCount(0);
  }
  await format.click();
  await format.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await expect(format).toBeFocused();
  await format.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("schedule dropdown stays in front and follows scrolling and resizing", async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 600 });
  await page.goto("/");
  await page.getByRole("button", { name: "New schedule", exact: true }).click();
  const dialog = page.getByRole("dialog", {
    name: "New schedule",
    exact: true,
  });
  const format = dialog.getByRole("combobox", { name: "Format", exact: true });
  await format.evaluate((element) => element.scrollIntoView({ block: "end" }));
  await format.click();
  const list = page.getByRole("listbox", { name: "Format", exact: true });
  const option = list.getByRole("option", { name: "I/Q (RAW)", exact: true });
  await expectForeground(option);
  const trigger = (await format.boundingBox())!;
  const popup = (await list.boundingBox())!;
  expect(popup.y + popup.height).toBeLessThanOrEqual(trigger.y);
  const body = dialog.getByTestId("dialog-body");
  await body.evaluate((element) => (element.scrollTop += 24));
  await expect
    .poll(async () => {
      const button = (await format.boundingBox())!;
      const dropdown = (await list.boundingBox())!;
      return Math.abs(dropdown.y + dropdown.height + 4 - button.y);
    })
    .toBeLessThan(1);
  await page.setViewportSize({ width: 320, height: 540 });
  // ResizeObserver and resize handlers run after the viewport command returns.
  // An option's center can already be clickable while its old right edge is
  // still outside the new viewport, so wait for containment independently.
  await expect
    .poll(async () => {
      const resized = (await list.boundingBox())!;
      return {
        left: resized.x >= 0,
        right: resized.x + resized.width <= 320,
        top: resized.y >= 0,
        bottom: resized.y + resized.height <= 540,
      };
    })
    .toEqual({ left: true, right: true, top: true, bottom: true });
  await expectForeground(option);
  await option.click();
  await expect(format).toHaveText("I/Q (RAW)");
  await format.click();
  await dialog
    .getByRole("heading", { name: "New schedule", exact: true })
    .click();
  await expect(list).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
});
