<h1 align="center">kanade.rs</h1>

<p align="center">
  <a href="https://github.com/Essk/ai-contribution-level">
    <img src="https://raw.githubusercontent.com/Essk/ai-contribution-level/main/badges/level-3.svg" alt="AI Contribution Level 3">
  </a>
</p>

kanade.rs is a browser-based software-defined radio receiver with Rust DSP.
Listen through a USB receiver, inspect its spectrum and waterfall, or record audio and raw I/Q with the native server.
Standalone Web SDR runs the same DSP in Wasm and connects to the receiver through WebUSB.

Native releases include macOS arm64 and Linux x86_64 executables with embedded assets, SBOMs and checksums.

![kanade.rs showing receiver controls, L/R levels, spectrum and waterfall.](docs/images/receiver.png)

Reception of a synthetic FM stereo signal.

## Quick start

Open [Web SDR](https://sdr.x-apps.io) in Chrome to try standalone reception without installing kanade.rs.
Connect a supported RTL2832U receiver and an antenna, close other applications using the receiver, then press Listen and choose it in Chrome's USB dialog.
Enter a locally receivable frequency in Hz and select the matching demodulation mode.
You should see the spectrum and waterfall update; adjust Volume to listen and press Stop to release USB.
See [standalone reception](docs/guides/standalone.md) for supported hardware and browser permissions.

For server-backed listening or recording, install the latest native release and start it:

```sh
curl -fsSL https://raw.githubusercontent.com/craftguild/kanade.rs/main/scripts/install.sh | sh
~/.local/bin/kanade ui --loopback
```

The installer selects the host's release and verifies its SHA-256 checksum before installing to `~/.local/bin`.
Add that directory to PATH to use `kanade` directly.
Use the installer's `--bindir PATH` option to choose another destination.
Open http://localhost:8080, select the USB receiver, enter a locally receivable frequency in Hz and press Listen.
Choose the matching demodulation mode; you should see the spectrum and waterfall update.
Adjust Volume to listen and press Stop to release the receiver.

## System requirements

- Standalone Web SDR: Chrome with secure-context WebUSB, USB access permission, and an RTL2832U with an R820T/R828D tuner exposed as USB ID `0bda:2832` or `0bda:2838`.
- Native application: macOS arm64 or Linux x86_64, with Chrome, Firefox or Safari where available, and an RTL2832U receiver supported by `rtlsdr-nusb`.
- An antenna appropriate for the selected band, with other applications releasing the USB interface.
- A backend-supported HF receiver or upconverter for medium wave and shortwave; standalone currently covers 28.8–1766 MHz.

The native executable embeds the UI, Workers, Wasm and SBOM, and runs without Node.js or Cargo.
The native bridge works with Safari and Firefox without WebUSB.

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
WFM and AM support Auto, Mono and Force Stereo for synchronized stereo signals, using pilot-tone FM and C-QUAM respectively.
WFM also supports 50/75 µs de-emphasis.
Preferences are saved locally; reloading does not start reception.
All UI modes support installation and offline assets after a complete first online download; verified updates activate after existing application windows close.
See [offline assets and updates](docs/guides/offline.md) for reception requirements and the PC hard-reload path.
Multiple server-backed listeners share one capture window and tune independently within its limits.
See [listening controls](docs/guides/listening.md) for gain, filtering, noise reduction and reception diagnostics.

Use Rec for WAV, FLAC, MP3 or raw I/Q recording, Schedules for recurring reservations, and Recordings for downloads and deletion.
I/Q captures store the acquired RF band and reception metadata in a SigMF archive.
Recording state defaults to `~/.config/kanade.rs`; recorded files default to `~/kanade.rs`.
Override these with `--config-dir PATH` and `--recordings-dir PATH` on the recording owner (`serve` or `ui --loopback`).
See [recording](docs/guides/recording.md) for calendar rules, priorities and recovery.

See the [documentation index](docs/README.md) for receiver and development guides.

## Noise reduction

![Receiver pipeline from I/Q to PCM, showing WFM stereo restoration, C-QUAM difference processing, shared main-audio NR and the Raw bypass.](docs/images/nr-pipeline.png)

All demodulators share main-audio noise reduction (NR) after filtering and resampling.
WFM stereo also processes the difference signal in the FM multiplex and restores it at the audio rate.
C-QUAM processes the difference signal before the stereo matrix.
Raw I/Q and NR Off bypass all NR stages.

[Editable Draw.io diagram](docs/images/nr-pipeline.drawio) · [Pipeline details](docs/design/nr-pipeline.md) · [Patent source](docs/ip/patents.md)

### Reference measurements

`kanade-nr-eval` compares NR on and off against a clean decode of the same synthetic stereo signal.
Higher SDR means lower error against the reference, including noise and distortion.
D/M is the ratio of the measured gains for the wanted difference and main signals.

| Synthetic input | Main SDR change | Difference SDR change | D/M change |
| --- | ---: | ---: | ---: |
| WFM, 25 dB RF S/N | +2.61 dB | +1.52 dB | −0.03 dB |
| WFM, 20 dB RF S/N with a Doppler-shifted echo | +1.55 dB | +1.19 dB | −0.32 dB |
| C-QUAM, 20 dB RF S/N | +2.24 dB | +1.72 dB | −0.04 dB |

Build the evaluator with `make build ARTIFACT=nr-eval`.
See the [reference signal and test conditions](docs/guides/nr-evaluation.md#reference-benchmark) to reproduce these cases.

## Known limitations

- Scanning, direct sampling controls, Bias T and RTL AGC are not implemented.
- Standalone has no manual/scheduled recording or shared native capture; its tuner range is 28.8–1766 MHz.
- Recording requires the owner to stay running and awake; indefinite reservations are checked on a rolling two-year window.
- Multiple server-backed UIs share one capture window and cannot receive arbitrarily separated stations at once.
- Signal readings are relative dBFS, not calibrated dBm; application counters cannot detect loss inside an RTL2832U.
- [Noise reduction](docs/design/dsp.md) can attenuate weak wanted audio.
- Transient receiver state and its bounded history are lost when the session ends.

## Community

See [Contributing](CONTRIBUTING.md) for build checks, useful bug-report details and contribution scope.

## License

First-party code is licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Dependencies retain their own licenses; the artifact SBOM records the selected native, Web and Wasm components.
IBM Plex Mono is distributed under the SIL Open Font License, included with the Web assets.
Web RTL-SDR uses Apache-2.0; its [notice and license](web/public/notices/webrtlsdr.txt) accompany the static assets.
MP3 encoding includes LGPL-3.0 components; see [component notices and rebuilding](docs/guides/third-party.md).
