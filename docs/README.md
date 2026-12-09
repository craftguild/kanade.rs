# Documentation

Start with the [project README](../README.md) to try Web SDR or build the native receiver.

## Guides

| Guide | Contents |
| --- | --- |
| [Standalone reception](guides/standalone.md) | Hosted Web SDR, WebUSB permissions and static hosting |
| [Offline assets and updates](guides/offline.md) | Installable UI, cached assets, deferred updates and hard reload |
| [Listening controls](guides/listening.md) | Tuning, demodulation, source controls and diagnostics |
| [Recording](guides/recording.md) | Audio/I/Q capture, schedules, storage and recovery |
| [Development](guides/development.md) | Pinned builds, generated contracts and test/analysis commands |
| [Component notices and rebuilding](guides/third-party.md) | MP3 components, corresponding sources and rebuild instructions |

## Design and verification

| Document | Contents |
| --- | --- |
| [Architecture](design/architecture.md) | Process ownership, receiver lifecycle, I/Q boundaries and durable recording |
| [DSP methods and references](design/dsp.md) | Signal-processing methods, sources, adaptations and limits |
| [Verification](design/verification.md) | Repeatable checks and physical/platform qualification boundaries |
| [Architecture decisions](adr/README.md) | Significant decisions with their background, alternatives and consequences |

## Maintenance

Public documentation describes current behavior in English.
Keep operational instructions in `guides/` and implementation contracts/methods in `design/`.
Preserve the rationale for significant decisions in numbered `adr/` records, retaining status and supersession links when a decision changes.
Update this index and relative links when documents move.
Keep raw conversations, dated test runs, local capture paths, listening trials and experiment sequences in private task history.
An ADR may summarize a relevant earlier approach and why it was rejected without copying the underlying private logs or measurements.
Retain original method citations and identify implementation-specific adaptations; citations do not replace dependency license notices.

CraftGuild standards 0.1.0 is fixed by [standards/engine.json](../standards/engine.json) and configured in [craftguild.toml](../craftguild.toml).
Run `make prime` for the matching standards documentation and `make check` for repository checks.
