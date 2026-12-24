# Verification

## Standard checks

Prepare the pinned toolchain and dependencies as described in [development](../guides/development.md), then run:

```sh
make check
make acceptance
```

`make check` builds current assets, verifies canonical Rust/TypeScript contract ownership and isolated reproduction, measures implementation size and runs Rust and TypeScript tests, formatting, linting and type checks.
`make acceptance` tests the embedded executable, the evaluator CLI and browser reception with synthetic I/Q in Chromium, Firefox and WebKit.

## Automated coverage

| Area | Checks |
| --- | --- |
| Receiver and transport | Actor state transitions, shared RF allocation, revisions, generation isolation, bounded delivery, acknowledgements, inventory subscriptions and error cleanup |
| DSP | Known I/Q programs, every demodulator, channel/sideband filtering, chunk continuity, stereo magnitude/phase, mono fallback and mode-independent observations |
| Noise reduction | Wanted-program retention, program-matched residual noise, quiet artifacts, independent stereo content and stopping/resumption behavior |
| Recording | Codec decoding, exact raw-I/Q bytes, metadata, segment rotation, finalized failure prefixes, schema upgrades, history, restart recovery and retryable deletion |
| Scheduling | Calendar/time-zone expansion, immutable bundles, overlap conflicts, priority, scheduled starts and expiration |
| Browser | Playback/recording independence, new failure alerts, persistence, layout, dropdown clipping/dismissal, generation resets and AudioWorklet consumption |
| Offline UI | Real cached Wasm/workers/fonts and isolation, validated runtime-config fallback, update failure recovery, multi-tab waiting, native hard reload and trusted mobile touch |
| Distribution | Offline help/version/notices/SBOM, embedded assets, source/relay roles and isolation headers |

Ordinary tests use deterministic synthetic I/Q and isolated temporary recording storage.
They do not need a USB receiver or saved broadcast capture.
The test-source feature is not a production receiver option.

## DSP comparisons

Synthetic I/Q tests measure wanted-signal retention and residual noise separately using known main and difference signals.

| Area | Checks |
| --- | --- |
| NR stages | Stage ordering, signal and noise power, geometry, reset and reference availability |
| Main audio | Tone retention, pause noise, Raw bypass, chunk continuity and estimator reset |
| WFM | Pilot phase, channel assignment, quadrature leakage, noise priors, difference-only correction and fixed restoration delay |
| C-QUAM | Separation, carrier detuning, identifier loss and recovery, Audio modes and independent difference attenuation |
| Evaluator | I/Q replay, listening WAV, reference alignment and measurements against unimpaired audio |

The [NR evaluator](../guides/nr-evaluation.md) reports signal retention and residual noise against a clean reference.
The [replay tools](../guides/development.md#signal-analysis-tools) decode recorded SigMF I/Q with NR on and off at the same gain.

## Physical acceptance

Physical tests require an explicit `KANADE_HARDWARE=1` opt-in and exclusive access to a compatible receiver.
They can tune the selected device and create their own recording outputs; remote tests use the explicitly selected upstream recording owner.
Follow the [physical test instructions](../guides/development.md#physical-acceptance) and stop unrelated receiver applications first.
Successful I/Q-to-PCM delivery establishes the processing path, not the intelligibility of a particular broadcast.
