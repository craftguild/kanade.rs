# 0005: General receiver controls with explicit capability semantics

- Status: Accepted
- Recorded: 2026-12-08

## Context

The initial control list used SDR++ as a reference, but the product goal is adjustable radio reception rather than copying that application's menus.
The discussion first removed many controls, then distinguished generally useful SDR controls from features requiring a particular chip or board circuit.
A public UI should not imply that every backend supports every setting, or confuse an unknown capability with a confirmed lack of support.

## Decision

Retain general reception controls such as gain/tuner AGC, PPM correction, RF offset, decimation and software I/Q processing.
Omit direct sampling, Bias T and RTL AGC from the current UI/control API because they require chip- or board-specific support under the agreed scope.
Do not leave those omitted features as apparently usable universal controls.

Represent reported capabilities as supported, unsupported or unknown.
Disable known unsupported settings; allow an unknown setting to be selected, with the possibility that a source ignores it.
Do not treat requested state as independent evidence that hardware applied a physical effect.
Disable shared RF mutations for non-controller sessions separately from capability reporting.

## Alternatives

Copying every reference-application option would expose features outside this product's receiver abstraction.
Removing all advanced controls would discard useful adjustments for weak or difficult reception.
Treating unknown as unsupported would hide potentially working controls; treating it as confirmed support would overstate the source contract.

## Consequences

The interface can remain general while the currently implemented USB backends still target RTL-SDR receivers.
Capability policy is not a claim that unrelated receiver families already have drivers.
Board-specific features would require a future explicit scope/contract decision rather than reappearing as cosmetic switches.

## References

- [Source controls and capability behavior](../guides/listening.md#source)
- [GraphQL capability fields](../../crates/server/src/graphql_capabilities.rs)
- [Source controls](../../web/components/source-controls.tsx)
