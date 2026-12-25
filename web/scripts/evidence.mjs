import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { relative, resolve } from "node:path";

function files(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const name = `${directory}/${entry.name}`;
    return entry.isDirectory() ? files(name) : [name];
  });
}

export function supplemental(wasmBom, stats) {
  const root = resolve(".");
  const lock = JSON.parse(readFileSync("package-lock.json", "utf8"));
  const shipped = files("out");
  const exported = (name) =>
    existsSync(`out/${name}`)
      ? name
      : existsSync(`out/_next/${name}`)
        ? `_next/${name}`
        : null;
  const chunkFiles = new Map(
    (stats.chunks ?? []).map((chunk) => [
      chunk.id,
      chunk.files.map(exported).filter(Boolean),
    ]),
  );
  for (const asset of stats.assets ?? []) {
    const name = asset.name && exported(asset.name);
    if (
      name &&
      (asset.name.startsWith("static/chunks/") ||
        asset.name.endsWith(".css")) &&
      statSync(`out/${name}`).size !== asset.size
    )
      throw new Error(`Exported asset differs from Webpack: ${name}`);
  }
  const packages = new Map();

  function identity(path) {
    const input = relative(root, path).replaceAll("\\", "/");
    const match = input.match(/^(.*node_modules\/(?:@[^/]+\/)?[^/]+)(?:\/|$)/);
    if (!match) return null;
    const directory = match[1];
    const installed = JSON.parse(
      readFileSync(`${directory}/package.json`, "utf8"),
    );
    const entry = lock.packages[directory];
    if (!entry || entry.link || entry.version !== installed.version)
      throw new Error(`Package lock mismatch: ${directory}`);
    return { directory, ...installed };
  }

  function visit(module, inherited = []) {
    const chunks = module.chunks?.length ? module.chunks : inherited;
    const outputs = chunks.flatMap((chunk) => chunkFiles.get(chunk) ?? []);
    const resource = module.nameForCondition;
    if (
      resource &&
      outputs.length &&
      existsSync(resource) &&
      statSync(resource).isFile()
    ) {
      const pkg = identity(resource);
      if (pkg) {
        const key = `npm:${pkg.name}@${pkg.version}`;
        if (!packages.has(key)) packages.set(key, { pkg, files: new Set() });
        outputs.forEach((output) =>
          packages.get(key).files.add(`web/out/${output}`),
        );
      }
    }
    module.modules?.forEach((child) => visit(child, chunks));
  }
  stats.modules?.forEach((module) => visit(module));
  for (const chunk of stats.chunks ?? [])
    chunk.modules?.forEach((module) => visit(module, [chunk.id]));
  if (![...packages.values()].some(({ pkg }) => pkg.name === "next"))
    throw new Error("Missing Next.js client-module evidence");

  const records = [...packages].map(([reference, { pkg, files }]) => ({
    name: pkg.name,
    version: pkg.version,
    type: "library",
    reference,
    files: [...files].sort(),
    license: typeof pkg.license === "string" ? pkg.license : undefined,
    evidence:
      "Webpack production client chunk/module membership mapped to the matching installed package and package-lock v3. Package-level evidence includes code bundled inside that npm package; it does not claim symbol-level reachability.",
  }));
  const lucide = records.find((record) => record.name === "lucide-react");
  if (!lucide) throw new Error("Missing Lucide icon package evidence");
  lucide.files.push(
    "web/out/favicon.png",
    "web/out/icons/kanade-192.png",
    "web/out/icons/kanade-512.png",
    "web/out/icons/kanade-maskable-512.png",
    "web/out/notices/lucide.txt",
  );
  lucide.evidence +=
    " The favicon and PWA icons derive from Lucide AudioWaveform, rendered as raised glass over a generated marbled level-meter palette, with the package license retained.";
  const tailwind = JSON.parse(
    readFileSync("node_modules/tailwindcss/package.json", "utf8"),
  );
  const css = shipped.filter((path) => path.endsWith(".css"));
  if (!css.length) throw new Error("No exported Tailwind stylesheet");
  records.push({
    name: "tailwindcss",
    version: tailwind.version,
    type: "library",
    reference: `npm:tailwindcss@${tailwind.version}`,
    license: "MIT",
    files: css.map((path) => `web/${path}`),
    evidence:
      "app/globals.css imports tailwindcss; the locked @tailwindcss/postcss pipeline expands its preflight and utility definitions into these exported CSS assets.",
  });
  const wasmFile = "web/out/runtime/kanade_wasm_bg.wasm";
  const font = JSON.parse(
    readFileSync("node_modules/@fontsource/ibm-plex-mono/package.json", "utf8"),
  );
  if (
    lock.packages["node_modules/@fontsource/ibm-plex-mono"]?.version !==
    font.version
  )
    throw new Error("IBM Plex Mono package lock mismatch");
  const fontFiles = shipped.filter((path) => path.endsWith(".woff2"));
  if (fontFiles.length !== 4)
    throw new Error("Expected four self-hosted IBM Plex Mono faces");
  records.push({
    name: font.name,
    version: font.version,
    type: "library",
    reference: `npm:${font.name}@${font.version}`,
    license: font.license,
    files: [
      ...fontFiles.map((path) => `web/${path}`),
      "web/out/third-party/ibm-plex-mono/LICENSE",
    ],
    evidence:
      "app/globals.css imports the locked IBM Plex Mono Latin 400/500/600/700 faces. These are the four emitted WOFF2 assets, accompanied by the package's SIL Open Font License.",
  });
  for (const component of [wasmBom.metadata.component, ...wasmBom.components]) {
    records.push({
      name: component.name,
      version: component.version,
      type: component.type,
      reference: `wasm:${component["bom-ref"]}`,
      files: [wasmFile],
      license: component.licenses?.find((license) => license.expression)
        ?.expression,
      evidence:
        "Runtime component in the verified wasm32-unknown-unknown artifact SBOM, retained verbatim in the transformed Wasm module. Target-specific package graph, not the native server graph.",
    });
  }
  const app = JSON.parse(readFileSync("package.json", "utf8"));
  records.push({
    name: app.name,
    version: app.version,
    type: "application",
    reference: "kanade:exported-web",
    files: shipped.map((path) => `web/${path}`).sort(),
    evidence:
      "Exact Next.js static export plus esbuild Worker/AudioWorklet and wasm-bindgen output. This record owns generated HTML, RSC payloads, runtime scaffolding and first-party assets; third-party packages are identified separately from actual client-build evidence.",
  });
  // Resolve all recorded assets before publishing evidence.
  for (const record of records)
    for (const file of record.files) {
      if (!existsSync(resolve(root, "..", file)))
        throw new Error(`Missing evidence asset ${file}`);
    }
  return records;
}
