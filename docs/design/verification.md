# Verification

This document describes repeatable checks and the limits of their evidence.
The current behavior is defined in [architecture](architecture.md), [DSP design](dsp.md) and the [user guides](../README.md).
Test counts, artifact hashes, local captures and experiment results belong in task records rather than this source document.

## Standard checks

Prepare the pinned toolchain and dependencies as described in [development](../guides/development.md), then run:

```sh
make check
make acceptance
```

`make check` builds current assets, verifies canonical Rust/TypeScript contract ownership and isolated reproduction, measures implementation size and runs Rust and TypeScript tests, formatting, linting and type checks.
`make acceptance` exercises the actual embedded executable and the synthetic browser path in Chromium, Firefox and WebKit.
A skipped physical or browser-specific case is not a qualification pass.
Inspect the command output for the selected host and build rather than relying on a historical result.

## Coverage and evidence boundaries

| Area | Portable checks | Separate qualification |
| --- | --- | --- |
| Receiver and transport | Actor state transitions, shared RF allocation, revisions, generation isolation, bounded delivery, acknowledgements, inventory subscriptions and error cleanup | Actual USB permissions, exclusive access, unplug/replug and receiver-dependent controls |
| DSP | Known I/Q programs, every demodulator, channel/sideband filtering, chunk continuity, stereo magnitude/phase, mono fallback and mode-independent observations | Intelligibility, naturalness and stereo image on real broadcasts |
| Noise reduction | Wanted-program retention, program-matched residual noise, quiet artifacts, independent stereo content and stopping/resumption behavior | Matched listening under varying interference, program material and RF quality |
| Recording | Codec decoding, exact raw-I/Q bytes, metadata, segment rotation, finalized failure prefixes, schema upgrades, history, restart recovery and retryable deletion | Disk capacity, operating-system sleep and device reliability during long unattended runs |
| Scheduling | Calendar/time-zone expansion, immutable bundles, overlap conflicts, priority, future starts and expiration | Actual device availability at execution time |
| Browser | Playback/recording independence, persistence, layout, dropdown clipping/dismissal, generation resets and AudioWorklet consumption | Foreground browser cadence, audio device latency and human listening |
| Offline UI | Real cached Wasm/workers/fonts and isolation, validated runtime-config fallback, update failure recovery, multi-tab waiting, native hard reload and trusted mobile touch | Installed Android PWA USB reception, OS storage eviction and accessibility overrides |
| Distribution | Offline help/version/notices/SBOM, embedded assets, source/relay roles and isolation headers | Each native host, browser and physical receiver combination |

Ordinary tests use deterministic synthetic I/Q and isolated temporary recording storage.
They do not need a USB receiver or saved broadcast capture.
The test-source feature is not a production receiver option.

## DSP comparisons

Use generated known-program inputs to separate useful-signal attenuation from actual noise reduction.
Match program level and processing delay when measuring residual noise; lower total RMS alone does not demonstrate improvement.
Stereo side energy can be noise, so include independent, delayed and side-only programs with coherent magnitude/phase references.
Keep the mono-program noise floor, quiet-artifact and post-program-tail checks when modifying stereo protection.

Recorded SigMF captures support repeatable NR-off/on replay without reacquiring USB.
Keep the original data and receiver parameters fixed, align processing delay and avoid normalizing variants separately.
Use the [analysis examples](../guides/development.md#signal-analysis-tools) for quiet/program candidates and stereo measurements.
Human comparisons should include quiet passages, sharp transients, strong/weak content, high-frequency detail and stereo imaging.
Do not generalize a preference for one clip into a guarantee for all reception conditions.

## Physical acceptance

Physical tests require an explicit `KANADE_HARDWARE=1` opt-in and exclusive access to a compatible receiver.
They can tune the selected device and create their own recording outputs; remote tests use the explicitly selected upstream recording owner.
Follow the [physical test instructions](../guides/development.md#physical-acceptance) and stop unrelated receiver applications first.
Successful I/Q-to-PCM delivery establishes the processing path, not the intelligibility of a particular broadcast.

## Remaining qualification

- USB hotplug: stop reception, remove/reinsert the receiver, then verify inventory updates, selection, restart and release without a manual refresh.
- Foreground rendering: measure spectrum, waterfall, levels and animation callbacks separately from audio continuity and I/Q drops. Headless WebKit does not establish the 60 fps foreground target.
- Real-broadcast NR: assess hiss, impulsive crackle, weak treble, short reverberation artifacts and stereo spread with matched inputs and level-aware comparisons. No estimator can guarantee reconstruction of missing program detail.
- HF and receiver variants: qualify the actual HF-capable hardware, antennas and frequency path. VHF-capable RTL2832U/R820T reception does not establish Blog V4, medium-wave or shortwave support.
- Linux: run build, standard checks, executable acceptance and opt-in physical tests on a native x86_64 host with appropriate USB permissions. Container/emulation results do not establish host USB operation, and complete Linux physical qualification is not claimed.
- Long recording runs: verify available disk space, process uptime and system power behavior on the deployment host. A short codec test does not establish unattended recording reliability.
- Mobile PWA: on a physical Android device, install while online, close every app window, disable internet access and verify offline opening, USB permission/reception, scrolling and updates after reconnecting. Desktop touch emulation does not establish Android USB or installed-app lifecycle behavior.
