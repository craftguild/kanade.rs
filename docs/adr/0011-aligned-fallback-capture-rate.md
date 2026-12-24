# 0011: Align the fallback capture rate with WFM decimation

- Status: Accepted
- Recorded: 2026-12-09
- Supersedes: Only the fallback-rate choice in [0003](0003-shared-rf-window.md)

## Context

WFM stereo and its noise observations require a channel rate of at least 256 kS/s.
The receiver decimates by powers of two, so the capture rate determines the smallest available WFM processing rate.

## Decision

Use 2.048 MS/s when a source does not report a maximum capture rate, including the current WebUSB adapter.
Use 2048 kHz as the corresponding default display span.
Use 75% of the maximum when the source reports one.
The automatic WFM channel rate is the lowest power-of-two decimation result at or above 256 kS/s.

| Reported maximum | Selection rule | Capture rate | Automatic WFM channel rate |
| --- | --- | --- | --- |
| 3.2 MS/s | 75% of the reported maximum | 2.4 MS/s | 300 kS/s |
| 2.4 MS/s | 75% of the reported maximum | 1.8 MS/s | 450 kS/s |
| Unknown | Fixed fallback | 2.048 MS/s | 256 kS/s |

The audio output rate and display span are independent of USB capture-rate selection.

## Alternatives

At 2.00 MS/s, power-of-two decimation produces an automatic WFM channel rate of 500 kS/s.
Lowering the processing floor below 256 kS/s would change the analysis bandwidth available to the decoder.

## Consequences

The fallback runs WFM at 256 kS/s.
Continuity also depends on USB throughput, audio scheduling and rendering load.

## References

- [Shared receiver architecture](../design/architecture.md#shared-receiver-ownership)
- [DSP rate selection](../../crates/dsp/src/lib.rs)
- [Source rate selection](../../crates/server/src/channel.rs)
- [Standalone reception](../guides/standalone.md)
