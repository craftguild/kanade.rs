use kanade_dsp::{Config, Mode, Options, Receiver, SquelchMode};
use std::f64::consts::TAU;

const RATE: f64 = 2_400_000.0;
const AUDIO: f64 = 48_000.0;
const TONES: [(f64, f64); 5] = [
    (600.0, 0.10),
    (1500.0, 0.02),
    (3300.0, 0.02),
    (6700.0, 0.02),
    (11000.0, 0.02),
];

fn signal(noise: f64) -> Vec<u8> {
    signal_with_pilot(noise, |_| 0.0)
}

fn signal_with_pilot(noise: f64, pilot: impl Fn(f64) -> f64) -> Vec<u8> {
    signal_with_components(
        noise,
        |t| TONES.iter().map(|(f, a)| a * (TAU * f * t).sin()).sum(),
        |t| pilot(t) * (TAU * 19_000.0 * t).cos(),
    )
}

fn signal_with_components(
    noise: f64,
    program: impl Fn(f64) -> f64,
    supplemental: impl Fn(f64) -> f64,
) -> Vec<u8> {
    let mut random = 0x8a75_251bu32;
    let mut uniform = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        (random as f64 + 1.0) / (u32::MAX as f64 + 2.0)
    };
    let mut phase = 0.0;
    let mut iq = Vec::new();
    for n in 0..(RATE * 1.4) as usize {
        let t = n as f64 / RATE;
        let gaussian = (-2.0 * uniform().ln()).sqrt() * (TAU * uniform()).cos();
        let multiplex = program(t) + noise * gaussian + supplemental(t);
        phase = (phase + TAU * (180_000.0 + 75_000.0 * multiplex) / RATE).rem_euclid(TAU);
        iq.extend([
            (127.5 + 127.5 * 0.4 * phase.cos()).round() as u8,
            (127.5 + 127.5 * 0.4 * phase.sin()).round() as u8,
        ]);
    }
    iq
}

#[test]
fn mono_nr_preserves_weak_treble_beside_a_louder_low_frequency_program() {
    let program = |t: f64| {
        TONES
            .iter()
            .map(|(f, a)| {
                let level = if *f == 600.0 { *a } else { 0.008 };
                level * (TAU * f * t).sin()
            })
            .sum()
    };
    let iq = signal_with_components(0.3, program, |_| 0.0);
    let plain = decode(&iq, false);
    let filtered = decode(&iq, true);
    for (frequency, _) in TONES {
        let retention = amplitude(&filtered, frequency) / amplitude(&plain, frequency);
        eprintln!("weak treble {frequency} Hz: wanted amplitude {retention:.3}");
        assert!(
            retention > 0.85,
            "Quiet program detail must not be treated as noise"
        );
    }
}

#[test]
fn a_mono_program_stopping_does_not_leave_a_broad_noise_tail() {
    let iq = signal_with_components(
        0.3,
        |t| {
            if (0.55..1.05).contains(&t) {
                0.0
            } else {
                TONES.iter().map(|(f, a)| a * (TAU * f * t).sin()).sum()
            }
        },
        |_| 0.0,
    );
    let plain = decode(&iq, false);
    let (filtered, delay) = decode_with_delay(&iq, true);
    let band_power = |pcm: &[f32], start: usize| {
        let (mut dc, mut low, mut sum) = (0.0, 0.0, 0.0);
        let alpha = |hz: f64| 1.0 - (-TAU * hz / AUDIO).exp();
        for (n, p) in pcm.chunks_exact(2).take(start + 4800).enumerate() {
            let sample = f64::from(p[0] + p[1]) * 0.5;
            dc += alpha(200.0) * (sample - dc);
            low += alpha(6000.0) * (sample - dc - low);
            if n >= start {
                sum += low * low;
            }
        }
        sum / 4800.0
    };
    let early = (0.65 * AUDIO) as usize;
    let late = (0.90 * AUDIO) as usize;
    let before = band_power(&plain, early) / band_power(&plain, late);
    let after = band_power(&filtered, early + delay) / band_power(&filtered, late + delay);
    let tail = 10.0 * (after / before).log10();
    eprintln!("mono program-stop noise tail: {tail:.2} dB");
    assert!(
        tail.abs() < 3.0,
        "A program ending must not leave a rushing noise tail"
    );
}

#[test]
fn hidden_stereo_sidebands_and_auxiliary_carriers_do_not_become_mono_noise_references() {
    let program = |t: f64| TONES.iter().map(|(f, a)| a * (TAU * f * t).sin()).sum();
    let supplemental = |t: f64| {
        // A standards-tolerance carrier error and arbitrary phase: there is no
        // pilot to recover phase from, but the DSB structure must be respected.
        let difference = (0..24)
            .map(|n| {
                let frequency = 5100.0 + n as f64 * 307.0;
                (TAU * frequency * t + (n * n) as f64).sin()
            })
            .sum::<f64>()
            * 0.008;
        difference * (TAU * 38_004.0 * t + 1.1).cos() + 0.03 * (TAU * 57_000.0 * t).cos()
    };
    let iq = signal_with_components(0.3, program, supplemental);
    let plain = decode(&iq, false);
    let filtered = decode(&iq, true);
    assert!(filtered.chunks_exact(2).all(|p| p[0] == p[1]));
    for (frequency, _) in TONES {
        let retention = amplitude(&filtered, frequency) / amplitude(&plain, frequency);
        eprintln!("hidden sidebands {frequency} Hz: wanted amplitude {retention:.3}");
        assert!(
            retention > 0.8,
            "Supplemental signals must not erase the audible program"
        );
    }
}

