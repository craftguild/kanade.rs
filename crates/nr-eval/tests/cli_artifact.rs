#![cfg(feature = "cli")]
#[path = "support/audio.rs"]
mod support;
use std::{
    path::Path,
    process::{Command, Output},
};
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kanade-nr-eval"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn offline_presentation_and_sbom_belong_to_the_evaluator() {
    let root = run(&[]);
    assert!(root.status.success());
    for flag in ["-h", "--help"] {
        let result = run(&[flag]);
        assert!(result.status.success());
        assert_eq!(result.stdout, root.stdout);
    }
    let version = run(&["--version"]);
    assert!(version.status.success());
    assert_eq!(run(&["-V"]).stdout, version.stdout);
    assert!(String::from_utf8_lossy(&version.stdout).contains("kanade-nr-eval"));
    let result = Command::new(env!("CARGO_BIN_EXE_kanade-nr-eval"))
        .arg("sbom")
        .env_clear()
        .output()
        .unwrap();
    assert!(result.status.success());
    let bom: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(bom["bomFormat"], "CycloneDX");
    assert_eq!(bom["metadata"]["component"]["name"], "kanade-nr-eval");
    let components = bom["components"].as_array().unwrap();
    assert!(components.iter().any(|c| c["name"] == "symphonia"));
    assert!(components.iter().any(|c| c["name"] == "hound"));
    assert!(components.iter().any(|c| c["name"] == "indicatif"));
    assert!(!components.iter().any(|c| {
        ["kanade-server", "kanade-recording", "flacenc"]
            .iter()
            .any(|name| c["name"] == *name)
    }));
    let sub = run(&["generate", "--input", "does-not-exist", "--help"]);
    assert!(sub.status.success());
    assert!(String::from_utf8_lossy(&sub.stdout).starts_with("Usage:"));
}
#[test]
fn invalid_numeric_and_inapplicable_options_fail_before_generation() {
    for tail in [
        vec!["--duration", "NaN"],
        vec!["--noise-mode", "range"],
        vec!["--interval", "0"],
        vec!["--mode", "nfm", "--pilot", "on"],
        vec!["--seed", "1", "--seed", "2"],
        vec!["--pack", "true"],
        vec!["--format", "flac"],
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("output.sigmf");
        let mut args = vec![
            "generate",
            "--input",
            "missing.wav",
            "--output",
            path.to_str().unwrap(),
        ];
        args.extend(tail);
        let result = run(&args);
        assert!(!result.status.success());
        assert!(!path.exists());
        assert!(!result.stderr.is_empty());
    }
    assert!(!run(&["pack"]).status.success());
}

#[test]
fn generate_accepts_flac_and_writes_only_a_listening_wav() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.flac");
    support::flac(&input, &support::source(0.12));
    let output = dir.path().join("listen.wav");
    let result = run(&[
        "generate",
        "--format",
        "wav",
        "--input",
        input.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
        "--duration",
        "0.12",
        "--padding",
        "0.1",
        "--iq-rate",
        "1024000",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(&std::fs::read(&output).unwrap()[..4], b"RIFF");
    let audio = kanade_nr_eval::audio::read_audio(&output).unwrap();
    assert_eq!(audio.sample_rate, 48_000);
    assert_eq!(audio.channels, 2);
    assert!(audio.frames().abs_diff(15_360) <= 1);
    assert!(String::from_utf8_lossy(&result.stdout).contains("PCM"));
    let diagnostic = String::from_utf8_lossy(&result.stderr);
    for phase in ["1/4", "2/4", "3/4", "4/4"] {
        assert!(diagnostic.contains(phase), "missing phase: {diagnostic}");
    }
    assert!(!diagnostic.contains(['\r', '\x1b']));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}
#[test]
fn actual_generate_and_test_commands_use_one_sigmf_and_one_processed_wav() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.18);
    let input = dir.path().join("source with spaces.wav");
    support::wav(&input, &source);
    let reference = dir.path().join("reference.sigmf");
    let result = run(&[
        "generate",
        "--input",
        input.to_str().unwrap(),
        "--output",
        reference.to_str().unwrap(),
        "--mode",
        "am",
        "--duration",
        "0.18",
        "--padding",
        "0.2",
        "--iq-rate",
        "1024000",
        "--noise-mode",
        "range",
        "--rf-snr-range",
        "10:30",
        "--variation",
        "continuous",
        "--interval",
        "0.025",
        "--seed",
        "1",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut archive = kanade_nr_eval::archive::EvaluationArchive::open(&reference).unwrap();
    let diagnostic = String::from_utf8_lossy(&result.stderr);
    assert!(diagnostic.contains("3/4"));
    assert!(diagnostic.contains("4/4"));
    assert!(!diagnostic.contains(['\r', '\x1b']));
    let processed = dir.path().join("processed.flac");
    support::flac(&processed, &archive.audio("baseline").unwrap());
    let report = dir.path().join("report.json");
    let result = run(&[
        "test",
        "--reference",
        reference.to_str().unwrap(),
        "--processed",
        processed.to_str().unwrap(),
        "--delay-ms",
        "0",
        "--output",
        report.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    assert_eq!(stdout, saved);
    assert_eq!(saved["schema_version"], 3);
    assert!(
        saved["mid_sdr_improvement_db"]["value"]
            .as_f64()
            .unwrap()
            .abs()
            < 0.02
    );
    assert_eq!(saved["noise_schedule"]["config"]["seed"], 1);
    assert!(!saved["time_windows"].as_array().unwrap().is_empty());
    assert!(Path::new(&reference).is_file());
}

#[test]
fn auto_channels_resolves_mono_input_before_rejecting_a_disabled_pilot() {
    let dir = tempfile::tempdir().unwrap();
    let mut source = support::source(0.04);
    source.samples = source.samples.chunks_exact(2).map(|p| p[0]).collect();
    source.channels = 1;
    let input = dir.path().join("mono.wav");
    support::wav(&input, &source);
    let output = dir.path().join("mono.sigmf");
    let result = run(&[
        "generate",
        "--input",
        input.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
        "--pilot",
        "off",
        "--duration",
        "0.04",
        "--padding",
        "0.02",
        "--iq-rate",
        "1024000",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        kanade_nr_eval::archive::EvaluationArchive::open(&output)
            .unwrap()
            .manifest
            .channels,
        1
    );
}
