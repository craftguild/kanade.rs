#[path = "support/audio.rs"]
mod support;

use kanade_nr_eval::{
    config::GenerateOptions,
    generate::{
        Progress, generate, generate_wav, generate_wav_with_progress, generate_with_progress,
    },
};

#[test]
fn phase_and_frame_events_track_rendered_work_without_changing_output() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.wav");
    support::wav(&input, &support::source(0.06));
    let options = GenerateOptions {
        duration_seconds: 0.06,
        padding_seconds: 0.02,
        iq_rate: 1_024_000,
        ..GenerateOptions::default()
    };
    for extension in ["wav", "sigmf"] {
        let silent = dir.path().join(format!("silent.{extension}"));
        let observed = dir.path().join(format!("observed.{extension}"));
        let mut events = Vec::new();
        if extension == "wav" {
            generate_wav(&input, &silent, &options).unwrap();
            generate_wav_with_progress(&input, &observed, &options, |event| events.push(event))
                .unwrap();
        } else {
            generate(&input, &silent, &options).unwrap();
            generate_with_progress(&input, &observed, &options, |event| events.push(event))
                .unwrap();
        }
        assert_eq!(
            std::fs::read(&silent).unwrap(),
            std::fs::read(&observed).unwrap()
        );
        assert_eq!(&events[..2], &[Progress::Decoding, Progress::Preparing]);
        assert_eq!(events.last(), Some(&Progress::Writing));
        let mut completed_frames = Vec::new();
        for event in &events[2..events.len() - 1] {
            let Progress::Rendering { completed, total } = event else {
                panic!("unexpected phase inside rendering: {event:?}");
            };
            assert_eq!(*total, 102_400);
            assert!(completed <= total);
            completed_frames.push(*completed);
        }
        assert_eq!(completed_frames.first(), Some(&0));
        assert_eq!(completed_frames.last(), Some(&102_400));
        assert!(completed_frames.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(completed_frames.len() < 10, "updates must be chunked");
    }
}

#[test]
fn failed_input_does_not_report_rendering_or_writing() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.wav");
    for extension in ["wav", "sigmf"] {
        let output = dir.path().join(format!("output.{extension}"));
        let mut events = Vec::new();
        let mut report = |event| events.push(event);
        let result = if extension == "wav" {
            generate_wav_with_progress(&missing, &output, &GenerateOptions::default(), &mut report)
                .map(|_| ())
        } else {
            generate_with_progress(&missing, &output, &GenerateOptions::default(), &mut report)
                .map(|_| ())
        };
        assert!(result.is_err());
        assert_eq!(events, [Progress::Decoding]);
        assert!(!output.exists());
    }
}
