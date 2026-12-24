import { expect, test } from "@playwright/test";
import { randomUUID } from "node:crypto";
import {
  recordingApi as api,
  recordingConfiguration as configuration,
  browserTimestamp,
  cleanupScheduledRecording,
} from "./recording-fixture";
test.use({ locale: "ja-JP" });
test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Uses the isolated synthetic recording server",
);
test("only new recording failures raise an alert", async ({
  page,
  request,
}) => {
  test.skip(
    test.info().project.name !== "chromium",
    "Exercises the recording status subscription once",
  );
  const { devices } = await api(request, "{devices{id name serial}}");
  const stalled = { id: "test-stall", name: "Stalled I/Q", serial: "STALL" };
  const config = configuration("", "").request;
  const runs: string[] = [];
  const start = async (deviceId: string) => {
    const { startRecording } = await api(
      request,
      "mutation($c:RecordingRequestInput!,$id:String!){startRecording(configuration:$c,requestId:$id){id}}",
      {
        id: randomUUID(),
        c: {
          ...config,
          deviceId,
          encoding: { ...config.encoding, format: "IQ" },
        },
      },
    );
    runs.push(startRecording.id);
    return startRecording.id as string;
  };
  const lastFailure = async () =>
    (await api(request, "{recordingStatus{lastFailure{id error}}}"))
      .recordingStatus.lastFailure;
  try {
    const inventory = await request.post("/_test/devices", {
      data: [...devices, stalled],
    });
    expect(inventory.ok()).toBe(true);
    const past = await start(stalled.id);
    await expect
      .poll(async () => (await lastFailure())?.id, { timeout: 8_000 })
      .toBe(past);
    const healthy = await start("test-iq");
    const activity = page.getByTestId("recording-activity");
    const alert = page.getByRole("main").getByRole("alert");
    await page.goto("/");
    await expect(activity).toHaveAttribute("data-recording", "true");
    await expect(alert).toHaveCount(0);

    await page.reload();
    await expect(activity).toHaveAttribute("data-recording", "true");
    await expect(alert).toHaveCount(0);

    const recent = await start(stalled.id);
    await expect
      .poll(async () => (await lastFailure())?.id, { timeout: 8_000 })
      .toBe(recent);
    await expect(alert).toHaveText((await lastFailure()).error);

    await alert.getByRole("button", { name: "Dismiss error" }).click();
    await api(request, "mutation($id:String!){stopRecording(id:$id)}", {
      id: healthy,
    });
    await expect(activity).toHaveAttribute("data-recording", "false");
    await expect(alert).toHaveCount(0);
  } finally {
    for (const id of runs)
      await api(request, "mutation($id:String!){stopRecording(id:$id)}", { id });
    await request.post("/_test/devices", { data: devices });
    const { recordings } = await api(
      request,
      "{recordings(page:0){items{id runId}}}",
    );
    for (const file of recordings.items)
      if (runs.includes(file.runId))
        await api(request, "mutation($id:String!){deleteRecording(id:$id)}", {
          id: file.id,
        });
  }
});
test("Listen and Rec coexist, stop independently and recording survives navigation and reload", async ({
  page,
  request,
}) => {
  await page.goto("/");
  const played = async () =>
    Number(
      await page.getByTestId("audio-levels").getAttribute("data-played-frames"),
    );
  await page.getByLabel("Volume", { exact: true }).fill("0");
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect.poll(played).toBeGreaterThan(1000);
  await expect(
    page.getByRole("button", { name: "Stop", exact: true }),
  ).toBeEnabled();
  await expect(
    page.getByRole("button", { name: "Rec", exact: true }),
  ).toBeEnabled();
  const beforeRecording = await played();
  await page.getByRole("button", { name: "Rec", exact: true }).click();
  const dialog = page.getByRole("dialog", {
    name: "Record",
    exact: true,
  });
  await expect(dialog).toBeVisible();
  await dialog
    .getByRole("button", { name: "Start recording", exact: true })
    .click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("recording-control")).toHaveAttribute(
    "data-recording",
    "true",
  );
  const rec = page.getByTestId("recording-control");
  await expect(rec).toHaveText("Stop");
  await expect(rec).toHaveAccessibleName("Stop recording");
  await expect(rec).not.toHaveAttribute("aria-haspopup", "dialog");
  await expect(page.getByTestId("recording-activity")).toHaveAttribute(
    "data-recording",
    "true",
  );
  await expect(
    page.getByRole("button", { name: "Stop", exact: true }),
  ).toBeEnabled();
  await expect.poll(played).toBeGreaterThan(beforeRecording + 1000);
  await expect
    .poll(async () => {
      const status = await api(request, "{recordingStatus{activeRuns{state}}}");
      return status.recordingStatus.activeRuns[0]?.state;
    })
    .toBe("recording");
  await expect(rec).toBeEnabled();
  await expect(rec).toHaveCSS("animation-name", "none");
  await expect(rec.locator("svg")).toHaveCSS("animation-name", "none");
  const activityDot = page
    .getByTestId("recording-activity")
    .locator('[aria-hidden="true"]');
  await expect(activityDot).toHaveCSS("animation-name", "none");
  await expect(activityDot).toHaveCSS("filter", "none");
  const ping = activityDot.locator("span").first();
  const center = activityDot.locator("span").last();
  await expect(ping).toHaveCSS("animation-name", "ping");
  await expect(center).toHaveCSS("animation-name", "none");
  const activity = page.getByTestId("recording-activity");
  await activity.hover();
  await expect(activity).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  const frames = await activityDot.evaluate((element) => {
    const ring = element.firstElementChild!;
    const core = element.lastElementChild!;
    const animation = ring.getAnimations()[0];
    const frame = () => ({
      ringOpacity: Number(getComputedStyle(ring).opacity),
      ringScale: new DOMMatrixReadOnly(getComputedStyle(ring).transform).a,
      coreOpacity: Number(getComputedStyle(core).opacity),
      coreTransform: getComputedStyle(core).transform,
    });
    animation.pause();
    animation.currentTime = 0;
    const rest = frame();
    animation.currentTime = 750;
    const expanded = frame();
    animation.play();
    return [rest, expanded];
  });
  expect(frames[0].ringOpacity).toBeCloseTo(0.75);
  expect(frames[0].ringScale).toBe(1);
  expect(frames[1].ringOpacity).toBe(0);
  expect(frames[1].ringScale).toBe(2);
  for (const frame of frames) {
    expect(frame.coreOpacity).toBe(1);
    expect(frame.coreTransform).toBe("none");
  }
  await expect(rec).toHaveAttribute("aria-description", "Recording");
  await page.screenshot({
    path: test.info().outputPath("recording-button.png"),
  });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(ping).toHaveCSS("animation-name", "none");
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(rec).toHaveAttribute("data-recording", "true");
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  await page.getByRole("tab", { name: "Recordings", exact: true }).click();
  await expect(
    page.getByRole("cell", { name: "Recording", exact: true }),
  ).toBeVisible();
  await page.reload();
  await expect(
    page.getByRole("tab", { name: "Recordings", exact: true }),
  ).toHaveAttribute("aria-selected", "true");
  await expect(
    page.getByRole("cell", { name: "Recording", exact: true }),
  ).toBeVisible();
  await page.getByRole("tab", { name: "Listen", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeEnabled();
  const status = await api(request, "{recordingStatus{activeRuns{state}}}");
  expect(status.recordingStatus.activeRuns).toHaveLength(1);
  expect(status.recordingStatus.activeRuns[0].state).toBe("recording");
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect.poll(played).toBeGreaterThan(1000);
  const beforeStoppingRecording = await played();
  await rec.click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(rec).toHaveAttribute("data-recording", "false");
  await expect(rec).toHaveText("Rec");
  await expect(
    page.getByRole("button", { name: "Stop", exact: true }),
  ).toBeEnabled();
  await expect.poll(played).toBeGreaterThan(beforeStoppingRecording + 1000);
  await expect(rec.locator("svg")).toHaveCSS("animation-name", "none");
  await expect(page.getByTestId("recording-activity")).toHaveAttribute(
    "data-recording",
    "false",
  );
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await page.getByRole("tab", { name: "Recordings", exact: true }).click();
  const download = page.getByRole("link", { name: "Download", exact: true });
  await expect(download).toBeVisible();
  const table = page.getByRole("table");
  await expect(table.getByRole("columnheader")).toHaveText([
    "Started",
    "Frequency",
    "Length",
    "Format",
    "Device",
    "Schedule",
    "",
  ]);
  const recordingRow = table.getByRole("row").filter({ has: download });
  await expect(
    recordingRow.getByRole("cell", { name: "WAV", exact: true }),
  ).toBeVisible();
  const metadata = await api(
    request,
    "{recordingStatus{timezone} recordings(page:0){items{startedAt}}}",
  );
  const displayedStart = await browserTimestamp(
    page,
    metadata.recordings.items[0].startedAt,
    metadata.recordingStatus.timezone,
  );
  await expect(recordingRow.getByRole("cell").first()).toHaveText(
    displayedStart,
  );
  const pending = page.waitForEvent("download");
  await download.click();
  const file = await pending;
  expect(file.suggestedFilename()).toMatch(/\.wav$/);
  await file.saveAs(test.info().outputPath("audio.wav"));
  await expect(page.getByRole("table")).not.toContainText(".wav");
  await page.getByRole("button", { name: "Delete", exact: true }).click();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Delete", exact: true })
    .click();
  await expect(
    page.getByText("No recordings yet.", { exact: true }),
  ).toBeVisible();
});
test("scheduled recording starts without Listen and survives deleting its schedule", async ({
  page,
  request,
}) => {
  await page.goto("/");
  const status = await api(request, "{recordingStatus{timezone}}");
  const zone = status.recordingStatus.timezone;
  const start = new Intl.DateTimeFormat("sv-SE", {
    timeZone: zone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  })
    .format(new Date(Date.now() + 5000))
    .replace(" ", "T");
  const name = `Scheduled ${test.info().project.name}`;
  const daily = configuration(start, name);
  daily.calendar.frequency = "daily";
  const result = await api(
    request,
    "mutation($c:RecordingScheduleInput!){createRecordingSchedule(configuration:$c){id nextStartAt}}",
    { c: daily },
  );
  const id = result.createRecordingSchedule.id;
  try {
    await page.getByRole("tab", { name: "Schedules", exact: true }).click();
    await expect(page.getByRole("columnheader")).toHaveText([
      "Name",
      "Device",
      "Next",
      "Last ended",
      "",
    ]);
    const scheduleRow = page
      .getByRole("row")
      .filter({ has: page.getByRole("cell", { name, exact: true }) });
    const nextCell = scheduleRow.getByRole("cell").nth(2);
    await expect(nextCell).toHaveText(
      await browserTimestamp(
        page,
        result.createRecordingSchedule.nextStartAt,
        zone,
      ),
    );
    await expect(page.getByTestId("recording-activity")).toHaveAttribute(
      "data-recording",
      "true",
      { timeout: 10000 },
    );
    await expect(page.getByTestId("recording-control")).toHaveAttribute(
      "data-recording",
      "false",
    );
    const following = await api(
      request,
      "{recordingSchedules(page:0){items{id nextStartAt}}}",
    );
    const next = following.recordingSchedules.items.find(
      (item: { id: string }) => item.id === id,
    ).nextStartAt;
    expect(Date.parse(next)).toBeGreaterThan(
      Date.parse(result.createRecordingSchedule.nextStartAt),
    );
    await expect(nextCell).toHaveText(await browserTimestamp(page, next, zone));
    await expect(
      page.getByRole("cell", { name: "Recording", exact: true }),
    ).toBeVisible();
    await page
      .getByRole("button", { name: `Edit ${name}`, exact: true })
      .click();
    const dialog = page.getByRole("dialog");
    await expect(
      dialog.getByText(
        "The reception parameters saved when this schedule was created will be used.",
        { exact: true },
      ),
    ).toBeVisible();
    for (const label of [
      "Schedule name",
      "Receiver device",
      "Frequency Hz",
      "Demodulation",
      "Format",
    ])
      await expect(dialog.getByLabel(label, { exact: true })).toHaveCount(0);
    const before = await api(
      request,
      "{recordingStatus{activeRuns{id plannedEnd}}}",
    );
    await dialog.getByLabel("Recording length", { exact: true }).fill("2");
    await dialog
      .getByRole("button", { name: "Save schedule", exact: true })
      .click();
    await expect(dialog).toHaveCount(0);
    const after = await api(
      request,
      "{recordingStatus{activeRuns{id plannedEnd}}}",
    );
    expect(after.recordingStatus.activeRuns).toEqual(
      before.recordingStatus.activeRuns,
    );
    await page
      .getByRole("button", { name: `Delete ${name}`, exact: true })
      .click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Delete", exact: true })
      .click();
    await expect(
      page.getByText("No recording schedules yet.", { exact: true }),
    ).toBeVisible();
    await expect
      .poll(
        async () =>
          (await api(request, "{recordingStatus{activeRuns{id}}}"))
            .recordingStatus.activeRuns.length,
      )
      .toBe(1);
    await page.getByRole("tab", { name: "Listen", exact: true }).click();
    await page.getByTestId("recording-activity").click();
    const stopped = page.waitForResponse(
      (response) =>
        response.url().endsWith("/graphql") &&
        response.request().postData()?.includes("stopRecording(") === true,
    );
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Stop recording", exact: true })
      .click();
    expect((await (await stopped).json()).errors).toBeUndefined();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Close dialog", exact: true })
      .click();
    await page.getByRole("tab", { name: "Recordings", exact: true }).click();
    await expect(page.getByRole("cell", { name, exact: true })).toBeVisible();
  } finally {
    await cleanupScheduledRecording(request, id, name);
  }
});
test("schedule pagination uses fifty rows and clamps after deleting the final page", async ({
  page,
  request,
}) => {
  test.skip(
    test.info().project.name !== "chromium",
    "Pagination is also covered by Rust storage tests",
  );
  const ids: string[] = [];
  try {
    for (let i = 0; i < 51; i++) {
      const result = await api(
        request,
        "mutation($c:RecordingScheduleInput!){createRecordingSchedule(configuration:$c){id}}",
        {
          c: configuration("2028-06-01T09:00:00", `Pagination ${i}`),
        },
      );
      ids.push(result.createRecordingSchedule.id);
    }
    await page.goto("/");
    await page.getByRole("tab", { name: "Schedules", exact: true }).click();
    await expect(page.getByRole("row")).toHaveCount(51);
    await page.getByRole("button", { name: "Next page", exact: true }).click();
    await expect(page.getByRole("row")).toHaveCount(2);
    await expect(page.getByText("51–51 of 51", { exact: true })).toBeVisible();
    await page.getByRole("button", { name: /^Delete Pagination/ }).click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Delete", exact: true })
      .click();
    await expect(page.getByText("1–50 of 50", { exact: true })).toBeVisible();
    await expect(page.getByRole("row")).toHaveCount(51);
    await page.screenshot({
      path: test.info().outputPath("schedules-pagination.png"),
      fullPage: true,
    });
  } finally {
    for (const id of ids)
      await api(
        request,
        "mutation($id:String!){deleteRecordingSchedule(id:$id)}",
        { id },
      );
  }
});

test("phone calendar form creates an nth-weekday schedule with MP3 ABR settings", async ({
  page,
  request,
}) => {
  test.skip(
    test.info().project.name !== "chromium",
    "Calendar semantics and codecs have native coverage",
  );
  await page.setViewportSize({ width: 375, height: 900 });
  await page.goto("/");
  await page.getByLabel("Volume", { exact: true }).fill("0");
  await page.getByLabel("Bandwidth", { exact: true }).fill("150000");
  await page.getByLabel("Bandwidth", { exact: true }).press("Enter");
  await page
    .getByRole("button", { name: "Source settings", exact: true })
    .click();
  const source = page.getByRole("dialog");
  await source.getByLabel("PPM correction", { exact: true }).fill("7");
  await source.getByLabel("PPM correction", { exact: true }).press("Enter");
  await source
    .getByRole("checkbox", { name: "Tuner AGC", exact: true })
    .uncheck();
  await source
    .getByRole("button", { name: "Close source settings", exact: true })
    .click();
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await page.getByRole("button", { name: "New schedule", exact: true }).click();
  const dialog = page.getByRole("dialog", {
    name: "New schedule",
    exact: true,
  });
  const played = async () =>
    +(await page
      .getByTestId("audio-levels")
      .getAttribute("data-played-frames"))!;
  const playingAtOpen = await played();
  const select = async (label: string, option: string) => {
    await dialog.getByRole("combobox", { name: label, exact: true }).click();
    await page.getByRole("option", { name: option, exact: true }).click();
  };
  await dialog
    .getByLabel("Schedule name", { exact: true })
    .fill("Phone calendar");
  await dialog
    .getByLabel("First recording", { exact: true })
    .fill("2027-06-01T09:00");
  await select("Repeats", "Monthly");
  await select("Monthly pattern", "Weekday");
  await select("Occurrence", "Last");
  await select("Weekdays", "Fri");
  await select("Format", "MP3");
  await select("Bitrate mode", "ABR");
  await select("Bitrate", "160 kbps");
  await expect(
    dialog.getByRole("textbox", { name: "Frequency Hz", exact: true }),
  ).toHaveCount(0);
  await expect(
    dialog.getByRole("combobox", { name: "Demodulation", exact: true }),
  ).toHaveCount(0);
  await expect(
    dialog.getByText("000.080.000.000 Hz", { exact: true }),
  ).toBeVisible();
  await expect(
    dialog.getByText(
      "Reservations are checked two years ahead and rechecked daily.",
      { exact: true },
    ),
  ).toHaveCount(0);
  await expect.poll(played).toBeGreaterThan(playingAtOpen + 1000);
  const bundle = dialog.getByRole("region", {
    name: "Recording settings",
    exact: true,
  });
  const format = dialog.getByRole("region", {
    name: "Recording format",
    exact: true,
  });
  await expect(bundle.locator("details")).toHaveCount(0);
  await expect(bundle.locator("dt")).toHaveCount(16);
  await expect(
    bundle.getByText("PPM correction", { exact: true }),
  ).toBeVisible();
  const isBefore = (element: Element, other: Element) =>
    !!(
      element.compareDocumentPosition(other) & Node.DOCUMENT_POSITION_FOLLOWING
    );
  expect(
    await dialog
      .getByLabel("Recording length", { exact: true })
      .evaluate(isBefore, await format.elementHandle()),
  ).toBe(true);
  expect(await format.evaluate(isBefore, (await bundle.elementHandle())!)).toBe(
    true,
  );
  for (const width of [375, 1024]) {
    await page.setViewportSize({ width, height: 900 });
    await expect
      .poll(async () =>
        bundle
          .locator("dl")
          .evaluate(
            (element) =>
              getComputedStyle(element).gridTemplateColumns.split(" ").length,
          ),
      )
      .toBe(width < 640 ? 1 : 2);
    await bundle.scrollIntoViewIfNeeded();
    await page.screenshot({
      path: test.info().outputPath(`schedule-bundle-${width}.png`),
    });
  }
  await page.setViewportSize({ width: 375, height: 900 });
  const bounds = await dialog.boundingBox();
  expect(bounds!.width).toBeLessThanOrEqual(375);
  await dialog
    .getByRole("button", { name: "Save schedule", exact: true })
    .scrollIntoViewIfNeeded();
  await page.screenshot({
    path: test.info().outputPath("phone-schedule-form.png"),
  });
  await dialog
    .getByRole("button", { name: "Save schedule", exact: true })
    .click();
  await expect(dialog).toHaveCount(0);
  const result = await api(
    request,
    "{recordingSchedules(page:0){items{id name configuration}}}",
  );
  const schedule = result.recordingSchedules.items.find(
    (s: { name: string }) => s.name === "Phone calendar",
  );
  expect(schedule).toBeTruthy();
  try {
    const saved = JSON.parse(schedule.configuration);
    expect(saved.request.source).toEqual({ gainDb: 25, ppm: 7 });
    expect(saved.request.tuning).toMatchObject({
      frequency: 80000000,
      mode: "wfm",
      bandwidth: 150000,
    });
    await page.getByLabel("Bandwidth", { exact: true }).fill("180000");
    await page.getByLabel("Bandwidth", { exact: true }).press("Enter");
    const unchanged = await api(
      request,
      "{recordingSchedules(page:0){items{id configuration}}}",
    );
    expect(
      JSON.parse(
        unchanged.recordingSchedules.items.find(
          (s: { id: string }) => s.id === schedule.id,
        ).configuration,
      ).request,
    ).toEqual(saved.request);
    expect(saved.calendar).toMatchObject({
      frequency: "monthly",
      nth: -1,
      weekdays: ["fr"],
      until: null,
    });
    expect(saved.request.encoding).toMatchObject({
      format: "MP3",
      bitrateMode: "abr",
      bitrate: 160,
    });
  } finally {
    await page.getByRole("button", { name: "Stop", exact: true }).click();
    await api(
      request,
      "mutation($id:String!){deleteRecordingSchedule(id:$id)}",
      { id: schedule.id },
    );
  }
});

test("a delayed start response does not resurrect an already stopped recording", async ({
  page,
  request,
}) => {
  test.skip(
    test.info().project.name !== "chromium",
    "Exercises one HTTP/subscription ordering race",
  );
  let run = "";
  await page.goto("/");
  await page.route("**/graphql", async (route) => {
    const input = route.request().postDataJSON();
    if (!input?.query?.includes("startRecording(")) return route.continue();
    const response = await route.fetch();
    const data = await response.json();
    run = data.data.startRecording.id;
    await expect(page.getByTestId("recording-control")).toHaveAttribute(
      "data-recording",
      "true",
    );
    await api(request, "mutation($id:String!){stopRecording(id:$id)}", {
      id: run,
    });
    await expect(page.getByTestId("recording-control")).toHaveAttribute(
      "data-recording",
      "false",
    );
    await route.fulfill({ response });
  });
  await page.getByRole("button", { name: "Rec", exact: true }).click();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Start recording", exact: true })
    .click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: "Rec", exact: true }),
  ).toHaveAttribute("data-recording", "false");
  const files = await api(request, "{recordings(page:0){items{id runId}}}");
  for (const file of files.recordings.items.filter(
    (f: { runId: string }) => f.runId === run,
  ))
    await api(request, "mutation($id:String!){deleteRecording(id:$id)}", {
      id: file.id,
    });
});
