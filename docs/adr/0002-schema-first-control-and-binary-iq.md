# 0002: Schema-first control contracts and a separate binary I/Q channel

- Status: Accepted
- Recorded: 2026-12-08

## Context

Devices, receiver status and recording activity need live updates without refresh controls.
Controls also cross Rust and TypeScript boundaries, including closed values such as recording format.
The format discussion initially considered deriving GraphQL from a Rust enum; the adopted Chigiri integration instead treats GraphQL SDL as the source contract.
High-rate raw samples have different delivery and backpressure needs from control/status objects.

## Decision

Define controls, subscriptions, typed recording inputs and `RecordingFormat` in canonical GraphQL SDL.
Generate Rust contracts with the pinned Chigiri producer and TypeScript types/recording SDK with GraphQL Tools and GraphQL Code Generator.
Bind the Rust business enum exhaustively at the server boundary, keeping the recording domain independent of generated transport types.
Retain generator ownership checks and isolated reproduction instead of hand-editing output.

Use GraphQL for controls and bounded status only.
Carry unsigned eight-bit I/Q on a separate versioned binary WebSocket with generation identifiers, processing acknowledgements and bounded queues.
Use the local SDL for generation; a running recording owner and runtime schema introspection are not prerequisites.

## Alternatives

Rust-first schema generation does not match this Chigiri contract direction.
Handwritten TypeScript unions or opaque JSON-string inputs leave format/configuration errors outside the shared type boundary.
Putting the sample stream into control objects would couple sample framing and pressure handling to the management channel.

## Consequences

Schema, domain bindings and generated consumers must change together.
Invalid enum tokens can be rejected before creating recording effects.
Control subscriptions remain useful without an active sample stream.
The separate data channel requires explicit framing and generation-isolation checks, and the relay must preserve those semantics.

## References

- [Canonical SDL](../../graphql/schema.graphql)
- [Chigiri configuration](../../chigiri.toml)
- [Generated-contract workflow](../guides/development.md#generated-contracts)
- [Binary protocol](../../crates/protocol/src/lib.rs)
