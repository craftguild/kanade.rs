<h1 align="center">kanade.rs</h1>

<p align="center">
  <a href="https://github.com/Essk/ai-contribution-level">
    <img src="https://raw.githubusercontent.com/Essk/ai-contribution-level/main/badges/level-3.svg" alt="AI Contribution Level 3">
  </a>
</p>

kanade.rs is an SDR receiver with a browser interface, Rust/Wasm signal processing and a single native executable.
Listen through a USB receiver, inspect its spectrum and waterfall, or record audio and raw I/Q with the native server.
Standalone Web SDR connects Chrome directly to your USB receiver and runs signal processing in Rust/Wasm.

Native releases include macOS arm64 and Linux x86_64 executables with embedded assets, SBOMs and checksums.

![kanade.rs showing receiver controls, L/R levels, spectrum and waterfall.](docs/images/receiver.png)

The interface receiving a synthetic FM stereo test signal; this is a presentation example, not a live broadcast.

## Quick start

Open [Web SDR](https://web-sdr.x-apps.io) in Chrome to try standalone reception without installing kanade.rs.
Connect a supported RTL2832U receiver and an antenna, close other applications using the receiver, then press Listen and choose it in Chrome's USB dialog.
Enter a locally receivable frequency in Hz and select the matching demodulation mode.
You should see the spectrum and waterfall update; adjust Volume to listen and press Stop to release USB.
This uses your own USB receiver; the site does not supply a remote receiver or simulated signal.
Standalone has no recording or scheduling; see [standalone reception](docs/guides/standalone.md) for supported hardware and browser permissions.

For server-backed listening or recording, install the latest native release and start it:

```sh
curl -fsSL https://raw.githubusercontent.com/craftguild/kanade.rs/main/scripts/install.sh | sh
~/.local/bin/kanade ui --loopback
```

The installer selects the host's release and verifies its SHA-256 checksum before installing to `~/.local/bin`.
Add that directory to PATH to use `kanade` directly, or pass `--bindir /absolute/path` to the downloaded installer for another destination.
Open http://localhost:8080, select the USB receiver, enter a locally receivable frequency in Hz and press Listen.
Choose the matching demodulation mode; you should see the spectrum and waterfall update.
Adjust Volume to listen and press Stop to release the receiver.
Volume starts at 65%.
The executable embeds the UI, Workers, Wasm and SBOM; Node.js, Cargo and the source checkout are not needed at runtime.

## System requirements

- Standalone Web SDR: Chrome with secure-context WebUSB, USB access permission, and an RTL2832U with an R820T/R828D tuner exposed as USB ID `0bda:2832` or `0bda:2838`.
- Native application: macOS arm64 or Linux x86_64, with Chrome, Firefox or Safari where available, and an RTL2832U receiver supported by `rtlsdr-nusb`.
- An antenna appropriate for the selected band, with other applications releasing the USB interface.
- A backend-supported HF receiver or upconverter for medium wave and shortwave; standalone currently covers 28.8–1766 MHz.

The native bridge works with Safari and Firefox without WebUSB.
See [qualification limits](docs/design/verification.md#remaining-qualification) before relying on a receiver or host combination.

## Build requirements

- Rust/Cargo 1.95.0 and the `wasm32-unknown-unknown` target.
- Node.js 24 or newer, npm, Make, Python 3 and a C compiler for the bundled MP3 encoder.
- `wasm-bindgen-cli` 0.2.126.
- For `make check`, tokei 15.0.0 with JSON serialization support.
- Network access during explicit dependency preparation; ordinary Rust builds use locked offline inputs.

```sh
rustup target add wasm32-unknown-unknown --toolchain 1.95.0
cargo install wasm-bindgen-cli --version 0.2.126 --locked
make setup
make deps
make build
make check
```

The repository uses CraftGuild standards 0.1.0 through the fixed engine in [standards/engine.json](standards/engine.json).
See [development](docs/guides/development.md) for contract generation, focused checks and artifact acceptance.
After a source build, run `./target/aarch64-apple-darwin/release/kanade` on macOS arm64 or `./target/x86_64-unknown-linux-gnu/release/kanade` on Linux x86_64.

## Usage

```sh
kanade ui --loopback --port 8080
kanade ui --standalone --port 8080
kanade serve --bind 0.0.0.0 --port 8081
kanade ui --connect 192.168.1.10:8081 --port 8080
kanade --help
kanade --version
kanade sbom > kanade.cdx.json
kanade licenses
```

Choose exactly one of `--loopback`, `--connect` or `--standalone` for `ui`.
`serve` provides native controls and I/Q without Web assets; `ui --connect` relays both to that source.
Network transport has no authentication or encryption; use a trusted network or protected tunnel.
`ui --standalone` only serves static assets and isolation headers; Chrome owns USB.

Enter a frequency in integer Hz, adjust individual digits, use the ±100 kHz buttons or click the spectrum to tune.
Choose NFM, WFM, AM, DSB, USB, LSB, CW or raw I/Q monitoring independently of frequency.
WFM supports Auto, Mono and synchronized Force Stereo output with 50/75 µs de-emphasis.
Preferences are saved locally; reloading does not start reception.
All UI modes support installation and offline assets after a complete first online download; verified updates activate after existing application windows close.
See [offline assets and updates](docs/guides/offline.md) for reception requirements and the PC hard-reload path.
Multiple server-backed listeners share one capture window and tune independently within its limits.
See [listening controls](docs/guides/listening.md) for gain, filtering, noise reduction and reception diagnostics.

Use Rec for WAV, FLAC, MP3 or raw I/Q recording, Schedules for recurring reservations, and Recordings for downloads and deletion.
I/Q captures retain the full receiver band and reception metadata in a SigMF archive for later DSP comparisons.
Recording state defaults to `~/.config/kanade.rs`; recorded files default to `~/kanade.rs`.
Override these with `--config-dir PATH` and `--recordings-dir PATH` on the recording owner (`serve` or `ui --loopback`).
See [recording](docs/guides/recording.md) for calendar rules, priorities and recovery.

The [documentation index](docs/README.md) links the guides, design decisions and repeatable verification procedures.
The [GraphQL schema](graphql/schema.graphql), [architecture](docs/design/architecture.md) and [DSP methods and sources](docs/design/dsp.md) describe the control, binary I/Q and signal-processing contracts.

## Known limitations

- Scanning, direct sampling controls, Bias T and RTL AGC are not implemented.
- Standalone has no manual/scheduled recording, shared native capture or HF qualification.
- Recording requires the owner to stay running and awake; indefinite reservations are checked on a rolling two-year window.
- Multiple server-backed UIs share one capture window and cannot receive arbitrarily separated stations at once.
- Signal readings are relative dBFS, not calibrated dBm; application counters cannot detect loss inside an RTL2832U.
- Noise reduction can attenuate weak detail; live listening quality, physical hotplug, Blog V4/HF and complete Linux acceptance remain subject to [qualification](docs/design/verification.md#remaining-qualification).
- Transient receiver state and its bounded history are lost when the session ends.

## Community

See [Contributing](CONTRIBUTING.md) for build checks, useful bug-report details and contribution scope.

## Security

A private vulnerability-reporting channel has not been configured.

## License

First-party code is licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Dependencies retain their own licenses; the artifact SBOM records the selected native, Web and Wasm components.
IBM Plex Mono is distributed under the SIL Open Font License, included with the Web assets.
Web RTL-SDR uses Apache-2.0; its [notice and license](web/public/notices/webrtlsdr.txt) accompany the static assets.
MP3 encoding includes LGPL-3.0 components; see [component notices and rebuilding](docs/guides/third-party.md).
