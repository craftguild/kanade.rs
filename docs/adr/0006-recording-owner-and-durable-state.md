# 0006: Server-owned recording, recording priority and durable state

- Status: Accepted
- Recorded: 2026-12-08

## Context

Manual and scheduled recordings must belong to the USB/source owner, including when a remote UI is disconnected.
The recording requirement explicitly prioritizes saving the selected program over incompatible listening.
Files can rotate, fail during finalization or deletion, and outlive schedules and browser tabs, so transient receiver state is insufficient to describe their outcome.

## Decision

Run recording on `serve` for connected UIs, or in the `ui --loopback` process for local reception.
Require that owner to remain running and awake; standalone has no recording backend.
Allow listening and recording together, with independent stops and a recorder queue before browser pacing.
Lock RF for active recording reservations; suspend incompatible listeners with an observable reason instead of silently recording a different station.
Scheduled recording takes priority over an incompatible manual run at its published cutoff.

Persist schedules, runs, outputs and append-only transition history in SQLite through SeaORM.
Use frozen initial models in the first official named migration and new ordered migrations for later changes, with transactional application and a single-owner state-directory lock.
Use `~/.config/kanade.rs` for state and `~/kanade.rs` for recordings by default, with explicit owner-side global path overrides.

Model RecordingRun as a Header with zero or more Output Details.
Each Output has a stable identity, non-null Run ownership and unique per-Run part number; Preparing can have no files.
Runs move through Preparing, Recording, Finalizing and terminal outcomes; outputs independently move through Writing, Ready/Incomplete, Deleting and Deleted.
Commit current state and ordered transition history atomically, including transition/entity identities, previous/new state, UTC time and reason.
Rejected transitions and retried no-ops do not append successful history.
Use transactional states around filesystem publication/deletion so interrupted effects can be reconciled truthfully.

## Alternatives

Browser-owned recording would make schedules depend on tab lifetime and fail the remote-owner requirement.
Giving listeners priority could silently invalidate the purpose of an unattended recording.
A single file field per run would not represent rotation or independently incomplete segments.
Process logs alone would not provide durable outcomes or atomic lifecycle history.

## Consequences

USB loss, queue overflow and encoding/storage failures produce explicit incomplete/failed outcomes rather than successful recordings with hidden gaps.
Restart interrupts unfinished work instead of resuming an elapsed occurrence.
The reception Stop recording action selects this tab's manual runs; a global activity list exposes individual stops for other runs, including schedules.
These tab claims select UI targets and do not provide API authorization.
Receiver/pacing histories remain bounded and transient because they have session lifetime, while recording business history is durable.

## References

- [Recording architecture](../design/architecture.md#durable-recording-and-calendar-reservations)
- [Recording operations and recovery](../guides/recording.md)
- [Entities and ownership](../../crates/recording/src/entities/mod.rs)
- [Official migration registry](../../crates/recording/src/migrations/mod.rs)
