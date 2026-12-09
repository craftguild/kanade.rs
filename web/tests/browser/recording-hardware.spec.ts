import { expect, test } from "@playwright/test";
test.skip(
  process.env.KANADE_HARDWARE !== "1",
  "Requires the explicitly selected physical RTL-SDR",
);
test("physical receiver records three native audio formats without a listening session", async ({
  page,
  request,
}) => {
  test.skip(
    test.info().project.name !== "chromium",
    "Native recording is qualified once; browser playback has separate cross-browser coverage",
  );
  await page.goto("/");
  const devices = await (
    await request.post("/graphql", {
      data: { query: "{devices{id name serial}}" },
    })
  ).json();
  const device = devices.data.devices[0];
  expect(device).toBeTruthy();
  const call = async (
    query: string,
    variables: Record<string, unknown> = {},
  ) => {
    const result = await (
      await request.post("/graphql", { data: { query, variables } })
    ).json();
    expect(result.errors).toBeUndefined();
    return result.data;
  };
  for (const format of ["wav", "flac", "mp3"]) {
    const configuration = {
      deviceId: device.id,
      deviceName: device.name,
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
        format: format.toUpperCase(),
        bitrateMode: "vbr",
        bitrate: 192,
        quality: 2,
        compression: 5,
      },
    };
    const started = await call(
      "mutation($c:RecordingRequestInput!,$r:String!){startRecording(configuration:$c,requestId:$r){id}}",
      { c: configuration, r: crypto.randomUUID() },
    );
    const run = started.startRecording.id;
    try {
      await expect(page.getByTestId("recording-activity")).toHaveAttribute(
        "data-recording",
        "true",
      );
      await expect
        .poll(
          async () => {
            const result = await call(
              "{recordingStatus{activeRuns{id state}}}",
            );
            return result.recordingStatus.activeRuns.find(
              (r: { id: string; state: string }) => r.id === run,
            )?.state;
          },
          { timeout: 15000 },
        )
        .toBe("recording");
      await page.waitForTimeout(1200);
      await call("mutation($id:String!){stopRecording(id:$id)}", { id: run });
      const result = await call(
        "{recordings(page:0){items{id runId state bytes duration error}}}",
      );
      const files = result.recordings.items.filter(
        (f: { runId: string }) => f.runId === run,
      );
      expect(files.length).toBeGreaterThan(0);
      for (const file of files) {
        expect(file.state).toBe("ready");
        expect(file.error).toBeNull();
        expect(file.duration).toBeGreaterThan(0.2);
        expect(file.bytes).toBeGreaterThan(64);
        const response = await request.get(`/recordings/${file.id}/download`);
        expect(response.ok()).toBeTruthy();
        const bytes = await response.body();
        if (format === "wav")
          expect(bytes.subarray(0, 4).toString()).toBe("RIFF");
        if (format === "flac")
          expect(bytes.subarray(0, 4).toString()).toBe("fLaC");
        await test.info().attach(`physical-recording.${format}`, {
          body: bytes,
          contentType: format === "mp3" ? "audio/mpeg" : `audio/${format}`,
        });
        await call("mutation($id:String!){deleteRecording(id:$id)}", {
          id: file.id,
        });
      }
    } finally {
      await call("mutation($id:String!){stopRecording(id:$id)}", { id: run });
    }
  }
});
