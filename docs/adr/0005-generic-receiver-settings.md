# 0005: General receiver controls with explicit capability semantics

- Status: Accepted
- Recorded: 2026-12-08

## Context

Receiver capabilities vary by backend, tuner and board.
The control surface needs to represent unsupported capabilities separately from those the source cannot report.

## Decision

Retain general reception controls such as gain/tuner AGC, PPM correction, RF offset, decimation and software I/Q processing.
Direct sampling, Bias T and RTL AGC require chip- or board-specific support and are outside the control API.

Represent reported capabilities as supported, unsupported or unknown.
Disable known unsupported settings; allow an unknown setting to be selected, with the possibility that a source ignores it.
Do not treat requested state as independent evidence that hardware applied a physical effect.
Disable shared RF mutations for non-controller sessions separately from capability reporting.

## Alternatives

Treating unknown as unsupported would hide potentially working controls.
Reporting unknown as supported would overstate the source capability.

## Consequences

RTL-SDR backends expose their supported features through the same capability contract.
Unknown requests can be ignored by the source.

## References

- [Source controls and capability behavior](../guides/listening.md#source)
- [GraphQL capability fields](../../crates/server/src/graphql_capabilities.rs)
- [Source controls](../../web/components/source-controls.tsx)
