# 0001: Explicit USB ownership modes and shared Rust DSP

- Status: Accepted
- Recorded: 2026-12-08

## Context

Standalone reception requires browser-owned WebUSB access.
Shared remote reception and unattended recording require a native USB owner with a process lifetime independent of browser tabs.

## Decision

Keep one portable Rust DSP implementation for browser Wasm and native recording.
Use Next.js static assets, Tailwind and browser audio/visualization, embedded with Wasm in a single native executable.
USB register access and byte acquisition belong to the selected source; JavaScript does not become a second demodulator.

Require an explicit `ui --standalone`, `ui --loopback` or `ui --connect HOST:PORT` choice.
Standalone leaves USB ownership in the browser and the native process only serves assets and isolation headers.
Loopback combines native reception and UI hosting; connect relays to a native owner; `serve` exposes that owner without UI assets.
Do not silently fall back between browser and native acquisition.

## Alternatives

A static-server-only executable satisfies direct WebUSB reception but cannot provide browser-independent recording or a shared remote receiver.
Native acquisition alone would require a running native process for every receiver.
Separate JavaScript and Rust DSP implementations would create different audio behavior and duplicate algorithm maintenance.

## Consequences

Playback and recording can share DSP methods while differing in source ownership and lifetime.
Standalone is capability-gated WebUSB reception and has no server recording or scheduling.
Native modes support browsers without WebUSB, but their owner must remain running for recording.
Explicit roles make USB claims, storage ownership and failure cleanup predictable.

## References

- [Process roles and standalone architecture](../design/architecture.md#process-roles)
- [Standalone guide](../guides/standalone.md)
- [Portable DSP](../../crates/dsp/src/lib.rs)
- [CLI role selection](../../crates/cli/src/args.rs)
