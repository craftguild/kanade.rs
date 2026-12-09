use crate::{CalendarSpec, Error, RecordRequest, Result, ScheduleInput};
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use jscalendar_kit::{
    DayOfWeek, Duration, Event, Frequency, JSCalendarObject, LocalDateTime, RecurrenceRange,
    RecurrenceRuleBuilder, TimeZoneId, expand_recurrence, validate_for_storage,
};
use serde_json::Value;

#[derive(Clone, Debug)]
pub struct Reservation {
    pub schedule: String,
    pub name: String,
    pub start: i64,
    pub end: i64,
    pub request: RecordRequest,
}
pub fn horizon(from: i64) -> i64 {
    from.saturating_add(732 * 24 * 60 * 60 * 1000)
}
fn bad(e: impl std::fmt::Display) -> Error {
    Error(e.to_string())
}
fn weekday(value: &str) -> Result<DayOfWeek> {
    serde_json::from_value(Value::String(value.into())).map_err(bad)
}
pub fn start_time(start: &str, zone: &str) -> Result<i64> {
    let local: DateTime = start.parse().map_err(bad)?;
    Ok(local
        .to_zoned(TimeZone::get(zone).map_err(bad)?)
        .map_err(bad)?
        .timestamp()
        .as_millisecond())
}
pub fn expiration(spec: &CalendarSpec, zone: &str) -> Result<Option<i64>> {
    if spec.frequency == "once" {
        return Ok(Some(
            start_time(&spec.start, zone)?
                .saturating_add(i64::from(spec.duration_minutes) * 60_000),
        ));
    }
    spec.until
        .as_ref()
        .map(|until| start_time(until, zone).map(|time| time.saturating_add(1000)))
        .transpose()
}
pub fn event(input: &ScheduleInput, zone: &str) -> Result<Value> {
    input.request.validate()?;
    if input
        .request_id
        .as_ref()
        .is_some_and(|id| uuid::Uuid::parse_str(id).is_err())
    {
        return Err(Error("A schedule request requires a UUID".into()));
    }
    if input.name.trim().is_empty() || input.name.chars().count() > 160 {
        return Err(Error("Enter a schedule name (up to 160 characters)".into()));
    }
    let spec = &input.calendar;
    if spec.duration_minutes == 0
        || spec.duration_minutes > 525_600
        || spec.interval == 0
        || spec.interval > 999
    {
        return Err(Error(
            "Invalid recording duration or recurrence interval".into(),
        ));
    }
    let mut e = Event::new(LocalDateTime::parse(&spec.start).map_err(bad)?);
    e.common.title = Some(input.name.trim().into());
    e.common.time_zone = Some(Some(TimeZoneId::parse(zone).map_err(bad)?));
    e.duration = Some(Duration::parse(format!("PT{}M", spec.duration_minutes)).map_err(bad)?);
    if spec.frequency != "once" {
        let frequency = match spec.frequency.as_str() {
            "daily" => Frequency::Daily,
            "weekly" => Frequency::Weekly,
            "monthly" => Frequency::Monthly,
            "yearly" => Frequency::Yearly,
            _ => return Err(Error("Unsupported recurrence".into())),
        };
        let mut rule = RecurrenceRuleBuilder::new(frequency).interval(spec.interval);
        if spec.weekdays.len() > 7 {
            return Err(Error("Invalid weekday selection".into()));
        }
        for day in &spec.weekdays {
            rule = if let Some(nth) = spec.nth {
                if ![-1, 1, 2, 3, 4, 5].contains(&nth)
                    || !matches!(frequency, Frequency::Monthly | Frequency::Yearly)
                {
                    return Err(Error("Invalid monthly weekday".into()));
                }
                rule.by_nth_day(weekday(day)?, nth)
            } else {
                rule.by_day(weekday(day)?)
            };
        }
        if let Some(day) = spec.month_day {
            if !(-31..=31).contains(&day) || day == 0 {
                return Err(Error("Invalid day of month".into()));
            }
            rule = rule.by_month_day(day);
        }
        if let Some(until) = &spec.until {
            let until = LocalDateTime::parse(until).map_err(bad)?;
            if until < e.start {
                return Err(Error("End date precedes the first recording".into()));
            }
            rule = rule.until(until);
        }
        e.common.recurrence_rules.push(rule.build().map_err(bad)?);
    }
    validate_for_storage(&JSCalendarObject::Event(e.clone())).map_err(bad)?;
    serde_json::to_value(e.as_validated().map_err(bad)?).map_err(bad)
}
pub fn occurrences(
    event: &Value,
    spec: &CalendarSpec,
    zone: &str,
    from: i64,
    to: i64,
) -> Result<Vec<(i64, i64)>> {
    let zone = TimeZone::get(zone).map_err(bad)?;
    let local = |ms| -> Result<LocalDateTime> {
        let time = Timestamp::from_millisecond(ms)
            .map_err(bad)?
            .to_zoned(zone.clone())
            .datetime();
        LocalDateTime::parse(time.to_string()).map_err(bad)
    };
    let object: Event = serde_json::from_value(event.clone()).map_err(bad)?;
    let duration = spec.duration_minutes as i64 * 60_000;
    let expanded = expand_recurrence(
        &[JSCalendarObject::Event(object)],
        &RecurrenceRange {
            from: local(from.saturating_sub(duration))?,
            to: local(to)?,
        },
        Default::default(),
    )
    .map_err(bad)?;
    let mut result = Vec::new();
    for value in expanded {
        if let JSCalendarObject::Event(e) = value {
            let local: DateTime = e.start.to_string().parse().map_err(bad)?;
            let start = local
                .to_zoned(zone.clone())
                .map_err(bad)?
                .timestamp()
                .as_millisecond();
            let end = start.saturating_add(duration);
            if start < to && end > from {
                result.push((start, end));
            }
        }
    }
    result.sort_unstable();
    result.dedup();
    Ok(result)
}
/// Each connected overlap component must use one RF configuration for its entire life.
pub fn validate_reservations(values: &[Reservation], rate: impl Fn(&str) -> u32) -> Result<()> {
    let mut devices = std::collections::BTreeMap::<&str, Vec<&Reservation>>::new();
    for value in values {
        devices
            .entry(&value.request.device_id)
            .or_default()
            .push(value);
    }
    for (device, mut entries) in devices {
        entries.sort_by_key(|v| v.start);
        let mut end = i64::MIN;
        let mut low = 0.;
        let mut high = 0.;
        let mut hardware = None;
        for r in entries {
            let (a, b) = r.request.edges();
            if r.start >= end {
                low = a;
                high = b;
                hardware = Some(&r.request.source);
            } else {
                low = low.min(a);
                high = high.max(b);
            }
            end = end.max(r.end);
            if high - low > rate(device) as f64 * 0.88 || hardware != Some(&r.request.source) {
                return Err(Error(format!(
                    "Schedule '{}' conflicts with another recording on this device near {}",
                    r.name,
                    chrono::DateTime::from_timestamp_millis(r.start)
                        .map(|v| v.to_rfc3339())
                        .unwrap_or_default()
                )));
            }
        }
    }
    Ok(())
}
pub fn component(values: &[Reservation], device: &str, start: i64, end: i64) -> Vec<Reservation> {
    let mut lo = start;
    let mut hi = end;
    loop {
        let old = (lo, hi);
        for r in values.iter().filter(|r| r.request.device_id == device) {
            if r.start < hi && r.end > lo {
                lo = lo.min(r.start);
                hi = hi.max(r.end);
            }
        }
        if old == (lo, hi) {
            break;
        }
    }
    values
        .iter()
        .filter(|r| r.request.device_id == device && r.start < hi && r.end > lo)
        .cloned()
        .collect()
}
