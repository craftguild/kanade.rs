#![cfg(feature = "cli")]
#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{archive::EvaluationArchive, audio::read_audio};
use std::process::Command;
fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_kanade-nr-eval"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn stereo_cli_renders_wfm_and_cquam_in_both_formats() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.flac");
    support::flac(&source, &support::source(0.08));
    for mode in ["wfm", "am"] {
        let mut baseline = None;
        for format in ["sigmf", "wav"] {
            let output = dir.path().join(format!("{mode}.{format}"));
            let result = run(&[
                "generate",
                "--input",
                source.to_str().unwrap(),
                "--output",
                output.to_str().unwrap(),
                "--mode",
                mode,
                "--channels",
                "stereo",
                "--format",
                format,
                "--duration",
                "0.08",
                "--padding",
                "0.1",
                "--iq-rate",
                "1024000",
                "--stereo-side-gain-range",
                "0.2:0.8",
                "--stereo-pilot-gain",
                "0.5",
                "--stereo-variation",
                "step",
                "--stereo-interval",
                "0.05",
            ]);
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            if format == "sigmf" {
                let mut archive = EvaluationArchive::open(&output).unwrap();
                assert_eq!(archive.manifest.channels, 2);
                assert_eq!(
                    archive.manifest.stereo.as_ref().unwrap().config.pilot_gain,
                    [0.5; 2]
                );
                baseline = Some(archive.audio("baseline").unwrap().samples);
            } else {
                assert_eq!(
                    read_audio(&output).unwrap().samples,
                    baseline.clone().unwrap()
                );
            }
        }
    }
}
#[test]
fn stereo_cli_rejects_ambiguous_and_invalid_settings_without_creating_output() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.wav");
    support::wav(&input, &support::source(0.04));
    let output = dir.path().join("bad.sigmf");
    for extra in [
        vec![
            "--stereo-side-gain",
            "0.5",
            "--stereo-side-gain-range",
            "0:1",
        ],
        vec!["--stereo-pilot-gain", "NaN"],
        vec!["--stereo-side-gain-range", "0.8:0.2"],
        vec!["--stereo-side-gain", "1.1"],
        vec!["--stereo-interval", "2"],
        vec!["--stereo-side-gain", "0.5", "--stereo-interval", "0"],
        vec!["--mode", "nfm", "--stereo-side-gain", "0.5"],
        vec!["--channels", "mono", "--stereo-side-gain", "0.5"],
        vec!["--pilot", "off", "--stereo-pilot-gain", "0.5"],
    ] {
        let mut args = vec![
            "generate",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--duration",
            "0.04",
        ];
        args.extend(extra);
        let result = run(&args);
        assert!(!result.status.success());
        assert!(!output.exists());
    }
    let help = run(&["generate", "--help"]);
    assert!(
        String::from_utf8(help.stdout)
            .unwrap()
            .contains("--stereo-pilot-gain-range")
    );
}
