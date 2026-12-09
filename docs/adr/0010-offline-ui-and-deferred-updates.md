# 0010: Cache the common UI and defer asset activation

- Status: Accepted
- Recorded: 2026-12-08

## Context

Standalone reception acquires USB and processes I/Q on the user's device, so downloading the interface should not require a permanent internet connection.
Loopback and remote-source modes use the same interface and benefit from the same asset policy, while still requiring a reachable receiver owner.
An open receiver runs Wasm, a Worker and an AudioWorklet whose versions must remain consistent during reception.
The owner chose to wait until all open application windows close before activating a prepared update, and requested that PC hard reload still fetch current network assets.

## Decision

Use a root-scoped Service Worker and the browser's normal install, waiting and activation lifecycle for every UI mode.
Do not force activation, claim uncontrolled clients or automatically reload a receiving page.
The build generates a complete static inventory with SHA-256 hashes and a version derived from the inventory and compiled Service Worker logic.
Install verifies every response into a separate version cache; any failure removes that incomplete cache and leaves the previous version intact.
Activation removes older application static caches only after the browser has released the old controlled clients.
The browser's hard-reload bypass remains a one-navigation network path and does not clear other clients' caches or preferences.

Keep runtime configuration outside the static inventory: fetch it on startup with a three-second transport timeout, retaining only a validated per-origin value for network failure fallback.
Reject invalid configurations and preserve the error on a first launch with no known configuration; do not infer standalone from an unreachable backend.
GraphQL, binary I/Q, recording commands and downloads stay network-only, without offline queues or replay.
Preserve the original isolation headers in cached responses.
Use a Web App Manifest with self-hosted icons, and disable mobile pinch zoom through viewport and touch-action declarations while preserving panning and controls.

The cache lifecycle is transient browser delivery state rather than a persistent business entity.
Browser lifecycle events and preparation/failure diagnostics provide the appropriate operational history; no application database or Header–Detail relationship is introduced.

## Alternatives

Network-first retrieval of each individual asset could mix old HTML and Wasm with new runtime code during a partial deployment.
Immediate Service Worker takeover could interrupt reception and defeat the native hard-reload bypass.
Caching API replies or queued recording commands would create stale state and delayed effects unrelated to the requested offline interface.
A standalone-only cache would duplicate UI behavior and omit local-network use without internet access.

## Consequences

A complete first online download is required, and an update needs room for both the old and new assets until activation.
Open tabs can delay an update intentionally; hard reload provides a network path for one page.
Storage eviction can remove offline availability, and operating-system accessibility settings can override zoom preferences.
Offline assets do not make an unreachable recording or receiver owner available.
Browser tests exercise actual exported Wasm and workers, failed updates, multiple tabs, hard reload and trusted mobile touch input; physical Android USB use remains separate qualification.

## References

- [Offline and update guide](../guides/offline.md)
- [Service Worker lifecycle](https://web.dev/articles/service-worker-lifecycle)
- [Hard reload and Service Workers](https://developer.chrome.com/docs/workbox/improving-development-experience#shift_and_reload)
- [Execution modes](0001-execution-modes-and-portable-dsp.md)
