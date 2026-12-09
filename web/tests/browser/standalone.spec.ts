import { expect, test } from "@playwright/test";
import { resolve } from "node:path";
test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Uses the isolated static runtime fixture",
);

test.beforeEach(async ({ page }) => {
  await page.route("**/runtime/config.json", (route) =>
    route.fulfill({ json: { standalone: true } }),
  );
});
test("unsupported standalone browsers show centered Chrome guidance over an inert page", async ({
  page,
}) => {
  await page.addInitScript(() =>
    Object.defineProperty(navigator, "usb", {
      configurable: true,
      value: undefined,
    }),
  );
  await page.goto("/");
  const overlay = page.getByTestId("unsupported-browser");
  await expect(overlay).toBeVisible();
  await expect(overlay).toContainText("Browser not supported");
  await expect(overlay).toContainText("only in Chrome");
  await expect(overlay).toHaveCSS("align-items", "center");
  await expect(overlay).toHaveCSS("justify-content", "center");
  await expect(overlay).toHaveCSS("backdrop-filter", "blur(12px)");
  await expect(page.locator("[inert]")).toHaveCount(1);
  await page.setViewportSize({ width: 375, height: 850 });
  await page.screenshot({
    path: test.info().outputPath("unsupported-phone.png"),
  });
});
test("standalone keeps server features disabled and opens USB selection from Listen without receiver API requests", async ({
  page,
}) => {
  test.skip(
    test.info().project.name !== "chromium",
    "Chrome WebUSB interaction contract",
  );
  const serverRequests: string[] = [];
  page.on("request", (request) => {
    if (/\/graphql|\/stream\/iq/.test(request.url()))
      serverRequests.push(request.url());
  });
  await page.addInitScript(() => {
    const usb = new EventTarget();
    Object.assign(usb, {
      getDevices: async () => [],
      requestDevice: async () => {
        document.documentElement.dataset.usbChooser = String(
          navigator.userActivation.isActive,
        );
        throw new DOMException("Cancelled", "NotFoundError");
      },
    });
    Object.defineProperty(navigator, "usb", { configurable: true, value: usb });
    localStorage.setItem(
      "kanade.recording.preferences",
      JSON.stringify({ state: { view: "recordings" }, version: 1 }),
    );
  });
  await page.goto("/");
  for (const name of ["Schedules", "Recordings"]) {
    const tab = page.getByRole("tab", { name, exact: true });
    await expect(tab).toBeDisabled();
    await expect(tab).toHaveCSS("cursor", "not-allowed");
  }
  for (const control of [
    page.getByTestId("recording-control"),
    page.getByTestId("recording-activity"),
    page.getByRole("button", { name: "New schedule", exact: true }),
  ]) {
    await expect(control).toBeDisabled();
    await expect(control).toHaveCSS("cursor", "not-allowed");
  }
  await expect(
    page.getByRole("tab", { name: "Listen", exact: true }),
  ).toHaveAttribute("aria-selected", "true");
  await page.getByRole("button", { name: "Listen", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute(
    "data-usb-chooser",
    "true",
  );
  await expect(page.getByTestId("receiver-error")).toContainText(
    "No USB receiver was selected.",
  );
  expect(serverRequests).toEqual([]);
  await page.screenshot({
    path: test.info().outputPath("standalone-controls.png"),
  });
});
test("raw browser I/Q preserves Rust/Wasm generation isolation", async ({
  page,
}) => {
  test.skip(
    test.info().project.name !== "chromium",
    "Shared Wasm boundary exercised once",
  );
  await page.goto("/");
  await page.route("**/_test/kanade_wasm.js", (route) =>
    route.fulfill({
      path: resolve("generated/wasm/kanade_wasm.js"),
      contentType: "text/javascript",
    }),
  );
  const result = await page.evaluate(async () => {
    const modulePath = "/_test/kanade_wasm.js";
    const { BrowserReceiver, default: init } = await import(modulePath);
    await init({ module_or_path: "/runtime/kanade_wasm_bg.wasm" });
    const receiver = new BrowserReceiver(48000);
    receiver.configure(
      "am",
      80000000,
      9000,
      50,
      -120,
      JSON.stringify({ iqCorrection: true, squelchMode: "off" }),
    );
    receiver.expect_generation(2);
    const iq = new Uint8Array(65536);
    for (let i = 0; i < iq.length; i += 2) {
      iq[i] = 180;
      iq[i + 1] = 140;
    }
    const stale = receiver.process_iq(iq, 2000000, 80000000, 1, 0n).length;
    const accepted = receiver.process_iq(iq, 2000000, 80000000, 2, 1n).length;
    const generationResets = receiver.reset_count();
    receiver.process_iq(iq, 2000000, 80000000, 2, 3n);
    const gapResets = receiver.reset_count();
    receiver.free();
    return { stale, accepted, generationResets, gapResets };
  });
  expect(result.stale).toBe(0);
  expect(result.accepted).toBeGreaterThan(0);
  expect(result.gapResets).toBeGreaterThan(result.generationResets);
});
