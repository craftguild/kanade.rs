// Orchestrate the standard generator and its source-bound ownership report.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  lstatSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const [mode = "generate", target] = process.argv.slice(2);
if (!["generate", "check", "ownership", "reproduce"].includes(mode))
  throw new Error("Expected generate, check, ownership or reproduce DIRECTORY");
if (mode === "reproduce" && !target)
  throw new Error("Expected a reproduction directory");
const output =
  mode === "reproduce"
    ? resolve(target)
    : join(root, "web/generated/recording");
if (
  mode === "reproduce" &&
  (!lstatSync(output).isDirectory() ||
    lstatSync(output).isSymbolicLink() ||
    readdirSync(output).length)
)
  throw new Error("Reproduction requires an empty private directory");
execFileSync(
  process.execPath,
  [
    join(root, "web/node_modules/@graphql-codegen/cli/cjs/bin.js"),
    "--config",
    join(root, "web/codegen.mjs"),
    ...(["check", "ownership"].includes(mode) ? ["--check"] : []),
  ],
  {
    cwd: join(root, "web"),
    stdio: "inherit",
    env: { ...process.env, KANADE_CODEGEN_OUTPUT: output },
  },
);
if (mode === "ownership") {
  const hash = (path) =>
    createHash("sha256")
      .update(readFileSync(join(root, path)))
      .digest("hex");
  const inputs = Object.fromEntries(
    [
      "graphql/schema.graphql",
      "web/graphql/recordings.graphql",
      "web/codegen.mjs",
      "web/scripts/recording-codegen.mjs",
      "web/package.json",
      "web/package-lock.json",
    ].map((path) => [path, hash(path)]),
  );
  const files = Object.fromEntries(
    ["schema.ts", "recordings.ts"].map((name) => {
      const path = `web/generated/recording/${name}`;
      return [path, hash(path)];
    }),
  );
  mkdirSync(join(root, ".craftguild"), { recursive: true });
  writeFileSync(
    join(root, ".craftguild/recording-web-ownership.json"),
    JSON.stringify(
      {
        schema_version: 1,
        owner: "kanade-recording-web-contract",
        generator_revision: hash("web/package-lock.json"),
        inputs,
        files,
      },
      null,
      2,
    ),
  );
}
