# Standalone reception

Open [Web SDR](https://web-sdr.x-apps.io) in Chrome to receive with your own USB device without installing the native application.
The site provides the interface and Wasm processing; it does not provide a remote receiver or a synthetic signal.

To serve the same interface locally from a built executable:

```sh
kanade ui --standalone --port 8080
```

Open the printed URL in Chrome, enter a frequency and press Listen.
Chrome asks which USB receiver to use; select the connected RTL-SDR and connect.
After permission is granted, the receiver appears in the picker and Listen can reopen it without another chooser.
Stop releases the USB interface; another SDR application must release it before Chrome can acquire it.
Settings remain in the browser's existing local preferences, and reloading does not start reception.
The common [offline asset and update policy](offline.md) also applies to standalone; complete the first online download before relying on offline startup.

This mode supports RTL2832U devices with an R820T/R828D tuner exposed as USB ID 0bda:2832 or 0bda:2838, with a current frequency range of 28.8–1766 MHz.
It uses the 2.00 MS/s fallback because this WebUSB adapter does not expose a maximum sample rate.
Raw I/Q is buffered for 200 ms and paced into the same Rust/Wasm demodulator, noise reduction, spectrum and AudioWorklet path used by server-backed listening.
The browser owns USB; the native process only serves files and isolation headers.
It does not open SQLite or expose GraphQL, I/Q WebSocket or recording endpoints.
`--standalone`, `--loopback` and `--connect` are mutually exclusive, and storage-directory flags do not apply to standalone.

Schedules, Recordings, Rec, New schedule and the global Rec indicator stay visible but disabled, with a not-allowed cursor.
Server-mode navigation preferences are retained while standalone projects the current view to Listen.
When the browser has no secure-context WebUSB capability, a dark blurred overlay covers the inert interface with centered English Chrome guidance and a USB icon.
Capability detection controls access; no user-agent string is used to guess API availability.
WebUSB requires a secure context and device selection initiated by the user, as described in [Chrome's WebUSB guide](https://developer.chrome.com/docs/capabilities/usb).
Operating-system USB access rules still apply; Windows requires an appropriate WinUSB driver, and Linux must permit USB access without a DVB driver claiming the interface.

## Static hosting

The generated `web/out` tree defaults to standalone through `/runtime/config.json`.
The normal native and relay UI routers override that manifest to select their server-backed transport.
To host the exported tree directly, serve it at the site root over HTTPS (or localhost), with these response headers:

```http
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

These headers enable the existing shared-memory audio pipeline; choosing Chrome alone does not add missing hosting headers.
`kanade ui --standalone` supplies them automatically.
Static hosting has no recording backend, and the export contains no synthetic receiver fallback.
The bundled driver's [Apache-2.0 notice](../../web/public/notices/webrtlsdr.txt) is also served at `/notices/webrtlsdr.txt`.
