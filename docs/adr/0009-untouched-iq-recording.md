# 0009: Preserve untouched source I/Q and replay metadata in SigMF

- Status: Accepted
- Recorded: 2026-12-08

## Context

An interesting live passage should be capturable immediately for later NR work.
Audio-only recordings have already lost RF, demodulation and reduction choices, so they cannot reproduce every subsequent DSP comparison from the same input.
The RAW demodulator is an I/Q audio monitor and is not equivalent to preserving the source samples.
A useful capture must retain enough context to replay the chosen reception setup without knowing an internal filename or keeping a browser session alive.

## Decision

Offer I/Q (RAW) alongside WAV, FLAC and MP3 in the existing server-owned recording workflow.
Record the full acquired source band as unchanged interleaved unsigned eight-bit I,Q pairs before software correction/inversion, filtering, decimation, demodulation, NR or browser pacing.
Preserve actual applied RF rate/center, sample counts/part offsets and the frozen reception bundle.
This is the finite source capture, not all frequencies the tuner can tune across.

Publish each output as an uncompressed SigMF archive containing the raw dataset, SigMF metadata and kanade-specific replay context.
Reuse recording priority, bounded queues, segment rotation, durable output states, downloads and deletion.
Give each output an immutable sample rate so duration means PCM frames or complex I/Q samples at the correct rate.
Finalize archive structure/metadata before publication; report changed capture configuration or overflow as failure while retaining any valid finalized prefix.

## Alternatives

PCM alone is convenient to hear but cannot rerun RF/DSP decisions.
Bare raw bytes omit the context needed to interpret sample rate, center and settings.
Separate unbundled sidecars can become detached when a capture is downloaded or moved.
Recording processed or paced samples would no longer preserve the agreed raw-input boundary.

## Consequences

Captures are larger than audio and need bounded streaming/rotation rather than whole-file buffering.
An offline replay helper can generate NR-off/on audio from identical input without reclaiming USB.
Host receipt time is only an estimate; metadata does not invent a hardware timestamp or prove the absence of undetectable device-side loss.
Raw capture does not alter the accepted NR algorithm or make standalone recording available.

## References

- [Recording format and replay guide](../guides/recording.md)
- [Archive writer](../../crates/recording/src/codec/iq.rs)
- [Capture boundary](../../crates/recording/src/capture.rs)
- [Offline replay example](../../crates/recording/examples/iq_replay.rs)
- [Shared capture constraints](0003-shared-rf-window.md)
