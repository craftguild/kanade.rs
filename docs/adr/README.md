# Architecture decision records

These records describe architectural decisions, their technical rationale and their consequences.
See the [architecture](../design/architecture.md) and [DSP design](../design/dsp.md) for current behavior.

## Records

| Record | Decision | Status |
| --- | --- | --- |
| [0001](0001-execution-modes-and-portable-dsp.md) | Explicit USB ownership modes and shared Rust DSP | Accepted |
| [0002](0002-schema-first-control-and-binary-iq.md) | Schema-first control contracts and a separate binary I/Q channel | Accepted |
| [0003](0003-shared-rf-window.md) | Share one physical RF window across independent listeners | Accepted. [0011](0011-aligned-fallback-capture-rate.md) supersedes the fallback rate. |
| [0004](0004-duration-based-iq-buffer.md) | Buffer 200 ms of I/Q for continuous delivery | Accepted |
| [0005](0005-generic-receiver-settings.md) | General receiver controls with explicit capability semantics | Accepted |
| [0006](0006-recording-owner-and-durable-state.md) | Server-owned recording, recording priority and durable state | Accepted |
| [0007](0007-immutable-schedule-bundles.md) | Immutable reception bundles with calendar-only schedule edits | Accepted |
| [0008](0008-nr-observations-and-audio-policy.md) | Evidence-driven NR independent of audio output policy | Accepted; NR composition superseded by 0012 |
| [0009](0009-untouched-iq-recording.md) | Preserve untouched source I/Q and replay metadata in SigMF | Accepted |
| [0010](0010-offline-ui-and-deferred-updates.md) | Cache the common UI and activate verified updates after open windows close | Accepted |
| [0011](0011-aligned-fallback-capture-rate.md) | Align the fallback capture rate with WFM decimation | Accepted |
| [0012](0012-research-selected-nr-pipeline.md) | NR stages and independent method crates | Accepted |
| [0013](0013-synthetic-propagation-and-unimpaired-reference.md) | Synthetic propagation and an unimpaired evaluation reference | Accepted |
| [0014](0014-stereo-impairment-and-shared-cquam.md) | Stereo component impairment and shared C-QUAM reception | Accepted; NR extended by 0015 |
| [0015](0015-main-audio-and-cquam-noise-reduction.md) | Main-audio NR and C-QUAM difference attenuation | Main-NR placement superseded by 0016 and stereo gain composition by 0017 |
| [0016](0016-common-audio-main-noise-reduction.md) | Common audio-rate main NR with aligned demodulator evidence | Accepted. Upstream C-QUAM gain calculation superseded by 0017. |
| [0017](0017-cquam-difference-spectral-estimation.md) | Independent spectral estimation for C-QUAM difference audio | Accepted. WFM stereo extended by [0018](0018-streaming-wfm-stereo-restoration.md). |
| [0018](0018-streaming-wfm-stereo-restoration.md) | Streaming WFM stereo restoration | Accepted |

## Maintenance

Record significant changes to ownership, interfaces, persistence or processing in a numbered ADR.
Include status, recording date, technical context, decision, alternatives, consequences and references.
Link superseding and superseded records in both directions.
