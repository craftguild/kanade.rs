# 0007: Immutable reception bundles with calendar-only schedule edits

- Status: Accepted
- Recorded: 2026-12-08

## Context

Creating a schedule from a station that already sounds correct avoids reconstructing a large set of source and demodulator parameters.
The discussion initially allowed editing the saved bundle, then explicitly removed that feature because the number of parameters made schedule management harder to use.
Later changes in the listening UI must not alter what an existing reservation records.
Reservation validation and actual execution also need one recurrence/time-zone interpretation.

## Decision

New schedule captures the committed source/reception settings and chosen encoding as an independent bundle.
Persist its name, device, reception parameters and encoding as immutable values.
Allow edits only to calendar fields, guarded by an optimistic revision; enforce this boundary in both the service and persistence layer.
Show a concise notice that the original reception parameters are used rather than exposing a bundle editor in the edit form.
Different reception/encoding settings require a new schedule.
Active runs keep their own snapshots when a schedule is edited or deleted.

Use the recording owner's persisted IANA time zone and validated JSCalendar Event as the current recurrence source of truth for planning, execution, expiration and next-start projection.
The initial discussion suggested a hidden cron expression; the implemented calendar contract does not maintain a cron conversion or a second schedule representation.
Validate conflicts over the rolling horizon and recheck it as time advances, rather than claiming validation of every future occurrence of an indefinite rule.

## Alternatives

Following mutable listening preferences would make unattended recordings depend on unrelated later UI changes.
Editing every reception parameter inside a schedule recreates the usability problem that led to removing bundle editing.
Maintaining separate recurrence interpretations for planning and execution would introduce another consistency boundary.

## Consequences

Schedule editing is narrower and predictable, at the cost of recreating a schedule when its station or encoding changes.
Rejected bundle/revision edits change neither saved configuration nor successful transition history.
Hiding an ended schedule is a list projection, not deletion of the schedule, history or recordings.
The record preserves the existing calendar contract; it introduces no persistence or format change.

## References

- [Scheduling and ownership](../design/architecture.md#durable-recording-and-calendar-reservations)
- [Scheduling guide](../guides/recording.md)
- [Calendar expansion and reservation validation](../../crates/recording/src/calendar.rs)
- [Schedule persistence guards](../../crates/recording/src/store/schedules.rs)
