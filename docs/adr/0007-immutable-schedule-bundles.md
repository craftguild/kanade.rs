# 0007: Immutable reception bundles with calendar-only schedule edits

- Status: Accepted
- Recorded: 2026-12-08

## Context

A reservation needs a stable station and encoding after it is saved.
Reservation validation and execution need the same recurrence and time-zone rules.

## Decision

New schedule captures the committed source/reception settings and chosen encoding as an independent bundle.
Persist its name, device, reception parameters and encoding as immutable values.
Allow edits only to calendar fields, guarded by an optimistic revision; enforce this boundary in both the service and persistence layer.
The edit form exposes calendar fields.
Different reception or encoding settings require a new schedule.
Active runs keep their own snapshots when a schedule is edited or deleted.

Use the recording owner's persisted IANA time zone and validated JSCalendar Event as the current recurrence source of truth for planning, execution, expiration and next-start projection.
Validate conflicts over the rolling horizon and recheck it as time advances.

## Alternatives

Following mutable listening preferences would make unattended recordings depend on unrelated later UI changes.
Maintaining separate recurrence interpretations for planning and execution would introduce another consistency boundary.

## Consequences

Schedule editing is narrower and predictable, at the cost of recreating a schedule when its station or encoding changes.
Rejected bundle/revision edits change neither saved configuration nor successful transition history.
Hiding an ended schedule is a list projection, not deletion of the schedule, history or recordings.

## References

- [Scheduling and ownership](../design/architecture.md#durable-recording-and-calendar-reservations)
- [Scheduling guide](../guides/recording.md)
- [Calendar expansion and reservation validation](../../crates/recording/src/calendar.rs)
- [Schedule persistence guards](../../crates/recording/src/store/schedules.rs)
