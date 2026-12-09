# 0004: Buffer 200 ms of I/Q for continuity rather than minimum latency

- Status: Accepted
- Recorded: 2026-12-08

## Context

USB completion batches made downstream data arrival intermittent even when acquisition was continuous.
The discussion considered pooling several read batches, then replaced that driver-specific count with a duration because batch sizes vary.
The product explicitly accepts added software-radio latency to support continuous delivery and richer processing.

## Decision

Use a bounded, sample-duration pool with a 200 ms fill/restart target at the applied source rate.
Continue acquisition while buffering, then deliver small paced chunks rather than forwarding USB completions as bursts.
On underflow, pause downstream delivery and refill to the target instead of repeatedly emitting an empty or fragmented stream.
Native reception owns this pool before browser WebSocket delivery; browser-owned standalone applies the equivalent policy before Wasm.
Do not add another pacing pool in the relay.

Reset old samples on stop, failure or generation changes.
Report overflow drops/discontinuities and keep acquisition independent of a slow subscriber.
Treat pool state as transient protocol state with bounded memory and structured transitions, not durable business data.

## Alternatives

Forwarding each USB completion minimizes buffering delay but exposes its burst cadence downstream.
A fixed number of read blocks assumes a driver timing that kanade does not control.
Filling gaps with silence or synthetic I/Q would invent data rather than preserving the received stream.

## Consequences

Startup and underflow recovery intentionally wait for sample duration, with further USB/audio buffering latency still possible.
Pacing does not reduce the USB driver's own delay or guarantee that a stalled host recovers without drops.
Native recording taps before the browser pool, so its timing can differ from delayed listening; that offset is accepted rather than adding a recording alignment buffer.

## References

- [Delivery architecture and pool states](../design/architecture.md#iq-delivery-and-generation-isolation)
- [Native pool](../../crates/server/src/iq_pool.rs)
- [Standalone buffer](../../web/lib/usb/iq-buffer.ts)
- [Recording timing](../guides/recording.md)
