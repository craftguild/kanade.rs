# 0018 Streaming WFM stereo restoration

- Status: Accepted
- Recorded: 2026-12-22
- Supersession: Extends the WFM stereo composition in [0017](0017-cquam-difference-spectral-estimation.md).

## Context

In weak WFM reception, the 38 kHz difference region carries more discriminator noise than the main program.
Fast gain movements can expose this noise as a varying texture during music.
High-frequency stereo content can also become indistinct when attenuation follows the same profile across the whole difference channel.

## Decision

Use the existing short-window MPX difference output for synchronized stereo with little excess quadrature noise.
Hand over gradually to an audio-rate difference path when the pilot-normalized quadrature noise rises.
Use a broad attenuation profile, slow band levels from 300 Hz to 3.2 kHz, and bounded subtraction of high-band noise correlated with the quadrature waveform.
Retain treble from the same input by relaxing main attenuation around 12–15 kHz and preserving coherent high-band difference content around 8–15 kHz.
Keep raw observations, Auto blend, Mono and Force Stereo under the existing decoder policy.

## Alternatives

A time-varying per-bin model across the entire difference channel reacts to more detail but varies the noise floor when evidence follows the program.
A fixed high-cut reduces broad hiss but removes upper-band stereo content even when the source supports it.
Offline processing can use future I/Q and an independent demodulation pass. The receiver needs bounded causal processing at its selected sample rate.

## Consequences

The restoration adds one audio window of latency to WFM stereo NR. At 48 kHz the window is 2048 samples.
The sum and difference are delayed together with output evidence and squelch decisions.
Quadrature subtraction is limited to correlated noise and may leave broadband hiss.
The implementation shares the same Rust path in Wasm playback and native recording.

## References

- [WFM stereo processing](../design/dsp.md#wfm-stereo-processing)
- [NR pipeline contract](../design/nr-pipeline.md#wfm-stereo-restoration)
