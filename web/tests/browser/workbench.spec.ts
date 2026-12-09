import { expect, test } from "@playwright/test";
import type { Device } from "../../lib/types";
test.use({ deviceScaleFactor: 2 });

test.skip(
  process.env.KANADE_HARDWARE === "1",
  "Synthetic inventory fixture only",
);

test("subscribes to device changes and lays out styled settings across screen widths", async ({
  page,
  request,
}) => {
  const initial = (
    await (
      await request.post("/graphql", {
        data: { query: "{ devices { id name serial } }" },
      })
    ).json()
  ).data.devices as Device[];
  let iqConnections = 0;
  page.on("websocket", (socket) => {
    if (socket.url().includes("/stream/iq")) iqConnections++;
  });
  try {
    await page.goto("/");
    for (const name of ["Listen", "Schedules", "Recordings"]) {
      const tab = page.getByRole("tab", { name, exact: true });
      await expect(tab.locator("svg")).toHaveCount(1);
      await expect(tab.locator("svg")).toHaveAttribute("aria-hidden", "true");
    }
    await page
      .getByRole("tab", { name: "Listen", exact: true })
      .press("ArrowRight");
    await expect(
      page.getByRole("tab", { name: "Schedules", exact: true }),
    ).toHaveAttribute("aria-selected", "true");
    await page
      .getByRole("tab", { name: "Schedules", exact: true })
      .press("ArrowRight");
    await expect(
      page.getByRole("tab", { name: "Recordings", exact: true }),
    ).toHaveAttribute("aria-selected", "true");
    await page
      .getByRole("tab", { name: "Recordings", exact: true })
      .press("Home");
    const select = page.getByRole("combobox", {
      name: "Receiver device",
      exact: true,
    });
    await expect(select).toHaveText(initial[0].name);
    const chevron = select.locator("svg");
    await expect
      .poll(() =>
        chevron.evaluate((element) => getComputedStyle(element).rotate),
      )
      .toBe("0deg");
    await select.click();
    await expect(select).toHaveAttribute("aria-expanded", "true");
    await expect
      .poll(() =>
        chevron.evaluate((element) => getComputedStyle(element).rotate),
      )
      .toBe("180deg");
    await select.press("Escape");
    await expect(select).toHaveAttribute("aria-expanded", "false");
    await expect
      .poll(() =>
        chevron.evaluate((element) => getComputedStyle(element).rotate),
      )
      .toBe("0deg");
    await expect(
      page.getByRole("button", { name: "Rec", exact: true }),
    ).toHaveAttribute("data-recording", "false");
    await expect(
      page.getByTestId("device-controls").getByRole("status"),
    ).toHaveCount(0);
    await expect(
      page.getByRole("button", { name: "Refresh devices", exact: true }),
    ).toHaveCount(0);
    const updated = {
      ...initial[0],
      name: "Updated receiver",
      serial: "UPDATED",
    };
    await request.post("/_test/devices", { data: [updated] });
    await expect(select).toHaveText("Updated receiver");
    await request.post("/_test/devices", { data: [] });
    await expect(select).toHaveText("No USB receiver found");
    await expect(
      page.getByRole("button", { name: "Listen", exact: true }),
    ).toBeDisabled();
    await request.post("/_test/devices", { data: initial });
    await expect(select).toHaveText(initial[0].name);
    await expect(
      page.getByRole("button", { name: "Listen", exact: true }),
    ).toBeEnabled();
    expect(iqConnections, "Discovery must not create an IQ/audio session").toBe(
      0,
    );
    for (const name of ["Connect", "Disconnect"])
      await expect(page.getByRole("button", { name, exact: true })).toHaveCount(
        0,
      );

    for (const name of ["Increase frequency", "Decrease frequency"])
      await expect(page.getByRole("button", { name, exact: true })).toHaveCount(
        1,
      );
    await expect(page.getByText("Step 100 kHz", { exact: false })).toHaveCount(
      0,
    );
    await expect(page.getByText("Decode RDS", { exact: true })).toHaveCount(0);
    for (const name of [
      "Audio underruns",
      "Dropped audio buffers",
      "Peak hold",
    ])
      await expect(page.getByText(name, { exact: false })).toHaveCount(0);
    await expect(
      page.getByTestId("audio-levels").getByText("dBFS", { exact: true }),
    ).toBeVisible();
    await expect(page.getByTestId("iq-drops")).toContainText(
      "Dropped I/Q blocks",
    );

    const high = page.getByRole("spinbutton", {
      name: "High pass Hz",
      exact: true,
    });
    const low = page.getByRole("spinbutton", {
      name: "Low pass Hz",
      exact: true,
    });
    await expect(high).toBeDisabled();
    await expect(high).toHaveValue("300");
    await expect(low).toBeDisabled();
    await expect(low).toHaveValue("15000");
    await expect(
      page.getByRole("heading", { name: "Receiver settings", exact: true }),
    ).toHaveCount(0);
    const sourceButton = page.getByRole("button", {
      name: "Source settings",
      exact: true,
    });
    const dialog = page.getByRole("dialog", {
      name: "Settings",
      exact: true,
    });
    await expect(dialog).toHaveCount(0);
    await sourceButton.click();
    await expect(dialog).toBeVisible();
    expect(
      await dialog.evaluate((element) => {
        const context = document.createElement("canvas").getContext("2d")!;
        context.fillStyle = getComputedStyle(
          element,
          "::backdrop",
        ).backgroundColor;
        context.fillRect(0, 0, 1, 1);
        return [...context.getImageData(0, 0, 1, 1).data];
      }),
    ).toEqual([0, 0, 0, 128]);
    const sizes = await page
      .locator(
        '[data-testid="source-settings"] label, [data-testid="receiver-settings"] label',
      )
      .evaluateAll((labels) =>
        labels.map((label) => getComputedStyle(label).fontSize),
      );
    expect(new Set(sizes)).toEqual(new Set(["14px"]));
    expect(
      await page
        .getByText("Demodulation", { exact: true })
        .evaluate((label) => getComputedStyle(label).fontSize),
    ).toBe("14px");
    const checkbox = page.getByRole("checkbox", {
      name: "Tuner AGC",
      exact: true,
    });
    expect(
      await checkbox.evaluate((input) => getComputedStyle(input).appearance),
    ).toBe("none");
    await checkbox.click();
    await expect(checkbox).not.toBeChecked();
    await expect(page.getByLabel("Gain", { exact: true })).toBeEnabled();
    await page
      .getByRole("button", { name: "Increase PPM correction", exact: true })
      .click();
    await expect(
      page.getByLabel("PPM correction", { exact: true }),
    ).toHaveValue("1");
    await page
      .getByRole("button", { name: "Decrease PPM correction", exact: true })
      .click();
    await expect(
      page.getByLabel("PPM correction", { exact: true }),
    ).toHaveValue("0");
    await expect(
      dialog.getByRole("checkbox", { name: "I/Q correction", exact: true }),
    ).toBeVisible();
    await expect(
      dialog.getByRole("checkbox", { name: "Invert I/Q", exact: true }),
    ).toBeVisible();
    await page.screenshot({
      path: `test-results/source-dialog-${test.info().project.name}.png`,
      fullPage: true,
    });
    await dialog
      .getByRole("button", { name: "Close source settings", exact: true })
      .click();
    await expect(dialog).toHaveCount(0);
    await expect(sourceButton).toBeFocused();
    await sourceButton.click();
    await page.mouse.click(5, 5);
    await expect(dialog).toHaveCount(0);
    await expect(sourceButton).toBeFocused();
    await sourceButton.click();
    const decimation = dialog.getByRole("combobox", {
      name: "Decimation",
      exact: true,
    });
    await decimation.focus();
    await decimation.press("ArrowDown");
    await expect(decimation).toHaveAttribute("aria-expanded", "true");
    await decimation.press("Escape");
    await expect(dialog).toBeVisible();
    await expect(decimation).toHaveAttribute("aria-expanded", "false");
    await decimation.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect(sourceButton).toBeFocused();

    let desktopFrequencySize = "";
    for (const width of [1440, 1024, 768, 744, 640, 320, 375]) {
      await page.setViewportSize({ width, height: 1000 });
      await expect
        .poll(async () =>
          page
            .locator('canvas[aria-label="Spectrum · click to tune"]')
            .evaluate((canvas: HTMLCanvasElement) =>
              Math.abs(
                canvas.width -
                  Math.round(canvas.clientWidth * devicePixelRatio),
              ),
            ),
        )
        .toBe(0);
      const device = (await page.getByTestId("device-controls").boundingBox())!;
      const frequency = (await page
        .getByTestId("frequency-controls")
        .boundingBox())!;
      const actions = (await page
        .getByTestId("reception-actions")
        .boundingBox())!;
      const picker = (await select.boundingBox())!;
      const listen = (await page
        .getByRole("button", { name: "Listen", exact: true })
        .boundingBox())!;
      const scheduleButton = page.getByRole("button", {
        name: "New schedule",
        exact: true,
      });
      const schedule = (await scheduleButton.boundingBox())!;
      const rec = (await page
        .getByRole("button", { name: "Rec", exact: true })
        .boundingBox())!;
      const wrench = (await sourceButton.boundingBox())!;
      const header = page.getByRole("region", {
        name: "Reception controls",
        exact: true,
      });
      const bounds = (await header.boundingBox())!;
      const digits = header.getByRole("group", {
        name: "Frequency Hz",
        exact: true,
      });
      const digitsBox = (await digits.boundingBox())!;
      const antenna = (await page
        .getByTestId("device-controls")
        .locator("svg")
        .first()
        .boundingBox())!;
      const tabs = (await page
        .getByRole("tablist", { name: "Workspace view", exact: true })
        .boundingBox())!;
      const lastTab = (await page
        .getByRole("tab", { name: "Recordings", exact: true })
        .boundingBox())!;
      expect(lastTab.x + lastTab.width).toBeLessThanOrEqual(
        tabs.x + tabs.width,
      );
      expect(tabs.x + tabs.width).toBeLessThanOrEqual(width);
      const activity = (await page
        .getByTestId("recording-activity")
        .boundingBox())!;
      expect(activity.x).toBeGreaterThanOrEqual(tabs.x + tabs.width + 7);
      expect(activity.x + activity.width).toBeLessThanOrEqual(width - 15);
      for (const tab of await page.getByRole("tab").all()) {
        await expect(tab).toHaveCSS("font-size", "14px");
        await expect(tab.locator("svg")).toHaveCSS("width", "14px");
      }
      const spanControl = page.getByLabel("Display span", { exact: true });
      if (width >= 640) await expect(spanControl).toBeVisible();
      else await expect(spanControl).toBeHidden();
      expect(Math.abs(listen.height - picker.height)).toBeLessThan(1);
      expect(Math.abs(rec.height - picker.height)).toBeLessThan(1);
      const stepper = (await page
        .getByRole("button", {
          name: "Increase frequency",
          exact: true,
        })
        .boundingBox())!;
      expect(wrench.x - stepper.x - stepper.width).toBeGreaterThanOrEqual(11);
      const actionGap = width >= 360 ? 11 : 4;
      expect(rec.x - listen.x - listen.width).toBeGreaterThanOrEqual(actionGap);
      expect(schedule.x - rec.x - rec.width).toBeGreaterThanOrEqual(actionGap);
      expect(Math.abs(schedule.y - listen.y)).toBeLessThan(1);
      const scheduleLabel = scheduleButton.locator("span");
      await expect(scheduleLabel).toHaveCSS("text-overflow", "ellipsis");
      expect(
        await scheduleLabel.evaluate(
          (label) => label.scrollWidth > label.clientWidth,
        ),
      ).toBe(width < 640);
      for (const name of ["Listen", "Rec", "New schedule"]) {
        const button = page.getByRole("button", { name, exact: true });
        await expect(button).toHaveCSS("font-size", "14px");
        await expect(button).toHaveCSS("padding-left", "12px");
        await expect(button).toHaveCSS("padding-right", "12px");
      }
      expect(Math.abs(schedule.height - picker.height)).toBeLessThan(1);
      expect(schedule.x + schedule.width).toBeLessThanOrEqual(
        bounds.x + bounds.width,
      );
      await expect(scheduleButton).toHaveCSS("white-space", "nowrap");
      expect(
        Math.abs(
          wrench.y + wrench.height / 2 - digitsBox.y - digitsBox.height / 2,
        ),
      ).toBeLessThan(1);
      expect(
        Math.abs(rec.y + rec.height / 2 - listen.y - listen.height / 2),
      ).toBeLessThan(1);
      expect(device.y + device.height).toBeLessThanOrEqual(frequency.y);
      expect(Math.abs(device.x - frequency.x)).toBeLessThan(1);
      expect(Math.abs(device.width - frequency.width)).toBeLessThan(1);
      expect(Math.abs(digitsBox.x - antenna.x)).toBeLessThan(1);
      const padding = width >= 640 ? 20 : 16;
      expect(
        Math.abs(device.y + device.height - picker.y - picker.height - padding),
      ).toBeLessThan(1);
      expect(
        Math.abs(
          actions.x + actions.width - schedule.x - schedule.width - padding,
        ),
      ).toBeLessThan(1);
      const frequencySize = await digits.evaluate(
        (element) => getComputedStyle(element).fontSize,
      );
      if (width === 1440) desktopFrequencySize = frequencySize;
      expect(frequencySize).toBe(desktopFrequencySize);
      await expect(header.getByText("Hz", { exact: true })).toHaveCSS(
        "font-size",
        "14px",
      );
      if (width >= 640) {
        expect(bounds.height).toBeLessThan(180);
        const center = frequency.y + frequency.height / 2;
        for (const element of [
          digits,
          header.getByText("Hz", { exact: true }),
          header.getByRole("button", { name: "Edit frequency", exact: true }),
          sourceButton,
          header.getByRole("button", { name: "Listen", exact: true }),
        ]) {
          const box = (await element.boundingBox())!;
          expect(Math.abs(box.y + box.height / 2 - center)).toBeLessThan(1);
        }
      } else {
        expect(digitsBox.y + digitsBox.height).toBeLessThan(actions.y);
        expect(Math.abs(listen.y - actions.y - 1 - padding)).toBeLessThan(1);
        expect(bounds.height).toBeLessThan(240);
        await header
          .getByRole("button", { name: "Edit frequency", exact: true })
          .click();
        const input = header.getByRole("textbox", {
          name: "Frequency Hz",
          exact: true,
        });
        await expect(input).toHaveValue("000.080.000.000");
        await input.press("Escape");
      }
      const receiver = (await page
        .getByTestId("receiver-settings")
        .boundingBox())!;
      const displays = (await page
        .getByTestId("reception-displays")
        .boundingBox())!;
      if (width >= 640) {
        expect(receiver.x).toBeLessThan(displays.x);
        expect(Math.abs(receiver.y - displays.y)).toBeLessThan(1);
        expect(displays.width / receiver.width).toBeGreaterThan(2);
        expect(displays.width / receiver.width).toBeLessThan(2.3);
      } else
        expect(displays.y + displays.height).toBeLessThanOrEqual(receiver.y);
      const levels = (await page.getByTestId("audio-levels").boundingBox())!;
      const spectrum = (await page
        .getByRole("region", { name: "Spectrum analyzer", exact: true })
        .boundingBox())!;
      const trace = (await page
        .locator('canvas[aria-label="Spectrum · click to tune"]')
        .boundingBox())!;
      const waterfall = (await page
        .locator('canvas[aria-label="Waterfall"]')
        .boundingBox())!;
      const metrics = (await page.getByTestId("signal-metrics").boundingBox())!;
      expect(levels.y + levels.height).toBeLessThanOrEqual(spectrum.y);
      expect(trace.y + trace.height).toBeLessThanOrEqual(waterfall.y);
      expect(waterfall.y + waterfall.height).toBeLessThanOrEqual(metrics.y);
      expect(
        await page.evaluate(
          () => document.documentElement.scrollWidth > innerWidth,
        ),
      ).toBe(false);
      await page.screenshot({
        path: `test-results/workbench-${test.info().project.name}-${width}.png`,
        fullPage: true,
      });
    }
    await sourceButton.click();
    await expect(dialog).toBeVisible();
    const modal = (await dialog.boundingBox())!;
    expect(modal.width).toBeLessThanOrEqual(375 - 32);
    expect(modal.height).toBeLessThanOrEqual(1000 - 32);
    await page.screenshot({
      path: `test-results/source-dialog-${test.info().project.name}-375.png`,
      fullPage: true,
    });
    await dialog
      .getByRole("button", { name: "Close source settings", exact: true })
      .click();
    const canvas = page.locator(
      'canvas[aria-label="Spectrum · click to tune"]',
    );
    await canvas.scrollIntoViewIfNeeded();
    const box = (await canvas.boundingBox())!;
    const position = { x: box.width * 0.65, y: box.height * 0.5 };
    await canvas.hover({ position });
    const tooltip = page.getByRole("tooltip");
    await expect(tooltip).toBeVisible();
    const cursorFrequency = (await tooltip.getAttribute("data-frequency"))!;
    await canvas.click({ position });
    await expect(
      page.getByRole("spinbutton", {
        name: "Frequency digit · 1 Hz",
        exact: true,
      }),
    ).toHaveAttribute("aria-valuenow", cursorFrequency);
    await page
      .getByRole("button", { name: "Center on tuned frequency", exact: true })
      .click();
    await expect(canvas).toHaveAttribute("data-center", cursorFrequency);
    await expect(
      page.locator('canvas[aria-label="Waterfall"]'),
    ).toHaveAttribute("data-center", cursorFrequency);
    await page
      .getByRole("button", { name: "Center on tuned frequency", exact: true })
      .click();
    await expect(canvas).toHaveAttribute("data-center", cursorFrequency);
    await expect(page.getByText("Click to tune", { exact: true })).toHaveCount(
      0,
    );
    await expect(page.getByText("Live", { exact: true })).toHaveCount(0);
    expect(
      await canvas
        .locator("..")
        .evaluate((element) => getComputedStyle(element).borderRadius),
    ).toBe("6px");
    expect(
      await page
        .locator('canvas[aria-label="Waterfall"]')
        .locator("..")
        .evaluate((element) => getComputedStyle(element).borderRadius),
    ).toBe("6px");
  } finally {
    await request.post("/_test/devices", { data: initial });
  }
});
