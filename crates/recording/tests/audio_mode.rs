mod common;
use kanade_dsp::{AudioMode, Mode};
use kanade_recording::RecordRequest;

#[test]
fn recording_snapshots_preserve_each_audio_policy_into_native_dsp() {
    for mode in ["wfm", "am"] {
        for policy in [AudioMode::Auto, AudioMode::Mono, AudioMode::ForceStereo] {
            let mut request = common::schedule().request;
            request.tuning.audio_mode = policy;
            request.tuning.mode = mode.into();
            if mode == "am" {
                request.tuning.bandwidth = 9000;
            }
            let value = serde_json::to_value(&request).unwrap();
            let restored: RecordRequest = serde_json::from_value(value).unwrap();
            assert_eq!(restored, request);
            let config = restored
                .tuning
                .config(2_400_000, restored.tuning.frequency)
                .unwrap();
            assert_eq!(config.mode, if mode == "am" { Mode::Am } else { Mode::Wfm });
            assert_eq!(config.options.audio_mode, policy);
        }
    }
    let mut value = serde_json::to_value(common::request()).unwrap();
    value["tuning"]["audioMode"] = serde_json::json!("unknown");
    assert!(serde_json::from_value::<RecordRequest>(value).is_err());
}
