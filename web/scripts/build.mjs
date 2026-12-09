import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { build } from "esbuild";
import { supplemental } from "./evidence.mjs";
import { offlineBundle } from "./offline.mjs";

const root = resolve("..");
const profile = process.env.CRAFTGUILD_PROFILE ?? "release";
const target = process.env.CRAFTGUILD_TARGET_DIR ?? resolve(root, "target");
const wasm = resolve(
  target,
  "wasm32-unknown-unknown",
  profile,
  "kanade_wasm.wasm",
);
const version = execFileSync("wasm-bindgen", ["--version"], {
  encoding: "utf8",
}).trim();
if (version !== "wasm-bindgen 0.2.126")
  throw new Error(`Expected wasm-bindgen 0.2.126; got ${version}`);
mkdirSync("generated/wasm", { recursive: true });
execFileSync(
  "wasm-bindgen",
  [
    wasm,
    "--target",
    "web",
    "--out-dir",
    "generated/wasm",
    "--out-name",
    "kanade_wasm",
  ],
  { stdio: "inherit" },
);
execFileSync(
  process.execPath,
  ["node_modules/next/dist/bin/next", "build", "--webpack"],
  { stdio: "inherit", env: { ...process.env, NEXT_TELEMETRY_DISABLED: "1" } },
);
const result = await build({
  entryPoints: ["runtime/dsp-worker.ts", "runtime/pcm-worklet.ts"],
  outdir: "out/runtime",
  bundle: true,
  format: "esm",
  target: "es2022",
  minify: true,
  metafile: true,
  legalComments: "eof",
});
copyFileSync(
  "generated/wasm/kanade_wasm_bg.wasm",
  "out/runtime/kanade_wasm_bg.wasm",
);
const wasmBom = readFileSync(resolve(root, ".craftguild/kanade-wasm/bom.json"));
if (!readFileSync("out/runtime/kanade_wasm_bg.wasm").includes(wasmBom))
  throw new Error("Transformed Wasm did not retain its verified embedded SBOM");
const offline = await offlineBundle("out");
Object.assign(result.metafile.inputs, offline.metafile.inputs);
Object.assign(result.metafile.outputs, offline.metafile.outputs);
mkdirSync("evidence", { recursive: true });
writeFileSync(
  "evidence/metafile.json",
  JSON.stringify(result.metafile, null, 2),
);
const records = supplemental(
  JSON.parse(wasmBom),
  JSON.parse(readFileSync("evidence/webpack-client.json", "utf8")),
);
writeFileSync("evidence/supplemental.json", JSON.stringify(records, null, 2));
console.log(
  `Prepared ${records.length} package/asset evidence records for the embedded Web application.`,
);
// Paths inside the esbuild metafile remain relative to the declared web root.
if (dirname(resolve("out")) !== resolve("."))
  throw new Error("Unexpected output boundary");
