import { createServer, type Server } from "node:http";
import {
  cpSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import { offlineBundle } from "../../scripts/offline.mjs";

// Real exported application and real SW lifecycle, on a separate test origin.
export class OfflineHost {
  readonly directory = mkdtempSync(join(tmpdir(), "kanade-offline-"));
  readonly requests: string[] = [];
  readonly versions = new Map<string, string>();
  release = "A";
  config: unknown = { standalone: true };
  configFailure: "disconnect" | "timeout" | undefined;
  assetFailure: "missing" | "integrity" | undefined;
  origin = "";
  server: Server;

  constructor() {
    this.server = createServer((request, response) => {
      const path = new URL(request.url!, "http://localhost").pathname;
      this.requests.push(`${request.method} ${path}`);
      response.setHeader("Cross-Origin-Opener-Policy", "same-origin");
      response.setHeader("Cross-Origin-Embedder-Policy", "require-corp");
      response.setHeader("Cross-Origin-Resource-Policy", "same-origin");
      response.setHeader("Cache-Control", "no-store");
      if (path === "/runtime/config.json") {
        if (this.configFailure === "disconnect")
          return request.socket.destroy();
        if (this.configFailure === "timeout") return;
        response.setHeader("Content-Type", "application/json");
        return response.end(JSON.stringify(this.config));
      }
      if (path === "/graphql") {
        response.setHeader("Content-Type", "application/json");
        return response.end(JSON.stringify({ data: { devices: [] } }));
      }
      if (this.assetFailure && path === "/runtime/pcm-worklet.js") {
        response.statusCode = this.assetFailure === "missing" ? 503 : 200;
        return response.end("incomplete deployment");
      }
      const root = join(this.directory, this.release);
      const file = resolve(root, "." + (path === "/" ? "/index.html" : path));
      if (!file.startsWith(root + "/")) {
        response.statusCode = 404;
        return response.end();
      }
      try {
        const bytes = readFileSync(file);
        const types: Record<string, string> = {
          ".html": "text/html",
          ".js": "text/javascript",
          ".css": "text/css",
          ".wasm": "application/wasm",
          ".json": "application/json",
          ".webmanifest": "application/manifest+json",
          ".png": "image/png",
          ".woff2": "font/woff2",
          ".txt": "text/plain",
        };
        response.setHeader(
          "Content-Type",
          types[extname(file)] ?? "application/octet-stream",
        );
        response.end(bytes);
      } catch {
        response.statusCode = 404;
        response.end();
      }
    });
  }

  async start() {
    for (const release of ["A", "B"]) {
      const root = join(this.directory, release);
      cpSync("out", root, { recursive: true });
      const html = readFileSync(join(root, "index.html"), "utf8");
      writeFileSync(
        join(root, "index.html"),
        html.replace("<html", `<html data-release="${release}"`),
      );
      writeFileSync(join(root, "_release.txt"), release);
      this.versions.set(release, (await offlineBundle(root)).version);
    }
    await new Promise<void>((ready) =>
      this.server.listen(0, "127.0.0.1", ready),
    );
    const address = this.server.address();
    if (!address || typeof address === "string")
      throw new Error("No test address");
    this.origin = `http://127.0.0.1:${address.port}`;
  }

  async close() {
    this.server.closeAllConnections();
    await new Promise<void>((closed) => this.server.close(() => closed()));
    rmSync(this.directory, { recursive: true, force: true });
  }
}
