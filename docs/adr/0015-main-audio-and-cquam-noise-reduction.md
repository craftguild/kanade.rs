# 0015: Main-audio NR and C-QUAM difference attenuation

- Status: Partially superseded by [0016](0016-common-audio-main-noise-reduction.md) and [0017](0017-cquam-difference-spectral-estimation.md)
- Recorded: 2026-12-15
- Supersession: [0016](0016-common-audio-main-noise-reduction.md) supersedes main-NR placement. [0017](0017-cquam-difference-spectral-estimation.md) supersedes the stereo gain composition. Extends [0012](0012-research-selected-nr-pipeline.md) and [0014](0014-stereo-impairment-and-shared-cquam.md).

## Context

Continuous-noise suppression serves mono audio as well as stereo difference information.
WFM multiplex noise observations do not describe AM carrier-synchronous difference noise.
Audio selection and raw synchronization measurements have separate responsibilities.

## Decision

NR OFF bypasses attenuation and NR reconstruction delay.
NR ON enables main-program suppression for WFM, NFM, AM, DSB, USB, LSB and CW; Raw bypasses NR.
WFM retains its main-region estimator and selectable side composition.
NFM uses a minimum-statistics prior, SPP tracking and Log-MMSE gain.
Non-FM audio uses the same estimator/gain methods after demodulation, following the existing input impulse substitution.

C-QUAM shares one analysis clock for unblended M/D, separate noise estimates and aligned reconstruction before the stereo matrix.
Its difference gain uses subband powers estimated from the demodulated sum and difference audio.
Side application requires stereo output, synchronization and warmup; forced Mono retains observations without applying side attenuation.
Carrier loss resets side estimates and warmup while main processing continues.
Blend control is delayed with the reconstructed audio.

Attenuation parameters are validated and kept per receiver across configuration changes.
Receiver-local NR status retains the latest 128 transitions, including sequence, epoch, source sample position and previous/current decisions.
Construction records an initial state without a previous state, no-op decisions append nothing, and reconfiguration clears the diagnostic history.
Diagnostic history and filter recurrence are transient receiver state.

## Alternatives

Applying WFM quadrature observations to AM would confuse different modulation structures.
Processing M/D independently without aligned frame clocks would misalign stereo reconstruction and gain evidence.
Coupling main NR to stereo lock would change main-program processing when only the identifier is lost.
Process-global tuning would let separate receivers affect each other's output.

## Consequences

Non-FM NR adds one baseband analysis window of delay while enabled.
Main and difference estimates remain independent, and a smaller difference output alone does not establish better stereo preservation.
The receiver adapts Martin's minimum-statistics method with fixed smoothing, finite minima, bias and tonal protection.
Native and Wasm share the implementation.

## References

- [NR pipeline contract](../design/nr-pipeline.md)
- [Implemented methods](../ip/methods.md)
- [Verification](../design/verification.md)
