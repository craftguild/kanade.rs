# 0014: Stereo component impairment and shared C-QUAM reception

- Status: Accepted
- Recorded: 2026-12-14
- Supersession: Extended by [0015](0015-main-audio-and-cquam-noise-reduction.md)

## Context

The evaluator retains known stereo references while generating impaired receiver input.
Post-decoding crossfeed cannot exercise the pilot tracking, sideband observations or I/Q-based processing used by a receiver.
AM stereophonic reception uses a different modulation and identifier from the WFM multiplex.

## Decision

The evaluator applies independent seeded amplitude schedules to difference information and the stereo identifier before modulation.
WFM retains its main multiplex component and phase convention; C-QUAM retains its compatible sum envelope.
Propagation effects and receiver noise follow modulation.
The original audio and clean reference bypass stereo impairment, propagation and receiver noise.
The schema v3 manifest and report retain the actual control points, algorithm, seed and time origin; schema v1/v2 data without component impairment remains readable.
The AM generator creates C-QUAM with explicit stereo selection.
Automatic AM channel selection produces mono.

One portable Rust C-QUAM receiver serves evaluator auditions, browser Wasm and native recording.
It recovers the carrier, corrects the quadrature difference component and detects the 25 Hz identifier independently of audio selection.
Auto requires qualified identifier and carrier lock; Force Stereo bypasses identifier detection while retaining carrier synchronization; Mono retains raw observations while emitting the envelope-derived sum channel.
Browser controls and recording snapshots include Audio mode for AM and WFM.
AM observations are separate from the 19 kHz FM phase and FM quadrature-noise fields.

## Alternatives

Post-decoding stereo blend attenuates residual difference noise together with music and cannot represent weakened transmitted stereo information.
A shared gain curve cannot independently test pilot loss and difference attenuation.
Independent browser and native decoders would duplicate synchronization policy and prevent one implementation from serving both paths.
Applying impairment to the clean reference would remove stereo loss from the measured error.

## Consequences

The controlled component model does not establish a physical propagation law.
Difference attenuation alone leaves subsequently added receiver noise, and pilot loss can additionally change the receiver's Auto output.
Carrier filters, identifier qualification and blend state reset on receiver reconfiguration or generation changes.
The nominal C-QUAM identifier follows the 5% level in BTS-1-1; tracking coefficients, thresholds and smoothing are local adaptations.

## References

- [ITU-R BS.450-4](https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.450-4-201910-I!!PDF-E.pdf), pilot-tone WFM stereo
- [ISED BTS-1-1](https://ised-isde.canada.ca/site/spectrum-management-telecommunications/en/official-publications/standards/broadcasting-equipment-standards/broadcasting-specifications-and-standards-bts-bs/bts-1-1-am-broadcasting-stereophonic-operation), sections 3.4 and 3.7
- [DSP behavior](../design/dsp.md)
- [Evaluator options and metadata](../guides/nr-evaluation.md)
