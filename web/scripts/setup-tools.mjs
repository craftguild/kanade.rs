// Explicit acquisition of the exact producer used by the committed contract.
import { createHash } from "node:crypto";
import { mkdir, rename, writeFile } from "node:fs/promises";
const host = `${process.platform}:${process.arch}`;
const target = {
  "darwin:arm64": "aarch64-apple-darwin",
  "linux:x64": "x86_64-unknown-linux-gnu",
}[host];
if (!target) throw new Error(`No published Chigiri initializer for ${host}`);
const version = "0.2.1";
const name = `chigiri-v${version}-${target}`;
const base = `https://github.com/craftguild/chigiri.rs/releases/download/v${version}/`;
async function download(name) {
  const response = await fetch(base + name);
  if (!response.ok)
    throw new Error(`Download failed (${response.status}): ${name}`);
  return Buffer.from(await response.arrayBuffer());
}
const sums = (await download(`SHA256SUMS-${target}.txt`)).toString("utf8");
const expected = sums
  .split("\n")
  .map((line) => line.trim().split(/\s+/))
  .find((parts) => parts[1]?.replace(/^\*/, "") === name)?.[0];
const data = await download(name);
if (!expected || createHash("sha256").update(data).digest("hex") !== expected)
  throw new Error("Chigiri release checksum mismatch");
await mkdir(".tools", { recursive: true });
const temporary = `.tools/chigiri-${process.pid}.download`;
await writeFile(temporary, data, { mode: 0o755, flag: "wx" });
await rename(temporary, ".tools/chigiri");
console.log(
  `Verified Chigiri ${version} for ${target}; installed in .tools/chigiri`,
);
