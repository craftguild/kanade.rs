import { execFileSync } from "node:child_process";

// Build setup is outside Playwright's server-start deadline. Physical tests use
// their already prepared native binary and do not build a synthetic source.
if (process.env.KANADE_HARDWARE !== "1") {
  execFileSync(
    "cargo",
    [
      "build",
      "--locked",
      "--release",
      "--manifest-path",
      "../Cargo.toml",
      "-p",
      "kanade-server",
      "--features",
      "test-source",
      "--example",
      "browser_fixture",
    ],
    { stdio: "inherit" },
  );
}