fn decode(iq: &[u8], reduce: bool) -> Vec<f32> {
    decode_with_delay(iq, reduce).0
}

fn decode_with_delay(iq: &[u8], reduce: bool) -> (Vec<f32>, usize) {
    let mut receiver = Receiver::new(Config {
        sample_rate: RATE as f32,
        audio_rate: AUDIO as f32,
        offset_hz: 180_000.0,
        bandwidth_hz: 200_000.0,
        mode: Mode::Wfm,
        emphasis_us: 50.0,
        squelch_dbfs: -120.0,
        options: Options {
            noise_reduction: reduce,
            squelch_mode: SquelchMode::Off,
            ..Options::default()
        },
    })
    .unwrap();
    let pcm = receiver.process(iq).unwrap();
    assert!(!receiver.stereo_locked(), "No pilot was transmitted");
    (
        pcm,
        (receiver.nr_status().delay_seconds * AUDIO).round() as usize,
    )
}

fn amplitude(pcm: &[f32], frequency: f64) -> f64 {
    amplitude_in(pcm, frequency, 14_400, 48_000)
}

fn amplitude_in(pcm: &[f32], frequency: f64, start: usize, count: usize) -> f64 {
    let (mut real, mut imaginary) = (0.0, 0.0);
    for (n, pair) in pcm.chunks_exact(2).skip(start).take(count).enumerate() {
        let phase = TAU * frequency * n as f64 / AUDIO;
        let sample = f64::from(pair[0] + pair[1]) * 0.5;
        real += sample * phase.cos();
        imaginary += sample * phase.sin();
    }
    2.0 * real.hypot(imaginary) / count as f64
}

#[test]
fn pilot_changes_keep_both_nr_paths_aligned_without_level_dips_or_added_transients() {
    let iq = signal_with_pilot(0.0, |t| {
        0.1 * ((t - 0.35) / 0.01).clamp(0.0, 1.0) * ((0.75 - t) / 0.01).clamp(0.0, 1.0)
    });
    let plain = decode(&iq, false);
    let (filtered, delay) = decode_with_delay(&iq, true);
    let count = 4800;
    let residual = |pcm: &[f32], start| {
        let power = pcm
            .chunks_exact(2)
            .skip(start)
            .take(count)
            .map(|p| (f64::from(p[0] + p[1]) * 0.5).powi(2))
            .sum::<f64>()
            / count as f64;
        let tones = TONES
            .iter()
            .map(|(f, _)| amplitude_in(pcm, *f, start, count).powi(2) * 0.5)
            .sum::<f64>();
        (power - tones).max(0.0)
    };
    for start in [14_400, 19_200, 24_000, 33_600, 38_400, 43_200, 52_800] {
        for (frequency, _) in TONES {
            let gain = amplitude_in(&filtered, frequency, start + delay, count)
                / amplitude_in(&plain, frequency, start, count);
            assert!(
                (0.95..1.05).contains(&gain),
                "Pilot transition changed {frequency} Hz by {gain}"
            );
        }
        assert!(
            residual(&filtered, start + delay) < (2.0 * residual(&plain, start)).max(1e-7),
            "Changing the estimator must not introduce impulsive or phase-misaligned audio"
        );
    }
}

#[test]
fn nr_does_not_turn_a_discontinuous_pilot_like_interferer_into_stereo() {
    let iq = signal_with_pilot(0.3, |t| if (t * 40.0).fract() < 0.5 { 0.06 } else { 0.0 });
    for reduce in [false, true] {
        let pcm = decode(&iq, reduce);
        assert!(
            pcm.chunks_exact(2).all(|p| p[0] == p[1]),
            "Invalid source pilot must not introduce a difference-channel noise image"
        );
    }
}

#[test]
fn mono_nr_retains_program_level_and_treble_with_multiple_simultaneous_partials() {
    for noise in [0.0, 0.3] {
        let iq = signal(noise);
        let plain = decode(&iq, false);
        let filtered = decode(&iq, true);
        for (frequency, _) in TONES {
            let retention = amplitude(&filtered, frequency) / amplitude(&plain, frequency);
            eprintln!("program noise {noise}, {frequency} Hz: wanted amplitude {retention:.3}");
            assert!(
                retention > 0.8,
                "Do not erase program harmonics while lowering noise"
            );
        }
    }
}
