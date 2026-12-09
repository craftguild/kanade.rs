import { expect, test } from "@playwright/test";
import { open } from "node:fs/promises";
import { recordingApi as api } from "./recording-fixture";

test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Synthetic recording acceptance only",
);
test("I/Q recording works beside Listen, downloads a capture and remembers its format", async ({
  page,
  request,
}) => {
  let run: string | undefined;
  try {
    await page.goto("/");
    await page.getByLabel("Volume", { exact: true }).fill("0");
    await page.getByRole("button", { name: "Listen", exact: true }).click();
    const played = async () =>
      Number(
        await page
          .getByTestId("audio-levels")
          .getAttribute("data-played-frames"),
      );
    await expect.poll(played).toBeGreaterThan(1000);
    await page.getByTestId("recording-control").click();
    const dialog = page.getByRole("dialog", { name: "Record", exact: true });
    await dialog.getByRole("combobox", { name: "Format", exact: true }).click();
    await page.getByRole("option", { name: "I/Q (RAW)", exact: true }).click();
    await expect(dialog.getByText(/full receiver band/)).toBeVisible();
    await expect(
      dialog.getByRole("combobox", { name: "Bitrate mode" }),
    ).toHaveCount(0);
    const response = page.waitForResponse(
      (r) =>
        r.url().endsWith("/graphql") &&
        r.request().postData()?.includes("startRecording(") === true,
    );
    await dialog
      .getByRole("button", { name: "Start recording", exact: true })
      .click();
    const started = await (await response).json();
    expect(started.errors).toBeUndefined();
    run = started.data.startRecording.id;
    await expect(dialog).toHaveCount(0);
    await expect
      .poll(async () => {
        const data = await api(
          request,
          "{recordings(page:0){items{runId state format}}}",
        );
        return data.recordings.items.find(
          (f: { runId: string }) => f.runId === run,
        )?.state;
      })
      .toBe("writing");
    const before = await played();
    await expect.poll(played).toBeGreaterThan(before + 1000);
    await page.getByTestId("recording-control").click();
    await expect(page.getByTestId("recording-control")).toHaveText("Rec");
    await page.getByRole("tab", { name: "Recordings", exact: true }).click();
    const row = page
      .getByRole("row")
      .filter({
        has: page.getByRole("cell", { name: "I/Q (RAW)", exact: true }),
      });
    await expect(row).toHaveCount(1);
    const downloadEvent = page.waitForEvent("download");
    await row.getByRole("link", { name: "Download", exact: true }).click();
    const download = await downloadEvent;
    expect(download.suggestedFilename()).toMatch(/\.sigmf$/);
    const path = test.info().outputPath("capture.sigmf");
    await download.saveAs(path);
    const file = await open(path, "r");
    try {
      const header = Buffer.alloc(512);
      await file.read(header, 0, header.length, 0);
      expect(header.subarray(0, 18).toString()).toBe("capture.sigmf-data");
      expect(header.subarray(257, 262).toString()).toBe("ustar");
    } finally {
      await file.close();
    }
    await page.reload();
    await page.getByRole("tab", { name: "Listen", exact: true }).click();
    await page.getByTestId("recording-control").click();
    await expect(
      dialog.getByRole("combobox", { name: "Format", exact: true }),
    ).toHaveText("I/Q (RAW)");
    await dialog
      .getByRole("button", { name: "Close dialog", exact: true })
      .click();
  } finally {
    if (run) {
      await api(request, "mutation($id:String!){stopRecording(id:$id)}", {
        id: run,
      });
      const files = await api(request, "{recordings(page:0){items{id runId}}}");
      for (const file of files.recordings.items.filter(
        (f: { runId: string }) => f.runId === run,
      ))
        await api(request, "mutation($id:String!){deleteRecording(id:$id)}", {
          id: file.id,
        });
    }
  }
});
