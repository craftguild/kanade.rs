import { defineConfig, devices } from "@playwright/test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
const hardware = process.env.KANADE_HARDWARE === "1";
const binary =
  process.env.KANADE_BINARY ?? "../target/aarch64-apple-darwin/release/kanade";
const upstream = process.env.KANADE_UPSTREAM;
const hardwareStorage =
  hardware && !upstream
    ? mkdtempSync(join(tmpdir(), "kanade-hardware-"))
    : null;
if (hardwareStorage)
  process.on("exit", () =>
    rmSync(hardwareStorage, { recursive: true, force: true }),
  );
const quote = (value: string) => "'" + value.replaceAll("'", "'\\''") + "'";
const hardwareCommand = [
  binary,
  "ui",
  ...(upstream ? ["--connect", upstream] : ["--loopback"]),
  "--port",
  "8877",
  ...(hardwareStorage
    ? [
        "--config-dir",
        join(hardwareStorage, "state"),
        "--recordings-dir",
        join(hardwareStorage, "audio"),
      ]
    : []),
]
  .map(quote)
  .join(" ");
export default defineConfig({
  testDir: "./tests/browser",
  timeout: 45_000,
  workers: 1,
  use: {
    baseURL: "http://127.0.0.1:8877",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
  },
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"] } },
    { name: "firefox", use: { ...devices["Desktop Firefox"] } },
    {
      name: "webkit",
      // Linux's headless compositor makes stability checks much slower than
      // macOS. This bounds the scenario, not a foreground refresh-rate target.
      timeout: process.platform === "linux" ? 90_000 : 45_000,
      use: { ...devices["Desktop Safari"] },
    },
  ],
  webServer: {
    command: hardware
      ? hardwareCommand
      : quote(
          join(
            process.env.CARGO_TARGET_DIR ?? "../target",
            "release",
            "examples",
            "browser_fixture",
          ),
        ),
    url: "http://127.0.0.1:8877",
    reuseExistingServer: false,
    timeout: 180_000,
    gracefulShutdown: { signal: "SIGINT", timeout: 10_000 },
  },
});
