# 0017 Independent spectral estimation for C-QUAM difference audio

- Status: Accepted
- Recorded: 2026-12-17
- Supersession: Replaces the stereo gain composition of [0015](0015-main-audio-and-cquam-noise-reduction.md) and upstream C-QUAM gain calculation of [0016](0016-common-audio-main-noise-reduction.md). Extended for WFM stereo by [0018](0018-streaming-wfm-stereo-restoration.md).

## Context

C-QUAM provides a demodulated difference signal that can contain wanted audio independent of the sum.

## Decision

The receiver uses one standard WFM difference-band composition.
C-QUAM uses minimum statistics, SPP noise tracking and Log-MMSE gain with separate state for its demodulated difference audio.
It aligns the sum and stereo blend control to the difference-window delay before constructing the left and right channels.
Carrier qualification and receiver-local warmup control side attenuation.
The WFM quadrature detector supplies qualified noise observations.

## Alternatives

Using sum-channel power in the difference gain would couple the two audio programs.
Running stereo denoising after the output matrix would require recovering the original difference blend and its synchronization context.

## Consequences

C-QUAM needs only the difference signal's FFT for upstream attenuation.
Its spectral estimate follows the additive-noise model of the reused audio methods.
Carrier loss resets difference estimation, while the receiver keeps its common main-audio processing and transient NR diagnostics.

## References

- [NR pipeline contract](../design/nr-pipeline.md#c-quam-difference-processing)
- [Implemented methods](../ip/methods.md)
