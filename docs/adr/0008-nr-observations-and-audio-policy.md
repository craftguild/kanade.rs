# 0008: Evidence-driven NR independent of audio output policy

- Status: Accepted
- Recorded: 2026-12-08

## Context

Listening comparisons showed that lower noise alone could come with lost stereo width, muffled program detail or artificial metallic/reverberant sound.
Protecting stereo content only through its relationship to the center program was insufficient for independent left/right information.
Mono output also does not mean that raw pilot or sideband observations should be discarded.
The requested direction was to combine published methods with receiver-specific evidence and the established naturalness constraints, rather than copy another receiver's implementation.

## Decision

Keep one mode-dispatched NR boundary in the portable Rust DSP.
Pass pre-reduction power and optional, domain-qualified pilot/sideband evidence independently of output selection.
Unavailable observations are distinct from measured low confidence; use available evidence without inventing missing measurements or applying FM assumptions to other modes.

WFM combines its out-of-band references with a long-window mono estimator and pilot-aligned stereo protection.
Gerkmann–Hendriks noise tracking, Ephraim–Malah reconstruction and Zelinski/Wiener cross-spectral principles supply method foundations, with kanade-specific bounds, smoothing and program protection.
Keep the source citations and adaptation descriptions beside the implementation and in DSP design.
NFM retains its discriminator estimator; other supported modes retain input impulse blanking rather than claiming the same continuous-noise model works everywhere.

Separate WFM Audio mode from demodulation and observation collection.
Mono suppresses difference output, Auto adjusts its gain with source confidence, and Force Stereo requests full separation only while source and decoder pilot synchronization are valid.
Both stereo policies fall back without synchronization; there is no unsynchronized free-running stereo mode.
NR must not manufacture source lock, and selecting Mono must not turn off useful analysis evidence.

## Alternatives

Stronger suppression that hides wanted content does not meet the listening goal.
Sum-correlated protection alone cannot cover all independent stereo content.
Stopping analysis for Mono discards evidence that can improve denoising.
Treating a fixed nominal stereo carrier as synchronized would overstate what an absent/unusable pilot establishes.

## Consequences

Residual noise is an accepted tradeoff when stronger processing damages naturalness or wanted detail.
Output choice and available evidence are related but separate responsibilities, with aligned delays and bounded transient filter memory.
Use known-program retention/phase/artifact checks and matched listening; a lower RMS or larger side energy alone does not establish better audio.
Algorithm parameters and individual trial results remain outside this ADR; changing the processing strategy requires a new decision record.

## References

- [Methods, original sources and local adaptations](../design/dsp.md)
- [Audio policy and observations](../design/dsp.md#audio-policy-and-available-observations)
- [Output decoder](../../crates/dsp/src/audio.rs)
- [Typed observation context](../../crates/dsp/src/observations.rs)
- [Comparison principles](../design/verification.md#dsp-comparisons)
