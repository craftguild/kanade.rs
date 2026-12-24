# 0016: Common audio-rate main NR with aligned demodulator evidence

- Status: Accepted. [0017](0017-cquam-difference-spectral-estimation.md) supersedes the upstream C-QUAM gain calculation.
- Recorded: 2026-12-17
- Supersession: Supersedes main-NR placement in [0015](0015-main-audio-and-cquam-noise-reduction.md) and extends [0012](0012-research-selected-nr-pipeline.md).
- Extension: [0018](0018-streaming-wfm-stereo-restoration.md) adds WFM stereo restoration before main NR.

## Context

Main audio exists across demodulation modes, while demodulator-specific noise measurements use different sample clocks and power conventions.
Applying main NR at the audio rate gives every demodulator the same analysis geometry and filtering order.
Stereo synchronization and difference attenuation have independent responsibilities.

## Decision

WFM, NFM, AM, DSB, USB, LSB and CW use one main-audio NR stage after audio filtering, de-emphasis and resampling, before AGC, squelch and clipping.
It processes the sum component and delays the difference component equally before the output matrix.
Raw and NR OFF bypass the stage.
The minimum-statistics, SPP and Log-MMSE stages use the smallest power-of-two window of at least 16 ms, with 75% overlap and 100 ms of unity-gain warmup.

WFM supplies MPX-domain noise observations to the shared audio stage and attenuates its difference band before stereo decoding.
C-QUAM applies difference attenuation before the stereo matrix, with unity gain and matching delay for the sum.
See [0017](0017-cquam-difference-spectral-estimation.md) for the C-QUAM difference estimator.

Typed audio context carries source epoch, positions, rates and delay with qualified observations.
Noise periodograms are converted to one-sided PSD and through the actual audio filters and the phase-averaged linear resampler response before use in an audio FFT.
Unavailable or incompatible evidence falls back to audio estimation.
Bounded histories retain no borrowed I/Q beyond its call and reject observations from another epoch or future source time.
Difference samples, mute decisions and context follow the main reconstruction delay.

The bounded receiver-local NR transition history resets on reconfiguration.

## Alternatives

A PCM-only estimator would discard qualified demodulator evidence.
Retaining main attenuation both before and after resampling would suppress the same program twice.
Feeding the final protected gain back into DD history would change the estimator independently of its processing location.

## Consequences

Main NR has the same audio-rate geometry across demodulators and adds one analysis window of latency.
Upstream WFM and C-QUAM reconstruction delays also contribute to the total.
The resampling PSD response uses a finite mean over 1024 interpolation phases.
Source evidence and output audio have separately identified clocks rather than interchangeable sample counts.
Native and Wasm share the implementation.

## References

- [NR pipeline contract](../design/nr-pipeline.md)
- [DSP methods and sources](../design/dsp.md)
- [Verification](../design/verification.md)
