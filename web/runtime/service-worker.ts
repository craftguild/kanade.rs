export {};

declare const __KANADE_ASSETS_JSON__: string;
declare const __KANADE_VERSION__: string;
const assets = JSON.parse(__KANADE_ASSETS_JSON__) as {
  url: string;
  sha256: string;
}[];
const worker = self as unknown as ServiceWorkerGlobalScope;
const prefix = "kanade-static-";
const cacheName = prefix + __KANADE_VERSION__;
const paths = new Set(assets.map(({ url }) => url));

async function install() {
  const cache = await caches.open(cacheName);
  try {
    // Sequential writes also bound memory while hashing the Wasm and JS assets.
    for (const asset of assets) {
      const response = await fetch(asset.url, {
        cache: "no-store",
        redirect: "error",
        credentials: "same-origin",
        signal: AbortSignal.timeout(30_000),
      });
      if (!response.ok) throw new Error(`Asset unavailable: ${asset.url}`);
      const bytes = await response.clone().arrayBuffer();
      const digest = await crypto.subtle.digest("SHA-256", bytes);
      const hash = Array.from(new Uint8Array(digest), (byte) =>
        byte.toString(16).padStart(2, "0"),
      ).join("");
      if (hash !== asset.sha256)
        throw new Error(`Asset integrity mismatch: ${asset.url}`);
      // Preserve the server's isolation and content-type headers verbatim.
      await cache.put(asset.url, response);
    }
    console.info("kanade offline assets prepared", __KANADE_VERSION__);
  } catch (error) {
    await caches.delete(cacheName);
    console.warn("kanade offline asset installation failed", error);
    throw error;
  }
}

worker.addEventListener("install", (event) => event.waitUntil(install()));
worker.addEventListener("activate", (event) => {
  // The browser waits for old clients to close. Never skipWaiting or claim them:
  // this also preserves the native, one-navigation hard-reload bypass.
  event.waitUntil(
    caches
      .keys()
      .then((names) =>
        Promise.all(
          names
            .filter((name) => name.startsWith(prefix) && name !== cacheName)
            .map((name) => caches.delete(name)),
        ),
      ),
  );
});
worker.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== worker.location.origin) return;
  const path =
    request.mode === "navigate" && url.pathname === "/"
      ? "/index.html"
      : url.pathname;
  // Runtime config, GraphQL, I/Q and recording downloads are never intercepted.
  if (!paths.has(path)) return;
  event.respondWith(
    caches.open(cacheName).then(async (cache) => {
      const cached = await cache.match(path);
      return cached ?? fetch(request);
    }),
  );
});
