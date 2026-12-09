# Installation, offline assets and updates

The same installable Web UI serves standalone, loopback and remote-source modes.
Open the application online once and allow its static assets to finish downloading before relying on offline startup.
Where the browser offers installation, install kanade.rs from its menu to open it as an app.
HTTPS or localhost and Service Worker support are required for offline assets.

The application caches the complete exported interface, Rust/Wasm, DSP Worker, AudioWorklet, fonts, icons and component notices.
A normal offline opening or reload uses that cached version.
Browser storage limits, private browsing and storage eviction can remove these assets; installation does not guarantee permanent storage.
Saved receiver preferences remain browser-local, and reopening never starts reception automatically.

## Reception and server connections

Cached assets do not supply a receiver or recording server.
Standalone can receive through a compatible USB device in Chrome without an internet connection once the assets are cached and USB access is available.
Loopback and remote-source modes still need their native owner or relay to be reachable for listening, schedules, recordings and downloads.
Local-network connections remain permitted even when internet connectivity is unavailable.
There is no offline command queue, mutation replay or cached recording download.

The runtime configuration is fetched from the current origin on each startup, with a three-second transport timeout.
If that request fails or times out, the UI uses the last validated configuration for that origin.
An invalid configuration or a first startup with no available configuration shows an error.
It never automatically changes a server-backed UI into standalone mode.

## Updates and hard reload

Online openings check for updates and prepare a complete replacement in the background.
Every static file must match the build's SHA-256 inventory before that version can become active.
A failed or incomplete download leaves the previous version available.
Existing tabs and installed-app windows keep their current assets and reception; close all of them, then reopen to use a prepared update.

On a PC, Cmd+Shift+R or Ctrl+Shift+R performs the browser's hard reload and fetches current network assets for that page.
It does not clear the offline cache, force other tabs to update or change saved preferences.
Hard reload requires the server; use a normal opening or reload when offline.

Mobile pinch zoom is disabled while normal scrolling and controls remain available.
Operating-system accessibility settings may override a site's zoom preferences.
Desktop keyboard zoom keeps its native behavior.

## Hosting

Serve the entire exported tree at the origin root, including `/sw.js`, `/manifest.webmanifest` and `/icons/`.
Revalidate `/sw.js` and HTML rather than giving them an immutable HTTP cache policy.
Keep previous hashed files available while deploying a new version; a mixed deployment fails validation and can retry on a later online opening.
Send the isolation headers described in [standalone hosting](standalone.md#static-hosting) on the original responses so offline HTML preserves shared-memory audio support.
The native executable supplies these headers and the Service Worker revalidation policy.

The icon uses a Lucide AudioWaveform-derived glass mark over a generated marbled background in the level-meter colors.
Its delivery sizes are in `web/public/icons/`; the original raster is `assets/pwa-icon.png`, with the Lucide license served at `/notices/lucide.txt`.
