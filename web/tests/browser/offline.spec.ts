import { expect, test as base, type Page } from "@playwright/test";
import { OfflineHost } from "./offline-host";

const test = base.extend<{ host: OfflineHost }>({
  host: async ({}, runFixture) => {
    const host = new OfflineHost();
    await host.start();
    try {
      await runFixture(host);
    } finally {
      await host.close();
    }
  },
});
test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Isolated offline export fixture",
);
test.beforeEach(async ({ context }) => {
  await context.addInitScript(() => {
    const usb = new EventTarget();
    Object.assign(usb, { getDevices: async () => [] });
    Object.defineProperty(navigator, "usb", { configurable: true, value: usb });
  });
});
async function prepared(page: Page, host: OfflineHost) {
  await page.goto(host.origin);
  await page.evaluate(() => navigator.serviceWorker.ready.then(() => true));
  await page.reload();
  await expect
    .poll(() => page.evaluate(() => !!navigator.serviceWorker.controller))
    .toBe(true);
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeVisible();
}

test("offline startup preserves Wasm, audio workers, fonts, manifest and isolation", async ({
  page,
  context,
  host,
}) => {
  await prepared(page, host);
  await context.setOffline(true);
  await page.reload();
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toBeVisible();
  const result = await page.evaluate(async () => {
    const manifest = await (await fetch("/manifest.webmanifest")).json();
    const icons = await Promise.all(
      manifest.icons.map(
        async (icon: { src: string; purpose: string; sizes: string }) => {
          const image = new Image();
          image.src = icon.src;
          await image.decode();
          const size = `${image.naturalWidth}x${image.naturalHeight}`;
          return [icon.purpose, icon.sizes, size];
        },
      ),
    );
    const wasm = await WebAssembly.compileStreaming(
      fetch("/runtime/kanade_wasm_bg.wasm"),
    );
    const audio = new AudioContext();
    await audio.audioWorklet.addModule("/runtime/pcm-worklet.js");
    const worker = new Worker("/runtime/dsp-worker.js", { type: "module" });
    const buffer = new SharedArrayBuffer(64 + 48000 * 8);
    const reply = await new Promise<{ error?: string }>((resolve, reject) => {
      worker.onerror = reject;
      worker.onmessage = ({ data }) => {
        if (data.type === "reply") resolve(data);
      };
      worker.postMessage({
        id: 1,
        action: "init",
        audioRate: 48000,
        buffer,
        streamId: "offline",
      });
    });
    worker.terminate();
    await audio.close();
    await document.fonts.ready;
    return {
      isolated: crossOriginIsolated,
      wasm: wasm instanceof WebAssembly.Module,
      reply,
      icons,
      startUrl: manifest.start_url,
      font: document.fonts.check('14px "IBM Plex Mono"'),
    };
  });
  expect(result.isolated).toBe(true);
  expect(result.wasm).toBe(true);
  expect(result.reply.error).toBeUndefined();
  expect(result.font).toBe(true);
  expect(result.icons).toEqual([
    ["any", "192x192", "192x192"],
    ["any", "512x512", "512x512"],
    ["maskable", "512x512", "512x512"],
  ]);
  await expect(page.locator('link[rel="apple-touch-icon"]')).toHaveAttribute(
    "href",
    "/icons/kanade-maskable-512.png",
  );
  expect(result.startUrl).toBe("/");
});

test("runtime mode is network-first, transport-fallback only, never fabricated", async ({
  page,
  host,
}) => {
  host.config = { standalone: false };
  await prepared(page, host);
  await expect(
    page.getByRole("tab", { name: "Schedules", exact: true }),
  ).toBeEnabled();
  host.configFailure = "disconnect";
  await page.reload();
  await expect(
    page.getByRole("tab", { name: "Schedules", exact: true }),
  ).toBeEnabled();
  host.configFailure = "timeout";
  await page.reload();
  await expect(
    page.getByRole("tab", { name: "Schedules", exact: true }),
  ).toBeEnabled();
  host.configFailure = undefined;
  host.config = { standalone: true };
  await page.reload();
  await expect(
    page.getByRole("tab", { name: "Schedules", exact: true }),
  ).toBeDisabled();
  host.config = { standalone: "invalid" };
  await page.reload();
  await expect(
    page.getByRole("alert").filter({ hasText: "Could not load" }),
  ).toContainText("Could not load the application configuration");
});

