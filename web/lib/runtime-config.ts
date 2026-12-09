export type RuntimeConfig = { standalone: boolean };
const cacheName = "kanade-runtime-config-v1";
const configPath = "/runtime/config.json";
class InvalidConfiguration extends Error {}

function validate(value: unknown): RuntimeConfig {
  if (
    !value ||
    typeof value !== "object" ||
    !("standalone" in value) ||
    typeof value.standalone !== "boolean"
  )
    throw new InvalidConfiguration("Invalid runtime configuration");
  return { standalone: value.standalone };
}

async function previousConfig(): Promise<RuntimeConfig | undefined> {
  try {
    const response = await (await caches.open(cacheName)).match(configPath);
    if (response) return validate(await response.json());
  } catch (error) {
    console.warn("kanade cached runtime configuration unavailable", error);
  }
}

export async function loadRuntimeConfig(
  signal: AbortSignal,
): Promise<RuntimeConfig> {
  const controller = new AbortController();
  const abort = () => controller.abort();
  signal.addEventListener("abort", abort, { once: true });
  if (signal.aborted) abort();
  const timeout = setTimeout(() => controller.abort(), 3_000);
  try {
    let config: RuntimeConfig;
    try {
      const response = await fetch(configPath, {
        cache: "no-store",
        signal: controller.signal,
      });
      if (!response.ok)
        throw new InvalidConfiguration("Runtime configuration unavailable");
      config = validate(await response.json());
    } catch (error) {
      if (
        signal.aborted ||
        error instanceof InvalidConfiguration ||
        error instanceof SyntaxError
      )
        throw error;
      const previous = await previousConfig();
      if (!previous) throw error;
      console.info("kanade using last validated runtime configuration");
      return previous;
    }
    try {
      const cache = await caches.open(cacheName);
      await cache.put(configPath, Response.json(config));
    } catch (error) {
      console.warn("kanade runtime configuration could not be cached", error);
    }
    return config;
  } finally {
    clearTimeout(timeout);
    signal.removeEventListener("abort", abort);
  }
}
