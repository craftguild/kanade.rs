import { expect, test } from "@playwright/test";

test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Synthetic failure injection only",
);

test("releases partial sessions after start/stop failures and retries with one button", async ({
  page,
  request,
}) => {
  const locks: string[] = [];
  await page.exposeFunction("observeWakeLock", (event: string) => {
    locks.push(event);
  });
  await page.addInitScript(() => {
    const observe = Reflect.get(window, "observeWakeLock");
    Object.defineProperty(navigator, "wakeLock", {
      value: {
        async request(type: string) {
          await observe(type);
          return Object.assign(new EventTarget(), {
            release: () => observe("released"),
          });
        },
      },
    });
  });
  let releaseStart!: () => void;
  const heldStart = new Promise<void>((resolve) => {
    releaseStart = resolve;
  });
  let startPending = false;
  let failStart = true;
  let failStop = true;
  const streamIds: string[] = [];
  async function sessionEnded(index: number) {
    const response = await request.post("/graphql", {
      data: {
        query: "query($id: String!) { receiver(streamId: $id) { state } }",
        variables: { id: streamIds[index] },
      },
    });
    const result = await response.json();
    return (
      result.errors?.some(
        (error: { message: string }) =>
          error.message === "Receiver session has ended",
      ) ?? false
    );
  }
  await page.route("**/graphql", async (route) => {
    const body = route.request().postDataJSON();
    if (/\bconnectReceiver\(/.test(body.query))
      streamIds.push(body.variables.streamId);
    let message: string | undefined;
    if (body.query.includes("startReceiver(") && failStart) {
      failStart = false;
      startPending = true;
      await heldStart;
      message = "Injected start failure";
    } else if (body.query.includes("stopReceiver(") && failStop) {
      failStop = false;
      message = "Injected stop failure";
    }
    if (message) await route.fulfill({ json: { errors: [{ message }] } });
    else await route.continue();
  });
  try {
    await page.goto("/");
    await page.getByLabel("Volume", { exact: true }).fill("0");
    const start = page.getByRole("button", {
      name: "Listen",
      exact: true,
    });
    const stop = page.getByRole("button", {
      name: "Stop",
      exact: true,
    });
    const device = page.getByRole("combobox", {
      name: "Receiver device",
      exact: true,
    });
    await expect(start).toBeEnabled();
    await start.click();
    await expect.poll(() => startPending).toBe(true);
    await expect(start).toBeDisabled();
    await expect(device).toBeDisabled();
    releaseStart();
    await expect(page.getByTestId("receiver-error")).toContainText(
      "Injected start failure",
    );
    await expect(start).toBeEnabled();
    await expect(device).toBeEnabled();
    await expect.poll(() => sessionEnded(0)).toBe(true);
    expect(locks).toEqual([]);

    await start.click();
    await expect(stop).toBeEnabled();
    await expect(device).toBeDisabled();
    await expect.poll(() => locks).toEqual(["screen"]);
    await stop.click();
    await expect(page.getByTestId("receiver-error")).toContainText(
      "Injected stop failure",
    );
    await expect(start).toBeEnabled();
    await expect(device).toBeEnabled();
    await expect.poll(() => sessionEnded(1)).toBe(true);
    await expect.poll(() => locks).toEqual(["screen", "released"]);

    await start.click();
    await expect(stop).toBeEnabled();
    await stop.click();
    await expect(start).toBeEnabled();
    await expect(device).toBeEnabled();
    await expect.poll(() => sessionEnded(2)).toBe(true);
    await expect
      .poll(() => locks)
      .toEqual(["screen", "released", "screen", "released"]);
    expect(streamIds).toHaveLength(3);
    expect(new Set(streamIds).size).toBe(3);
    await expect(page.getByTestId("receiver-error")).not.toBeVisible();
  } finally {
    releaseStart();
  }
});
