# Architecture decision records

ADRs preserve the background, rationale and consequences of significant accepted design decisions.
The [architecture](../design/architecture.md), [DSP design](../design/dsp.md) and guides describe current behavior; these records explain why it has that shape.

## Records

| Record | Decision | Status |
| --- | --- | --- |
| [0001](0001-execution-modes-and-portable-dsp.md) | Explicit USB ownership modes and shared Rust DSP | Accepted |
| [0002](0002-schema-first-control-and-binary-iq.md) | Schema-first control contracts and a separate binary I/Q channel | Accepted |
| [0003](0003-shared-rf-window.md) | Share one physical RF window across independent listeners | Accepted |
| [0004](0004-duration-based-iq-buffer.md) | Buffer 200 ms of I/Q for continuity rather than minimum latency | Accepted |
| [0005](0005-generic-receiver-settings.md) | General receiver controls with explicit capability semantics | Accepted |
| [0006](0006-recording-owner-and-durable-state.md) | Server-owned recording, recording priority and durable state | Accepted |
| [0007](0007-immutable-schedule-bundles.md) | Immutable reception bundles with calendar-only schedule edits | Accepted |
| [0008](0008-nr-observations-and-audio-policy.md) | Evidence-driven NR independent of audio output policy | Accepted |
| [0009](0009-untouched-iq-recording.md) | Preserve untouched source I/Q and replay metadata in SigMF | Accepted |
| [0010](0010-offline-ui-and-deferred-updates.md) | Cache the common UI and activate verified updates after open windows close | Accepted |

These initial records were reconstructed from earlier product discussions and design documents.
Their Recorded date is the date the ADR was written, not an invented date of the original conversation or implementation.
Accepted records describe the current decision; alternatives explain its tradeoffs without claiming that every option was implemented or benchmarked.

## Maintenance

Add an ADR when a decision materially affects ownership, contracts, persistence, processing strategy or operational tradeoffs and its reasoning would otherwise be lost.
Use the next stable four-digit number and include Status, Recorded, Context, Decision, Alternatives, Consequences and References.
Keep each record focused on one coherent decision.
Do not create an ADR for every UI adjustment, bug fix, experiment or parameter trial.

When a decision changes, add a new record and mark the earlier one Superseded with links in both directions; retain numbers and historical rationale.
Correct factual errors explicitly rather than rewriting an earlier decision as though it had always been different.
Keep raw conversations, trial sequences, local captures, measured snapshots and execution logs in private Beads history.
ADRs must remain understandable from public references without private task IDs, machine paths or unpublished evidence.
