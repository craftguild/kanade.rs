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

for (const nr of [false, true]) {
  test(`C-QUAM I/Q uses shared Wasm stereo recovery with NR ${nr} and loses stale lock on a generation change`, async ({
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
    const result = await page.evaluate(async (nr) => {
      const modulePath = "/_test/kanade_wasm.js";
      const { BrowserReceiver, default: init } = await import(modulePath);
      await init({ module_or_path: "/runtime/kanade_wasm_bg.wasm" });
      const receiver = new BrowserReceiver(48000);
      receiver.configure(
        "am",
        1000000,
        9000,
        0,
        -120,
        JSON.stringify({
          iqCorrection: false,
          noiseReduction: nr,
          squelchMode: "off",
          audioMode: "auto",
        }),
      );
      receiver.expect_generation(2);
      const rate = 1024000,
        tau = 2 * Math.PI;
      let sequence = 0n;
      const states: boolean[] = [];
      let tail: number[] = [];
      for (let second = 0; second < 3; second++) {
        tail = [];
        for (let first = 0; first < rate; first += 4096) {
          const count = Math.min(4096, rate - first),
            iq = new Uint8Array(count * 2);
          for (let n = 0; n < count; n++) {
            const t = second + (first + n) / rate;
            const l = 0.6 * Math.sin(tau * 1000 * t),
              r = 0.6 * Math.sin(tau * 1700 * t);
            const envelope = 1 + (l + r) / 2;
            const q =
              (l - r) / 2 + (second === 1 ? 0 : 0.05) * Math.sin(tau * 25 * t);
            const phase = Math.atan2(q, envelope) + 0.7;
            iq[n * 2] = Math.round(
              127.5 + 127.5 * 0.3 * envelope * Math.cos(phase),
            );
            iq[n * 2 + 1] = Math.round(
              127.5 + 127.5 * 0.3 * envelope * Math.sin(phase),
            );
          }
          tail.push(...receiver.process_iq(iq, rate, 1000000, 2, sequence++));
        }
        states.push(receiver.stereo_locked());
      }
      const tone = (channel: number, hz: number) => {
        let re = 0,
          im = 0;
        for (let n = 24000; n < tail.length / 2; n++) {
          re += tail[n * 2 + channel] * Math.cos((tau * hz * n) / 48000);
          im += tail[n * 2 + channel] * Math.sin((tau * hz * n) / 48000);
        }
        return Math.hypot(re, im);
      };
      const separation = [
        20 * Math.log10(tone(0, 1000) / tone(0, 1700)),
        20 * Math.log10(tone(1, 1700) / tone(1, 1000)),
      ];
      receiver.expect_generation(3);
      receiver.process_iq(new Uint8Array(8192).fill(128), rate, 1000000, 3, 0n);
      const reset = !receiver.stereo_locked();
      receiver.free();
      return { states, separation, reset, finite: tail.every(Number.isFinite) };
    }, nr);
    expect(result.states).toEqual([true, false, true]);
    expect(result.separation.every((db) => db >= 20)).toBe(true);
    expect(result.finite && result.reset).toBe(true);
  });
}
