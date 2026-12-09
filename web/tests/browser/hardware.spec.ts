import { expect, test } from "@playwright/test";
import { measureDisplay } from "./display-measurement";
import { enterFrequency } from "./tuning";
import { observeReceiver } from "./receiver-events";
test.skip(
  process.env.KANADE_HARDWARE !== "1",
  "Requires the explicitly selected physical RTL-SDR",
);

test("physical USB IQ reaches the browser and AudioWorklet", async ({
  page,
}) => {
  await page.goto("/");
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await page.getByLabel("Volume", { exact: true }).fill("0");
  for (const name of ["Direct sampling", "Bias T", "RTL AGC"])
    await expect(page.getByLabel(name, { exact: true })).toHaveCount(0);
  const bandwidth = page.getByLabel("Bandwidth", { exact: true });
  await bandwidth.fill("150000");
  await bandwidth.press("Enter");
  await expect(bandwidth).toHaveValue("150000");
  const reduction = page.getByRole("checkbox", {
    name: "Noise reduction",
    exact: true,
  });
  await reduction.click();
  await expect(reduction).toBeChecked();
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect
    .poll(
      async () =>
        +(await page
          .getByTestId("audio-levels")
          .getAttribute("data-played-frames"))!,
      { timeout: 15000 },
    )
    .toBeGreaterThan(1000);
  await expect
    .poll(
      async () =>
        +(await page
          .getByRole("meter", { name: "Left audio level", exact: true })
          .getAttribute("data-peak"))!,
    )
    .toBeGreaterThan(0);
  await measureDisplay(page, test.info());
  await page.screenshot({
    path: `test-results/physical-${test.info().project.name}.png`,
    fullPage: true,
  });
  await page
    .getByRole("combobox", { name: "Demodulation", exact: true })
    .click();
  await page
    .getByRole("option", { name: "Amplitude modulation (AM)", exact: true })
    .click();
  await enterFrequency(page, "128800000");
  await expect(page).toHaveTitle("kanade.rs ･ 000.128.800.000 Hz");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await expect(
    page.getByRole("combobox", { name: "Receiver device", exact: true }),
  ).toBeEnabled();
});

test("physical capture is shared by two UIs and survives controller departure", async ({
  page,
  context,
  request,
}) => {
  const other = await context.newPage();
  const events = [observeReceiver(page), observeReceiver(other)];
  let id = "";
  await page.route("**/graphql", async (route) => {
    const body = route.request().postDataJSON();
    if (body.query.includes("connectReceiver(")) id = body.variables.streamId;
    await route.continue();
  });
  const played = async (view: typeof page) =>
    +(await view
      .getByTestId("audio-levels")
      .getAttribute("data-played-frames"))!;
  try {
    for (const view of [page, other]) {
      await view.goto("/");
      await expect(
        view.getByRole("button", { name: "Listen", exact: true }),
      ).toBeEnabled();
      await view.getByLabel("Volume", { exact: true }).fill("0");
    }
    await page.getByRole("button", { name: "Listen", exact: true }).click();
    await expect.poll(() => events[0]()?.subscriberCount).toBe(1);
    const minimum = events[0]()?.tuningMinHz;
    const result = await (
      await request.post("/graphql", {
        data: {
          query:
            "query($id:String!){receiver(streamId:$id){sampleRateHz capabilities{maxSampleRateHz}}}",
          variables: { id },
        },
      })
    ).json();
    expect(result.data.receiver.capabilities.maxSampleRateHz).toBe(3_200_000);
    expect(result.data.receiver.sampleRateHz).toBeGreaterThan(2_399_000);
    expect(result.data.receiver.sampleRateHz).toBeLessThanOrEqual(2_400_000);
    await enterFrequency(other, "80700000");
    await other.getByRole("button", { name: "Listen", exact: true }).click();
    for (const [index, view] of [page, other].entries()) {
      await expect.poll(() => events[index]()?.subscriberCount).toBe(2);
      await expect
        .poll(() => played(view), { timeout: 15000 })
        .toBeGreaterThan(1000);
    }
    await enterFrequency(other, "81900000");
    await expect(other).toHaveTitle("kanade.rs ･ 000.081.900.000 Hz");
    await expect(page).toHaveTitle("kanade.rs ･ 000.080.000.000 Hz");
    await other
      .getByRole("button", { name: "Center on tuned frequency", exact: true })
      .click();
    await expect(other.getByTestId("receiver-error")).toHaveCount(0);
    const before = await played(page);
    await expect
      .poll(() => played(page), { timeout: 15000 })
      .toBeGreaterThan(before + 1000);
    await page.getByRole("button", { name: "Stop", exact: true }).click();
    await expect.poll(() => events[1]()?.subscriberCount).toBe(1);
    expect(events[1]()?.tuningMinHz).toBe(minimum);
    const continuing = await played(other);
    await expect
      .poll(() => played(other), { timeout: 15000 })
      .toBeGreaterThan(continuing + 1000);
    await other
      .getByRole("button", { name: "Source settings", exact: true })
      .click();
    await expect(
      other.getByLabel("PPM correction", { exact: true }),
    ).toBeEnabled();
    await other
      .getByRole("button", { name: "Close source settings", exact: true })
      .click();
    await other.getByRole("button", { name: "Stop", exact: true }).click();
    await expect(
      other.getByRole("button", { name: "Listen", exact: true }),
    ).toBeEnabled();
  } finally {
    await other.close();
  }
});
