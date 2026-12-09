//! Typed GraphQL inputs enter the same strict recording domain validation.
use crate::{domain::Error, graphql::Types};
use serde_json::json;

fn optional<T>(value: chigiri::Input<T>) -> Option<T> {
    match value {
        chigiri::Input::Value(value) => Some(value),
        _ => None,
    }
}

pub fn request(
    value: generated::RecordingRequestInput<Types>,
) -> Result<kanade_recording::RecordRequest, Error> {
    let t = value.tuning;
    let e = value.encoding;
    // Deserialization retains checked unsigned/f32 conversions and the shared
    // AudioMode parser; the format is already the bound domain enum, not a string.
    serde_json::from_value(json!({
        "deviceId":value.device_id,"deviceName":value.device_name,
        "source":{"gainDb":optional(value.source.gain_db),"ppm":value.source.ppm},
        "encoding":{"format":e.format,"bitrateMode":e.bitrate_mode,"bitrate":e.bitrate,"quality":e.quality,"compression":e.compression},
        "tuning":{"frequency":t.frequency,"mode":t.mode,"bandwidth":t.bandwidth,"emphasis":t.emphasis,
            "squelch":t.squelch,"squelchMode":t.squelch_mode,"audioMode":t.audio_mode,
            "noiseReduction":t.noise_reduction,"highPass":t.high_pass,"lowPass":t.low_pass,
            "decimation":t.decimation,"iqCorrection":t.iq_correction,"invertIq":t.invert_iq}
    })).map_err(crate::recordings::error)
}

pub fn schedule(
    value: generated::RecordingScheduleInput<Types>,
) -> Result<kanade_recording::ScheduleInput, Error> {
    let request = request(value.request)?;
    let c = value.calendar;
    serde_json::from_value(json!({
        "requestId":optional(value.request_id),"name":value.name,"revision":optional(value.revision),"request":request,
        "calendar":{"start":c.start,"frequency":c.frequency,"interval":c.interval,"weekdays":c.weekdays,
            "monthDay":optional(c.month_day),"nth":optional(c.nth),"until":optional(c.until),"durationMinutes":c.duration_minutes}
    })).map_err(crate::recordings::error)
}
