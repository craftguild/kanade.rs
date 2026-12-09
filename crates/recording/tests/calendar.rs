mod common;
use kanade_recording::calendar::*;
fn ms(value: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(value)
        .unwrap()
        .timestamp_millis()
}
#[test]
fn list_expiration_uses_duration_and_inclusive_end_in_the_owner_timezone() {
    let mut spec = common::schedule().calendar;
    spec.frequency = "once".into();
    assert_eq!(
        expiration(&spec, "Asia/Tokyo").unwrap(),
        Some(ms("2027-01-01T01:00:00Z"))
    );
    spec.frequency = "daily".into();
    spec.until = Some("2027-03-14T23:59:59".into());
    assert_eq!(
        expiration(&spec, "America/New_York").unwrap(),
        Some(ms("2027-03-15T04:00:00Z"))
    );
    spec.until = None;
    spec.frequency = "yearly".into();
    spec.interval = 999;
    assert_eq!(expiration(&spec, "UTC").unwrap(), None);
}
#[test]
fn weekly_and_nth_weekday_events_expand_through_the_adopted_library() {
    let mut input = common::schedule();
    let definition = event(&input, "Asia/Tokyo").unwrap();
    assert_eq!(definition["@type"], "Event");
    assert_eq!(definition["timeZone"], "Asia/Tokyo");
    let values = occurrences(
        &definition,
        &input.calendar,
        "Asia/Tokyo",
        ms("2027-01-01T00:00:00Z"),
        ms("2027-02-01T00:00:00Z"),
    )
    .unwrap();
    assert_eq!(values.len(), 5);
    assert_eq!(
        values[0],
        (ms("2027-01-01T00:00:00Z"), ms("2027-01-01T01:00:00Z"))
    );
    input.calendar.frequency = "monthly".into();
    input.calendar.nth = Some(2);
    input.calendar.weekdays = vec!["mo".into()];
    let definition = event(&input, "UTC").unwrap();
    let values = occurrences(
        &definition,
        &input.calendar,
        "UTC",
        ms("2027-01-02T00:00:00Z"),
        ms("2027-04-01T00:00:00Z"),
    )
    .unwrap();
    assert_eq!(
        values.iter().map(|v| v.0).collect::<Vec<_>>(),
        vec![
            ms("2027-01-11T09:00:00Z"),
            ms("2027-02-08T09:00:00Z"),
            ms("2027-03-08T09:00:00Z")
        ]
    );
}
#[test]
fn month_end_omits_invalid_days_and_dst_keeps_local_start_time() {
    let mut input = common::schedule();
    input.calendar.start = "2028-01-31T09:00:00".into();
    input.calendar.frequency = "monthly".into();
    input.calendar.weekdays.clear();
    input.calendar.month_day = Some(31);
    let definition = event(&input, "UTC").unwrap();
    let values = occurrences(
        &definition,
        &input.calendar,
        "UTC",
        ms("2028-01-01T00:00:00Z"),
        ms("2028-04-01T00:00:00Z"),
    )
    .unwrap();
    assert_eq!(values.len(), 2);
    input.calendar.start = "2027-03-13T09:00:00".into();
    input.calendar.frequency = "daily".into();
    input.calendar.month_day = None;
    let definition = event(&input, "America/New_York").unwrap();
    let values = occurrences(
        &definition,
        &input.calendar,
        "America/New_York",
        ms("2027-03-13T00:00:00Z"),
        ms("2027-03-16T00:00:00Z"),
    )
    .unwrap();
    assert_eq!(values[1].0 - values[0].0, 23 * 3_600_000);
}
fn reservation(start: i64, end: i64, frequency: u32) -> Reservation {
    let mut request = common::request();
    request.tuning.frequency = frequency;
    Reservation {
        schedule: format!("{start}"),
        name: format!("Radio {frequency}"),
        start,
        end,
        request,
    }
}
#[test]
fn overlap_components_lock_rf_across_chains_and_allow_other_devices_and_disjoint_times() {
    let a = reservation(0, 10, 80_000_000);
    let b = reservation(5, 15, 81_500_000);
    let c = reservation(10, 20, 83_000_000);
    assert!(validate_reservations(&[a.clone(), b.clone()], |_| 2_400_000).is_ok());
    assert!(validate_reservations(&[a.clone(), b.clone(), c.clone()], |_| 2_400_000).is_err());
    assert_eq!(
        component(&[a.clone(), b, c.clone()], "test-iq", 0, 10).len(),
        3
    );
    assert!(validate_reservations(&[a.clone(), c.clone()], |_| 2_400_000).is_ok());
    let mut other = c;
    other.start = 1;
    other.request.device_id = "second-device".into();
    assert!(validate_reservations(&[a.clone(), other], |_| 2_400_000).is_ok());
    let mut changed = a.clone();
    changed.start = 1;
    changed.request.source.ppm = 1;
    assert!(validate_reservations(&[a, changed], |_| 2_400_000).is_err());
}
#[test]
fn channel_bandwidth_is_included_at_capture_edges() {
    let a = reservation(0, 10, 80_000_000);
    let mut b = reservation(0, 10, 81_962_000);
    assert!(validate_reservations(&[a.clone(), b.clone()], |_| 2_400_000).is_ok());
    b.request.tuning.frequency += 1;
    assert!(validate_reservations(&[a, b], |_| 2_400_000).is_err());
}
