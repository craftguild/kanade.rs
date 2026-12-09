use kanade_recording::*;
pub fn request() -> RecordRequest {
    RecordRequest {
        device_id: "test-iq".into(),
        device_name: "Synthetic RF".into(),
        tuning: Tuning {
            frequency: 80_000_000,
            mode: "wfm".into(),
            bandwidth: 150_000,
            emphasis: 50,
            squelch: -80.,
            squelch_mode: "off".into(),
            audio_mode: kanade_dsp::AudioMode::Auto,
            noise_reduction: false,
            high_pass: 0.,
            low_pass: 0.,
            decimation: 0,
            iq_correction: true,
            invert_iq: false,
        },
        source: Hardware {
            gain_db: None,
            ppm: 0,
        },
        encoding: Encoding::default(),
    }
}
pub fn schedule() -> ScheduleInput {
    ScheduleInput {
        request_id: None,
        name: "Morning radio".into(),
        request: request(),
        revision: None,
        calendar: CalendarSpec {
            start: "2027-01-01T09:00:00".into(),
            frequency: "weekly".into(),
            interval: 1,
            weekdays: vec!["fr".into()],
            month_day: None,
            nth: None,
            until: None,
            duration_minutes: 60,
        },
    }
}
