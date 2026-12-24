# 0012: NR stages and independent method crates

- Status: Accepted
- Recorded: 2026-12-10
- Partially supersedes: [0008](0008-nr-observations-and-audio-policy.md), NR implementation and composition

## Context

Noise estimation, stereo protection and reconstruction consume different signal domains and timing metadata.
The receiver needs to compose them independently of USB and presentation services.

## Decision

The NR paths use a domain-qualified frame contract and validated ordered stages.
Frames retain immutable source I/Q, active signal data, observations and explicit sample/rate/epoch information.
Each stage declares its required and produced data, including invalidations, and operates on the preceding stage's result.
Method implementations reside in independent Rust workspace crates.
The quadrature detector's crate name, `us6738610b1`, is the lowercase source-publication identifier.

The quadrature noise detector supplies an additional WFM observation with lock and leakage checks.
The noise model uses 60–74 kHz and qualified supplementary sideband observations.
Separate main-program and higher-multiplex reconstructions keep the main estimator independent of stereo lock.
Audio mode, source-lock validation and shared native/Wasm ownership follow [0008](0008-nr-observations-and-audio-policy.md).

## Alternatives

A PCM-only interface cannot carry the FM multiplex or original RF evidence.
Remodulation adds another transform between analysis and reconstruction.

## Consequences

Methods can be tested and extracted independently, while connection validation and time-domain metadata remain shared contracts.
Different analysis geometries require explicit delay alignment and observation qualification.
Filter recurrence is bounded, receiver-local state and resets on reconfiguration or discontinuity.
Known-program tests cover signal retention, residual noise, stereo content, artifacts and reset behavior.

## References

- [NR pipeline contract](../design/nr-pipeline.md)
- [NR method sources](../ip/README.md)
- [Implemented methods](../ip/methods.md)
- [Implemented patent source](../ip/patents.md)
- [Verification](../design/verification.md)
