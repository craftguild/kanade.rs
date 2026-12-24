# Development

## Canonical build

The repository follows CraftGuild standards 0.1.0 through the fixed [engine reference](../../standards/engine.json).
Run `make prime PRIME_ARGS="--topic development"` for the pinned build instructions.

After installing the [build requirements](../../README.md#build-requirements):

```sh
make setup
make deps
make build
```

`make setup` acquires the fixed engine.
`make deps` explicitly fills Cargo/npm caches and generates the TypeScript recording contract from the canonical SDL.
`make build` prepares Wasm, exports the static Web application and embeds both in the native executable.
The native target defaults to the host; Wasm explicitly targets `wasm32-unknown-unknown`.
A global target override is not a supported cross-build shortcut.

For an isolated Linux x86_64 build, install Docker with Linux/amd64 support and run:

```sh
python3 tools/linux-build.py
```

The helper copies public source files into a disposable container, prepares dependencies, builds and runs Rust/binary acceptance, then copies the executable and its BOM/receipt to `target/x86_64-unknown-linux-gnu/release`.
Named Docker volumes retain downloads/compiler outputs, and the container is removed afterward.
This does not qualify host USB access or physical reception.

## Focused checks

```sh
cargo test --locked --release -p kanade-dsp -p kanade-protocol
cargo test --locked -p kanade-server --features test-source --test streaming
cargo test --locked -p kanade-recording
cargo test --locked -p kanade-server --features test-source --test recordings
npm --prefix web test
npm --prefix web run typecheck
npm --prefix web run lint
```

At integration, run `make check` and `make acceptance`.
Install browser engines explicitly with `cd web && npx playwright install chromium firefox webkit` before browser acceptance.
Linux CI supplies a PulseAudio null sink so AudioWorklet playback has an output destination.
Run `make acceptance ACCEPTANCE_ARGS='--gate binary'` for executable-only acceptance.
Run `npm --prefix web run test:e2e -- --reporter=line` to stream browser test progress.
[Verification](../design/verification.md) describes test inputs, assertions and execution requirements.

## Generated contracts

[graphql/schema.graphql](../../graphql/schema.graphql) is the canonical wire contract.
Chigiri's producer, generated runtime and consumer must match the revision in [chigiri.toml](../../chigiri.toml).
For a contract change, acquire that exact producer, edit the SDL and regenerate:

```sh
make tools
make contracts
npm --prefix web run codegen:check
```

Rust output lives in `generated/radio` and remains committed, generator-owned source.
GraphQL Tools and GraphQL Code Generator derive the TypeScript types, enum constants and recording SDK into the ignored `web/generated/recording` directory from the same SDL and [operation catalog](../../web/graphql/recordings.graphql).
`make deps` creates this TypeScript output for a fresh checkout without downloading the Chigiri CLI.
Both outputs have source-bound ownership and isolated reproduction in `make check`; never edit them manually.
Rust's `RecordingFormat` domain enum binds exhaustively to the generated wire enum through `SchemaTypes`.
Recording/schedule mutations use typed input objects and canonical enum tokens; runtime schema introspection remains disabled.

## Browser fixture

The `browser_fixture` Rust example requires the `test-source` feature and exposes an explicitly named deterministic synthetic I/Q device.
It serves current `web/out` assets and exercises production GraphQL, binary WebSocket, Wasm and AudioWorklet interfaces.
It is absent from the production source choices.
Its recording storage is isolated and removed when the fixture exits.
The npm preparation step builds the optimized fixture before Playwright starts it.

```sh
npm --prefix web run test:e2e
KANADE_TEST_REMOTE=1 npm --prefix web run test:e2e -- --project=chromium shared.spec.ts preferences.spec.ts reception.spec.ts
```

`KANADE_TEST_REMOTE=1` starts a separate synthetic source and exercises the production relay.
Ordinary tests do not claim a physical USB receiver.

## Physical acceptance

Close competing SDR applications, connect a compatible RTL-SDR and use the prepared executable.
These commands explicitly opt into device access:

```sh
cd web
KANADE_HARDWARE=1 npm run test:e2e -- tests/browser/hardware.spec.ts
KANADE_HARDWARE=1 npm run test:e2e -- --project=chromium tests/browser/recording-hardware.spec.ts
```

The tests select an available receiver, tune FM and airband, verify PCM consumption while muted, and check stop/release and shared-source behavior.
The recording case writes WAV/FLAC/MP3 without Listen and removes its own outputs.
Local physical tests use isolated temporary storage.
To test the remote path, start `kanade serve --port 8890`, then set `KANADE_UPSTREAM=127.0.0.1:8890` on the same commands.
Remote recording tests write to that explicitly selected owner's storage.

The native `probe` example briefly claims the first RTL-SDR when explicitly run and releases it on exit.
Automated delivery/codec checks do not establish a broadcast's intelligibility, antenna suitability or every receiver's RF capabilities.

## Signal analysis tools

Record I/Q (RAW) from the UI and download the `.sigmf` archive.
The replay example applies saved reception settings through current DSP without opening USB:

```sh
cargo run --locked --release -p kanade-recording --example iq_replay -- captures/reference.sigmf captures/replay
```

Use a new output directory.
The result contains 48 kHz stereo `nr-off.wav` and `nr-on.wav` at unchanged gain.
NR delay is retained; align it before comparing the same interval.
The example supports kanade archives with `cu8` data and `kanade.json` metadata.

Additional native examples provide diagnostics:

| Example | Purpose |
| --- | --- |
| `fm_noise_analysis` in `kanade-recording` | Extract matched low-program-energy candidates and report RMS/spectral diagnostics |
| `fm_stereo_analysis` in `kanade-recording` | Compare matched active-program intervals, L/R correlation and mid/side energy |
| `fm_stereo_retention` in `kanade-recording` | Audit known independent/delayed/side-only synthetic programs without USB |

Quiet/program selection is heuristic; music and speech can contaminate noise measurements.
Side energy can itself be noise, so combine waveform-reference regressions with listening.

## Release packaging

The `kanade` release group owns the workspace and embedded frontend versions.
`make installer` generates `scripts/install.sh`; `make installer INSTALLER_ARGS=--check` verifies its canonical bytes.
The native CI matrix builds and accepts the actual macOS arm64/Linux x86_64 outputs before `make package PACKAGE_ARGS='--group kanade --output target/release-assets'` emits binaries, SBOMs and checksums.
Packaging uses clean matching release-build receipts rather than rebuilding or relabeling older outputs.

Run `make release RELEASE_ARGS=--json` to preview a version update and `make release` to prepare the version files, release notes and receipt locally.
Signing, exact-revision CI, tagging and GitHub publication follow the [fixed CraftGuild release contract](https://github.com/craftguild/standards.rs/blob/be63eefb44a850a01f4cc065c66fff2fe558ee18/docs/guides/releases.md).
Release preparation does not itself commit, tag, push, publish or install.
Use the workflow's `installer_version` dispatch input to exercise a published stable version in temporary destinations on both native hosts without rebuilding.
