# 0013: Synthetic propagation and an unimpaired evaluation reference

- Status: Accepted
- Recorded: 2026-12-14
- Supersession: None

## Context

The standalone NR evaluator generates reproducible noisy I/Q and listening WAV from known mono/stereo audio.
Noise-strength variation alone does not represent coherent delayed paths, diffraction loss, changing propagation delay or shadowing.
Evaluation requires an independent target so that quiet output or lost difference-channel content cannot conceal transmission errors.

## Decision

The evaluator provides independently enabled reflection, diffraction, scattering, refraction and shadowing comparison models before receiver-noise addition.
Models compose in a fixed order on shared complex I/Q for all supported modulations and output formats.
Their parameters describe local synthetic effects rather than geographic propagation prediction.
Seeded model streams are independent from each other and from noise generation; all-enabled and all-disabled selections use the same receiver implementation.

The clean target bypasses propagation and added noise.
Noise power remains tied to the unimpaired reference power, allowing a fade to lower received S/N without also lowering receiver noise.
Common headroom and quantization preserve the relationship between the reference and impaired paths.
The schema v2 manifest records resolved models and received RF-power windows; schema v1 inputs remain readable as propagation-disabled references.
[0014](0014-stereo-impairment-and-shared-cquam.md) extends these fields in schema v3 with stereo-component impairment.

## Alternatives

A geographic ray tracer requires transmitter/receiver geometry and environmental inputs beyond the evaluator's audio-based interface.
Applying effects to decoded PCM does not exercise the modulation-dependent receiver response.
Using a propagation-impaired clean target would exclude channel distortion and stereo loss from the primary error measurement.
Instantaneous signal normalization would remove the strength variation being evaluated.

## Consequences

Channel distortion, noise and processing errors contribute to the reported residual against the unimpaired receiver target.
Finite-path scattering and bounded smooth loss curves retain their stated approximations; they do not establish real-site conditions or exact fading distributions.
Stage coefficients and delay buffers are transient signal-processing state.
The archive metadata records the generation conditions.

## References

- [Evaluator behavior and parameter defaults](../guides/nr-evaluation.md)
- [ITU-R P.526-15](https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.526-15-201910-S!!PDF-E.pdf), single knife-edge loss approximation
- [Complex-gain fading channel representation](https://www.mathworks.com/help/comm/ug/fading-channels.html)
