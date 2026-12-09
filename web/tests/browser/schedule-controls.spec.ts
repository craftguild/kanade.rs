import { expect, test } from "@playwright/test";
import { enterFrequency } from "./tuning";

test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Uses isolated synthetic reception",
);

test("frequency stepper changes exactly 100 kHz and respects editing and bounds", async ({
  page,
}) => {
  await page.goto("/");
  const up = page.getByRole("button", {
    name: "Increase frequency",
    exact: true,
  });
  const down = page.getByRole("button", {
    name: "Decrease frequency",
    exact: true,
  });
  await enterFrequency(page, "80294105");
  await up.click();
  await expect(page).toHaveTitle("kanade.rs ･ 000.080.394.105 Hz");
  await down.click();
  await expect(page).toHaveTitle("kanade.rs ･ 000.080.294.105 Hz");
  await page
    .getByRole("button", { name: "Edit frequency", exact: true })
    .click();
  await expect(up).toBeDisabled();
  await expect(down).toBeDisabled();
  const input = page.getByRole("textbox", {
    name: "Frequency Hz",
    exact: true,
  });
  await input.fill("100000");
  await input.press("Enter");
  await expect(down).toBeDisabled();
  await expect(up).toBeEnabled();
  await enterFrequency(page, "1766000000");
  await expect(up).toBeDisabled();
  await enterFrequency(page, "80294105");
  await page.getByLabel("Volume", { exact: true }).fill("0");
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await up.click();
  await expect(page).toHaveTitle("kanade.rs ･ 000.080.394.105 Hz");
  await expect
    .poll(
      async () =>
        +(await page
          .getByTestId("audio-levels")
          .getAttribute("data-played-frames"))!,
    )
    .toBeGreaterThan(1000);
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await page.reload();
  await expect(page).toHaveTitle("kanade.rs ･ 000.080.394.105 Hz");
});

test("new schedule uses the same missing-device message and stays out of Schedules", async ({
  page,
  request,
}) => {
  const original = (
    await (
      await request.post("/graphql", {
        data: { query: "{devices{id name serial}}" },
      })
    ).json()
  ).data.devices;
  try {
    await page.goto("/");
    const rec = page.getByRole("button", { name: "Rec", exact: true });
    await expect(rec).toBeEnabled();
    await rec.click();
    const recording = page.getByRole("dialog", {
      name: "Record",
      exact: true,
    });
    const start = recording.getByRole("button", {
      name: "Start recording",
      exact: true,
    });
    await expect(start).toBeEnabled();
    await request.post("/_test/devices", { data: [] });
    await expect(start).toBeDisabled();
    await recording
      .getByRole("button", { name: "Close dialog", exact: true })
      .click();
    await expect(
      page.getByRole("button", { name: "Listen", exact: true }),
    ).toBeDisabled();
    await expect(rec).toBeDisabled();
    await expect(
      page.getByRole("combobox", { name: "Receiver device", exact: true }),
    ).toHaveText("No USB receiver found");
    await page
      .getByRole("button", { name: "New schedule", exact: true })
      .click();
    const dialog = page.getByRole("dialog", {
      name: "New schedule",
      exact: true,
    });
    const device = dialog.getByRole("combobox", {
      name: "Receiver device",
      exact: true,
    });
    await expect(device).toHaveText("No USB receiver found");
    await expect(device).toBeDisabled();
    await expect(
      dialog.getByRole("button", { name: "Save schedule", exact: true }),
    ).toBeDisabled();
    await dialog
      .getByRole("button", { name: "Close dialog", exact: true })
      .click();
    await page.getByRole("tab", { name: "Schedules", exact: true }).click();
    await expect(
      page.getByRole("button", { name: "New schedule", exact: true }),
    ).toBeHidden();
  } finally {
    await request.post("/_test/devices", { data: original });
  }
});

test("schedule actions stay fixed and enforce required fields", async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 700 });
  let creates = 0;
  page.on("request", (request) => {
    if (
      request.url().endsWith("/graphql") &&
      request.method() === "POST" &&
      request.postData()?.includes("createRecordingSchedule(")
    )
      creates++;
  });
  await page.goto("/");
  await page.getByRole("button", { name: "New schedule", exact: true }).click();
  const dialog = page.getByRole("dialog", {
    name: "New schedule",
    exact: true,
  });
  const name = dialog.getByRole("textbox", {
    name: "Schedule name",
    exact: true,
  });
  await expect(
    name.locator("..").getByText("required", { exact: true }),
  ).toBeVisible();
  await expect(
    dialog.getByRole("combobox", { name: "Receiver device", exact: true }),
  ).toHaveAttribute("aria-required", "true");
  await expect(
    dialog.getByRole("combobox", { name: "Format", exact: true }),
  ).toHaveAttribute("aria-required", "true");
  await expect(
    dialog.getByText("Schedule changes apply to future recordings.", {
      exact: true,
    }),
  ).toHaveCount(0);
  const save = dialog
    .locator("footer")
    .getByRole("button", { name: "Save schedule", exact: true });
  const cancel = dialog
    .locator("footer")
    .getByRole("button", { name: "Cancel", exact: true });
  await expect(save).toBeEnabled();
  const before = (await save.boundingBox())!;
  const body = dialog.getByTestId("dialog-body");
  expect(
    await body.evaluate(
      (element) => element.scrollHeight > element.clientHeight,
    ),
  ).toBe(true);
  await body.evaluate((element) => (element.scrollTop = element.scrollHeight));
  await expect(save).toBeInViewport();
  await expect(cancel).toBeInViewport();
  expect(Math.abs((await save.boundingBox())!.y - before.y)).toBeLessThan(1);
  await save.click();
  expect(
    await name.evaluate(
      (element: HTMLInputElement) => element.validity.valueMissing,
    ),
  ).toBe(true);
  expect(creates).toBe(0);
  await name.fill("Required checks");
  const date = dialog.getByLabel("First recording", { exact: true });
  await date.fill("");
  await save.click();
  expect(
    await date.evaluate(
      (element: HTMLInputElement) => element.validity.valueMissing,
    ),
  ).toBe(true);
  expect(creates).toBe(0);
  await date.fill("2028-06-01T09:00");
  const length = dialog.getByLabel("Recording length", { exact: true });
  await length.fill("");
  await save.click();
  expect(
    await length.evaluate(
      (element: HTMLInputElement) => element.validity.valueMissing,
    ),
  ).toBe(true);
  expect(creates).toBe(0);
  await length.fill("60");
  await body.evaluate((element) => (element.scrollTop = 0));
  await page.screenshot({
    path: test.info().outputPath("schedule-required-footer.png"),
  });
  await cancel.click();
  await expect(dialog).toHaveCount(0);
});
