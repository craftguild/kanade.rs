#![cfg(feature = "cli")]
#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{
    archive::EvaluationArchive,
    audio::read_audio,
    propagation::{Diffraction, PropagationOptions, Reflection, Refraction, Scattering, Shadowing},
};
use std::process::{Command, Output};
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kanade-nr-eval"))
        .args(args)
        .output()
        .unwrap()
}
fn flags() -> [&'static str; 5] {
    [
        "--multipath-reflection",
        "--multipath-diffraction",
        "--multipath-scattering",
        "--multipath-refraction",
        "--multipath-shadowing",
    ]
}
#[test]
fn each_bare_flag_enables_its_documented_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.wav");
    support::wav(&input, &support::source(0.04));
    let expected = [
        PropagationOptions {
            reflection: Some(Reflection::default()),
            ..Default::default()
        },
        PropagationOptions {
            diffraction: Some(Diffraction::default()),
            ..Default::default()
        },
        PropagationOptions {
            scattering: Some(Scattering::default()),
            ..Default::default()
        },
        PropagationOptions {
            refraction: Some(Refraction::default()),
            ..Default::default()
        },
        PropagationOptions {
            shadowing: Some(Shadowing::default()),
            ..Default::default()
        },
    ];
    for (index, flag) in flags().into_iter().enumerate() {
        let path = dir.path().join(format!("{index}.sigmf"));
        let output = run(&[
            "generate",
            flag,
            "--input",
            input.to_str().unwrap(),
            "--output",
            path.to_str().unwrap(),
            "--duration",
            "0.04",
            "--padding",
            "0.05",
            "--iq-rate",
            "1024000",
        ]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            EvaluationArchive::open(&path)
                .unwrap()
                .manifest
                .options
                .propagation,
            expected[index]
        );
    }
    let help = run(&["generate", "--help"]);
    assert!(help.status.success());
    let text = String::from_utf8(help.stdout).unwrap();
    for flag in flags() {
        assert!(text.contains(flag));
    }
}
#[test]
fn detailed_values_are_independent_of_flag_order_and_wav_uses_the_same_pipeline() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.flac");
    support::flac(&input, &support::source(0.04));
    let detail = [
        "--multipath-reflection-delay-us",
        "1.25",
        "--multipath-reflection-level-db",
        "-3.5",
        "--multipath-reflection-phase-deg",
        "-90",
        "--multipath-reflection-doppler-hz",
        "-2.5",
        "--multipath-diffraction-fresnel-v",
        "0.4",
        "--multipath-diffraction-variation-v",
        "0.2",
        "--multipath-diffraction-interval",
        "0.5",
        "--multipath-scattering-paths",
        "1",
        "--multipath-scattering-level-db",
        "-12",
        "--multipath-scattering-delay-spread-us",
        "1.5",
        "--multipath-scattering-doppler-hz",
        "1.5",
        "--multipath-refraction-delay-us",
        "10",
        "--multipath-refraction-variation-us",
        "0.01",
        "--multipath-refraction-interval",
        "0.5",
        "--multipath-refraction-carrier-hz",
        "125000000",
        "--multipath-shadowing-loss-db",
        "6",
        "--multipath-shadowing-variation-db",
        "2",
        "--multipath-shadowing-interval",
        "0.5",
    ];
    let expected = PropagationOptions {
        reflection: Some(Reflection {
            delay_us: 1.25,
            level_db: -3.5,
            phase_deg: -90.0,
            doppler_hz: -2.5,
        }),
        diffraction: Some(Diffraction {
            fresnel_v: 0.4,
            variation_v: 0.2,
            interval: 0.5,
        }),
        scattering: Some(Scattering {
            paths: 1,
            level_db: -12.0,
            delay_spread_us: 1.5,
            doppler_hz: 1.5,
        }),
        refraction: Some(Refraction {
            delay_us: 10.0,
            variation_us: 0.01,
            interval: 0.5,
            carrier_hz: 125_000_000.0,
        }),
        shadowing: Some(Shadowing {
            loss_db: 6.0,
            variation_db: 2.0,
            interval: 0.5,
        }),
    };
    let mut paths = Vec::new();
    for index in 0..3 {
        let path = dir.path().join(if index == 2 {
            "listen.wav"
        } else if index == 1 {
            "b.sigmf"
        } else {
            "a.sigmf"
        });
        let mut args = vec![
            "generate",
            "--input",
            input.to_str().unwrap(),
            "--output",
            path.to_str().unwrap(),
            "--duration",
            "0.04",
            "--padding",
            "0.05",
            "--iq-rate",
            "1024000",
        ];
        let mut enabled = flags().to_vec();
        if index == 1 {
            enabled.reverse();
        }
        args.extend(detail);
        args.extend(enabled);
        if index == 2 {
            args.extend(["--format", "wav"]);
        }
        let result = run(&args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        paths.push(path);
    }
    assert_eq!(
        std::fs::read(&paths[0]).unwrap(),
        std::fs::read(&paths[1]).unwrap()
    );
    let mut archive = EvaluationArchive::open(&paths[0]).unwrap();
    assert_eq!(archive.manifest.options.propagation, expected);
    assert_eq!(
        archive.audio("baseline").unwrap().samples,
        read_audio(&paths[2]).unwrap().samples
    );
}
#[test]
fn invalid_or_orphaned_propagation_arguments_fail_before_reading_input() {
    for tail in [
        vec!["--multipath"],
        vec!["--multipath", "single-echo"],
        vec!["--echo-delay-us", "5"],
        vec!["--multipath-fading"],
        vec!["--multipath-reflection", "--multipath-reflection"],
        vec!["--multipath-reflection", "false"],
        vec![
            "--multipath-scattering",
            "--multipath-scattering-paths",
            "0",
        ],
        vec![
            "--multipath-shadowing",
            "--multipath-shadowing-variation-db",
            "13",
        ],
        vec![
            "--multipath-refraction",
            "--multipath-refraction-variation-us",
            "-1",
        ],
        vec![
            "--multipath-reflection",
            "--multipath-reflection-level-db",
            "NaN",
        ],
        vec!["--multipath-reflection-delay-us", "3"],
        vec!["--multipath-diffraction-interval", "1"],
        vec!["--multipath-scattering-paths", "2"],
        vec!["--multipath-refraction-delay-us", "2"],
        vec!["--multipath-shadowing-loss-db", "10"],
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
        assert!(
            !String::from_utf8_lossy(&result.stderr).contains("No such file"),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
