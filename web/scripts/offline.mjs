import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { build } from "esbuild";

function files(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    return entry.isDirectory() ? files(path) : [path];
  });
}

// Run after the complete Next.js, Wasm, Worker and AudioWorklet export exists.
export async function offlineBundle(directory) {
  const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const assets = files(directory)
    .map((path) => ({
      path,
      name: relative(directory, path).replaceAll("\\", "/"),
    }))
    .filter(({ name }) => name !== "sw.js" && name !== "runtime/config.json")
    .sort((a, b) => a.name.localeCompare(b.name))
    .map(({ path, name }) => ({
      url: "/" + name.split("/").map(encodeURIComponent).join("/"),
      sha256: digest(readFileSync(path)),
    }));
  const result = await build({
    entryPoints: ["runtime/service-worker.ts"],
    outfile: join(directory, "sw.js"),
    bundle: true,
    format: "iife",
    target: "es2022",
    minify: true,
    metafile: true,
    write: false,
    define: {
      // A primitive avoids esbuild's synthetic <define:...> input module, so
      // the artifact evidence retains only real, repository-relative sources.
      __KANADE_ASSETS_JSON__: JSON.stringify(JSON.stringify(assets)),
      __KANADE_VERSION__: '"__KANADE_VERSION__"',
    },
  });
  // Include both asset hashes and the actual compiled worker logic in identity.
  const template = result.outputFiles[0].text;
  const version = digest(template);
  const script = template.replaceAll("__KANADE_VERSION__", version);
  writeFileSync(join(directory, "sw.js"), script);
  Object.values(result.metafile.outputs)[0].bytes = Buffer.byteLength(script);
  return { version, assets, metafile: result.metafile };
}