test("first startup without a validated config reports an error", async ({
  page,
  host,
}) => {
  host.configFailure = "disconnect";
  await page.goto(host.origin);
  await expect(
    page.getByRole("alert").filter({ hasText: "Could not load" }),
  ).toContainText("Could not load the application configuration");
  await expect(
    page.getByRole("button", { name: "Listen", exact: true }),
  ).toHaveCount(0);
});

test("API, downloads and mutations stay network-only without replay", async ({
  page,
  context,
  host,
}) => {
  await prepared(page, host);
  const outcome = () =>
    page.evaluate(async () => {
      const requests = [
        fetch("/graphql", {
          method: "POST",
          body: '{"query":"{devices{id}}"}',
        }),
        fetch("/recordings/nonexistent/download"),
        fetch("/stream/iq"),
      ];
      return (await Promise.allSettled(requests)).map(
        (result) => result.status,
      );
    });
  await outcome();
  const count = host.requests.length;
  await context.setOffline(true);
  expect(await outcome()).toEqual(["rejected", "rejected", "rejected"]);
  await context.setOffline(false);
  await page.evaluate(() => fetch("/_release.txt"));
  expect(
    host.requests
      .slice(count)
      .filter((path) => /graphql|recordings|stream/.test(path)),
  ).toEqual([]);
  const cached = await page.evaluate(async () => {
    const entries = await Promise.all(
      (await caches.keys()).map(async (name) =>
        (await (await caches.open(name)).keys()).map((request) => request.url),
      ),
    );
    return entries
      .flat()
      .filter((url) => /\/graphql|\/stream\/|\/recordings\//.test(url));
  });
  expect(cached).toEqual([]);
});

test("updates wait for all open tabs and activate only a complete new version", async ({
  page,
  context,
  host,
  browserName,
}) => {
  test.skip(
    browserName !== "chromium",
    "Worker lifecycle observation through Chromium",
  );
  await prepared(page, host);
  const peer = await context.newPage();
  await peer.goto(host.origin);
  host.release = "B";
  await page.evaluate(async () =>
    (await navigator.serviceWorker.getRegistration())!.update(),
  );
  await expect
    .poll(() =>
      page.evaluate(
        async () =>
          !!(await navigator.serviceWorker.getRegistration())?.waiting,
      ),
    )
    .toBe(true);
  await expect(page.locator("html")).toHaveAttribute("data-release", "A");
  await peer.reload();
  await expect(peer.locator("html")).toHaveAttribute("data-release", "A");
  expect(
    await peer.evaluate(() => fetch("/_release.txt").then((r) => r.text())),
  ).toBe("A");
  await page.close();
  await peer.close();
  await expect
    .poll(async () => {
      for (const worker of context.serviceWorkers()) {
        try {
          if (
            await worker.evaluate(
              async () =>
                (await caches.keys()).filter((name) =>
                  name.startsWith("kanade-static-"),
                ).length === 1,
            )
          )
            return true;
        } catch {}
      }
      return false;
    })
    .toBe(true);
  const reopened = await context.newPage();
  await context.setOffline(true);
  await reopened.goto(host.origin);
  await expect(reopened.locator("html")).toHaveAttribute("data-release", "B");
});

for (const failure of ["missing", "integrity"] as const) {
  test(`failed ${failure} update leaves the previous offline version usable`, async ({
    page,
    context,
    host,
  }) => {
    await prepared(page, host);
    host.release = "B";
    host.assetFailure = failure;
    await page.evaluate(async () => {
      const registration = (await navigator.serviceWorker.getRegistration())!;
      const failed = new Promise<void>((resolve) =>
        registration.addEventListener(
          "updatefound",
          () => {
            const installing = registration.installing!;
            installing.addEventListener("statechange", () => {
              if (installing.state === "redundant") resolve();
            });
          },
          { once: true },
        ),
      );
      await registration.update();
      await failed;
    });
    // Register's automatic check and an explicit update may run consecutively.
    // Wait for failed-install cleanup rather than observing a retry mid-write.
    await expect
      .poll(() =>
        page.evaluate(async () =>
          (await caches.keys()).filter((name) =>
            name.startsWith("kanade-static-"),
          ),
        ),
      )
      .toEqual(["kanade-static-" + host.versions.get("A")]);
    await context.setOffline(true);
    await page.reload();
    await expect(page.locator("html")).toHaveAttribute("data-release", "A");
    expect(
      await page.evaluate(() => fetch("/_release.txt").then((r) => r.text())),
    ).toBe("A");
  });
}

test("native hard reload bypasses the worker once without changing a peer", async ({
  page,
  context,
  host,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "Chrome DevTools Protocol hard reload");
  await prepared(page, host);
  const peer = await context.newPage();
  await peer.goto(host.origin);
  host.release = "B";
  const cdp = await context.newCDPSession(page);
  await cdp.send("Page.enable");
  await cdp.send("Page.reload", { ignoreCache: true });
  await expect(page.locator("html")).toHaveAttribute("data-release", "B");
  expect(await page.evaluate(() => !!navigator.serviceWorker.controller)).toBe(
    false,
  );
  await peer.reload();
  await expect(peer.locator("html")).toHaveAttribute("data-release", "A");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-release", "A");
});

test("mobile trusted pinch keeps scale fixed while scrolling and editing work", async ({
  browser,
  host,
  browserName,
}) => {
  test.skip(
    browserName !== "chromium",
    "Trusted two-touch input via Chrome DevTools Protocol",
  );
  const mobile = await browser.newContext({
    viewport: { width: 375, height: 650 },
    isMobile: true,
    hasTouch: true,
  });
  try {
    const page = await mobile.newPage();
    await page.goto(host.origin);
    // This context has real Chromium WebUSB; no physical receiver is claimed.
    await expect(
      page.getByRole("button", { name: "Edit frequency", exact: true }),
    ).toBeVisible();
    const cdp = await mobile.newCDPSession(page);
    await cdp.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [
        { x: 140, y: 310 },
        { x: 230, y: 310 },
      ],
    });
    for (let distance = 50; distance <= 110; distance += 15) {
      await cdp.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        touchPoints: [
          { x: 185 - distance, y: 310 },
          { x: 185 + distance, y: 310 },
        ],
      });
    }
    await cdp.send("Input.dispatchTouchEvent", {
      type: "touchEnd",
      touchPoints: [],
    });
    expect(await page.evaluate(() => visualViewport!.scale)).toBe(1);
    expect(
      await page
        .locator("body")
        .evaluate((body) => getComputedStyle(body).touchAction),
    ).toBe("pan-x pan-y");
    await cdp.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [{ x: 340, y: 550 }],
    });
    for (let y = 520; y >= 250; y -= 30) {
      await cdp.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        touchPoints: [{ x: 340, y }],
      });
      // Deliver a physical swipe over time, rather than a platform-dependent
      // synthetic scroll after the preceding multi-touch gesture.
      await page.waitForTimeout(25);
    }
    await cdp.send("Input.dispatchTouchEvent", {
      type: "touchEnd",
      touchPoints: [],
    });
    await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(0);
    await page
      .getByRole("button", { name: "Edit frequency", exact: true })
      .click();
    const frequency = page.getByRole("textbox", {
      name: "Frequency Hz",
      exact: true,
    });
    await frequency.fill("81300000");
    await frequency.press("Enter");
    await expect(page).toHaveTitle(/081\.300\.000/);
    const volume = page.getByRole("slider", { name: "Volume", exact: true });
    await volume.scrollIntoViewIfNeeded();
    const before = Number(await volume.inputValue());
    const bounds = (await volume.boundingBox())!;
    await page.touchscreen.tap(
      bounds.x + bounds.width * 0.9,
      bounds.y + bounds.height / 2,
    );
    await expect
      .poll(async () => Number(await volume.inputValue()))
      .toBeGreaterThan(before);
  } finally {
    await mobile.close();
  }
});
