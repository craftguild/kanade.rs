import { expect, test } from "@playwright/test";
import {
  recordingApi as api,
  recordingConfiguration,
  startManualRecording,
} from "./recording-fixture";
test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Uses isolated synthetic recordings",
);
test("the local Stop keeps other frontends and schedules running; global activity stops them individually", async ({
  page,
  context,
  request,
}) => {
  test.skip(
    test.info().project.name !== "chromium",
    "Exercises shared ownership once through the actual subscription",
  );
  const peer = await context.newPage();
  const runs = new Set<string>();
  const name = "Shared scheduled recording";
  let schedule = "";
  try {
    await page.goto("/");
    const mine = await startManualRecording(page);
    runs.add(mine);
    await peer.goto("/");
    await expect(peer.getByTestId("recording-control")).toHaveAttribute(
      "data-recording",
      "false",
    );
    await expect(peer.getByTestId("recording-activity")).toHaveAttribute(
      "data-recording",
      "true",
    );
    const theirs = await startManualRecording(peer);
    runs.add(theirs);
    const status = await api(request, "{recordingStatus{timezone}}");
    const start = new Intl.DateTimeFormat("sv-SE", {
      timeZone: status.recordingStatus.timezone,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hour12: false,
    })
      .format(new Date(Date.now() + 2500))
      .replace(" ", "T");
    const input = recordingConfiguration(start, name);
    input.calendar.frequency = "daily";
    const created = await api(
      request,
      "mutation($c:RecordingScheduleInput!){createRecordingSchedule(configuration:$c){id}}",
      { c: input },
    );
    schedule = created.createRecordingSchedule.id;
    await expect
      .poll(
        async () =>
          (await api(request, "{recordingStatus{activeRuns{id}}}"))
            .recordingStatus.activeRuns.length,
      )
      .toBe(3);
    const active = (
      await api(
        request,
        "{recordingStatus{activeRuns{id clientRequestId scheduleName}}}",
      )
    ).recordingStatus.activeRuns;
    const scheduled = active.find(
      (run: { scheduleName: string | null }) => run.scheduleName === name,
    );
    expect(scheduled.clientRequestId).toBeNull();
    runs.add(scheduled.id);
    await page.reload();
    await expect(page.getByTestId("recording-control")).toHaveAttribute(
      "data-recording",
      "true",
    );
    await page.setViewportSize({ width: 375, height: 850 });
    await page.screenshot({
      path: test.info().outputPath("recording-ownership-phone.png"),
    });
    await page.getByTestId("recording-control").click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(page.getByTestId("recording-control")).toHaveAttribute(
      "data-recording",
      "false",
    );
    await expect(peer.getByTestId("recording-control")).toHaveAttribute(
      "data-recording",
      "true",
    );
    const remaining = (await api(request, "{recordingStatus{activeRuns{id}}}"))
      .recordingStatus.activeRuns;
    expect(remaining.map((run: { id: string }) => run.id).sort()).toEqual(
      [theirs, scheduled.id].sort(),
    );
    await page.getByTestId("recording-activity").click();
    const dialog = page.getByRole("dialog", {
      name: "Current recordings",
      exact: true,
    });
    await expect(dialog.getByTestId("active-recording")).toHaveCount(2);
    await page.screenshot({
      path: test.info().outputPath("recording-activity-phone.png"),
    });
    await dialog
      .locator(`[data-run-id="${theirs}"]`)
      .getByRole("button", { name: "Stop recording", exact: true })
      .click();
    await expect(peer.getByTestId("recording-control")).toHaveAttribute(
      "data-recording",
      "false",
    );
    await expect(dialog.getByTestId("active-recording")).toHaveCount(1);
    await dialog
      .locator(`[data-run-id="${scheduled.id}"]`)
      .getByRole("button", { name: "Stop recording", exact: true })
      .click();
    await expect(
      dialog.getByText("No recordings are running.", { exact: true }),
    ).toBeVisible();
    const schedules = await api(
      request,
      "{recordingSchedules(page:0){items{id status}}}",
    );
    expect(schedules.recordingSchedules.items).toContainEqual({
      id: schedule,
      status: "enabled",
    });
    await dialog
      .getByRole("button", { name: "Close dialog", exact: true })
      .click();
    await expect(page.getByTestId("recording-activity")).toBeDisabled();
    await expect(page.getByTestId("recording-activity")).toBeFocused();
  } finally {
    const active = (
      await api(request, "{recordingStatus{activeRuns{id scheduleName}}}")
    ).recordingStatus.activeRuns;
    for (const run of active) {
      if (runs.has(run.id) || run.scheduleName === name) {
        runs.add(run.id);
        await api(request, "mutation($id:String!){stopRecording(id:$id)}", {
          id: run.id,
        });
      }
    }
    if (schedule)
      await api(
        request,
        "mutation($id:String!){deleteRecordingSchedule(id:$id)}",
        { id: schedule },
      );
    const files = (
      await api(request, "{recordings(page:0){items{id runId scheduleName}}}")
    ).recordings.items;
    for (const file of files)
      if (runs.has(file.runId) || file.scheduleName === name)
        await api(request, "mutation($id:String!){deleteRecording(id:$id)}", {
          id: file.id,
        });
    await peer.close();
  }
});
