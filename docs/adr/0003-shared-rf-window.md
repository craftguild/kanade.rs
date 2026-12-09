# 0003: Share one physical RF window across independent listeners

- Status: Accepted
- Recorded: 2026-12-08

## Context

The remote-source discussion clarified that a USB receiver captures a finite band around a tuned RF center, rather than every supported station simultaneously.
Separate UIs should be able to listen independently when their channels fit inside that band.
Allowing every UI to retune shared hardware arbitrarily would change the samples delivered to its peers.
Source sample-rate limits differ and are not always available.

## Decision

Give one device actor exclusive USB ownership and share its capture across registered channels.
Each listener declares its frequency and channel bandwidth.
Recalculate a feasible RF center across all reservations, including explicit center requests, without evicting an existing compatible listener for a new incompatible selection.
Publish per-session tuning limits and membership/RF changes through subscriptions; reject out-of-range requests while preserving accepted reception.

Select 75% of a known backend maximum, with 2.00 MS/s as the explicit fallback when it is unknown.
Keep headroom at capture edges and account for the full channel bandwidth in allocation.
A backend-reported maximum is not represented as an individual-device measurement.

The first attached session controls shared gain, PPM and explicit RF settings, with deterministic transfer when it leaves.
Demodulation and software audio settings remain local to each listener.

## Alternatives

Exclusive single-UI reception is simpler but prevents the requested shared listening.
Always following the latest selected station would disrupt existing subscribers.
Requesting an arbitrarily wide capture or assuming a maximum exists cannot remove hardware limits.

## Consequences

One listener can tune across device coverage; multiple listeners are constrained by their common capture window.
Centering is exact for an unconstrained single channel and nearest-feasible when peers constrain it.
A known maximum's 75% is a capacity policy, not a guarantee that every USB host sustains that rate.
Recording adds a stronger RF reservation policy in [0006](0006-recording-owner-and-durable-state.md).

## References

- [Shared receiver architecture](../design/architecture.md#shared-receiver-ownership)
- [Channel allocation](../../crates/server/src/channel.rs)
- [Source capabilities](../../crates/server/src/source.rs)
- [Listening guide](../guides/listening.md)
