import { expect, type APIRequestContext, type Page } from "@playwright/test";
export async function recordingApi(
  request: APIRequestContext,
  query: string,
  variables: Record<string, unknown> = {},
) {
  const body = await (
    await request.post("/graphql", { data: { query, variables } })
  ).json();
  expect(body.errors).toBeUndefined();
  return body.data;
}
export async function cleanupScheduledRecording(
  request: APIRequestContext,
  scheduleId: string,
  scheduleName: string,
) {
  await recordingApi(
    request,
    "mutation($id:String!){deleteRecordingSchedule(id:$id)}",
    {
      id: scheduleId,
    },
  );
  const status = await recordingApi(
    request,
    "{recordingStatus{activeRuns{id scheduleName}}}",
  );
  for (const run of status.recordingStatus.activeRuns) {
    if (run.scheduleName === scheduleName)
      await recordingApi(
        request,
        "mutation($id:String!){stopRecording(id:$id)}",
        { id: run.id },
      );
  }
  const files = await recordingApi(
    request,
    "{recordings(page:0){items{id scheduleName}}}",
  );
  for (const file of files.recordings.items) {
    if (file.scheduleName === scheduleName)
      await recordingApi(
        request,
        "mutation($id:String!){deleteRecording(id:$id)}",
        { id: file.id },
      );
  }
}
export async function browserTimestamp(
  page: Page,
  value: string,
  timeZone: string,
) {
  return page.evaluate(
    ({ value, timeZone }) =>
      new Intl.DateTimeFormat(navigator.languages, {
        timeZone,
        year: "numeric",
        month: "2-digit",
        day: "2-digit",
        hour: "2-digit",
        minute: "2-digit",
      }).format(new Date(value)),
    { value, timeZone },
  );
}
export function recordingConfiguration(start: string, name: string) {
  return {
    name,
    revision: null,
    calendar: {
      start,
      frequency: "once",
      interval: 1,
      weekdays: [] as string[],
      monthDay: null,
      nth: null,
      until: null,
      durationMinutes: 1,
    },
    request: {
      deviceId: "test-iq",
      deviceName: "Test I/Q",
      tuning: {
        frequency: 80000000,
        mode: "wfm",
        bandwidth: 150000,
        emphasis: 50,
        squelch: -80,
        squelchMode: "off",
        audioMode: "auto",
        decimation: 0,
        noiseReduction: true,
        highPass: 0,
        lowPass: 15000,
        iqCorrection: true,
        invertIq: false,
      },
      source: { gainDb: null, ppm: 0 },
      encoding: {
        format: "WAV",
        bitrateMode: "vbr",
        bitrate: 192,
        quality: 2,
        compression: 5,
      },
    },
  };
}
export async function startManualRecording(page: Page) {
  await page.getByTestId("recording-control").click();
  const response = page.waitForResponse(
    (response) =>
      response.url().endsWith("/graphql") &&
      response.request().postData()?.includes("startRecording(") === true,
  );
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Start recording", exact: true })
    .click();
  const body = await (await response).json();
  expect(body.errors).toBeUndefined();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByTestId("recording-control")).toHaveAttribute(
    "data-recording",
    "true",
  );
  return body.data.startRecording.id as string;
}
