use kanade_dsp::{Config, Mode, Options, Receiver, SquelchMode};
use std::f64::consts::TAU;

const RATE: f64 = 1_024_000.0;
const AUDIO_RATE: f64 = 48_000.0;
const MIN_PROGRAM_SNR_IMPROVEMENT_DB: f64 = 3.5;
// Standard WFM limits difference-band attenuation to preserve stereo cues.
const MIN_STANDARD_STEREO_SNR_IMPROVEMENT_DB: f64 = 3.35;

fn config(reduce: bool) -> Config {
    Config {
        sample_rate: RATE as f32,
        audio_rate: AUDIO_RATE as f32,
        offset_hz: 180_000.0,
        bandwidth_hz: 150_000.0,
        mode: Mode::Wfm,
        emphasis_us: 50.0,
        squelch_dbfs: -120.0,
        options: Options {
            noise_reduction: reduce,
            squelch_mode: SquelchMode::Off,
            ..Options::default()
        },
    }
}

fn signal(noise: f64, stereo: bool, detail: bool) -> Vec<u8> {
    timed_signal(noise, stereo, detail, 0.65, |_| 1.0)
}

fn timed_signal(
    noise: f64,
    stereo: bool,
    detail: bool,
    seconds: f64,
    program: impl Fn(f64) -> f64,
) -> Vec<u8> {
    channel_signal(noise, stereo, seconds, |t| {
        let amplitude = program(t);
        [
            (0.15 * (TAU * 1000.0 * t).sin()
                + if detail {
                    0.04 * (TAU * 7000.0 * t).sin()
                } else {
                    0.0
                })
                * amplitude,
            (0.12 * (TAU * 2200.0 * t).sin()
                + if detail {
                    0.04 * (TAU * 11000.0 * t).sin()
                } else {
                    0.0
                })
                * amplitude,
        ]
    })
}

fn channel_signal(
    noise: f64,
    stereo: bool,
    seconds: f64,
    channels: impl Fn(f64) -> [f64; 2],
) -> Vec<u8> {
    channel_signal_at(RATE, noise, stereo, seconds, channels)
}

fn channel_signal_at(
    rate: f64,
    noise: f64,
    stereo: bool,
    seconds: f64,
    channels: impl Fn(f64) -> [f64; 2],
) -> Vec<u8> {
    let mut random = 0x8a75_251bu32;
    let mut gaussian = || {
        let mut uniform = || {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            (random as f64 + 1.0) / (u32::MAX as f64 + 2.0)
        };
        (-2.0 * uniform().ln()).sqrt() * (TAU * uniform()).cos()
    };
    let mut phase = 0.0;
    let mut iq = Vec::new();
    for n in 0..(rate * seconds) as usize {
        let t = n as f64 / rate;
        let [left, right] = channels(t);
        let mpx = if stereo {
            (left + right) / 2.0 - (left - right) / 2.0 * (TAU * 38_000.0 * t).sin()
                + 0.1 * (TAU * 19_000.0 * t).cos()
        } else {
            left
        };
        phase = (phase + TAU * (180_000.0 + 75_000.0 * mpx) / rate).rem_euclid(TAU);
        iq.extend([
            (127.5 + 127.5 * (0.4 * phase.cos() + noise * gaussian()))
                .round()
                .clamp(0.0, 255.0) as u8,
            (127.5 + 127.5 * (0.4 * phase.sin() + noise * gaussian()))
                .round()
                .clamp(0.0, 255.0) as u8,
        ]);
    }
    iq
}

// A stationary Gaussian residual has power kurtosis near two. Sparse, moving
// spectral peaks give heavier tails even when their overall RMS is low.
fn quiet_spectral_kurtosis(pcm: &[f32], channel: usize) -> f64 {
    use rustfft::{FftPlanner, num_complex::Complex};
    const SIZE: usize = 1024;
    let samples: Vec<_> = pcm
        .chunks_exact(2)
        .skip(38_400)
        .take(48_000)
        .map(|frame| frame[channel] as f64)
        .collect();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(SIZE);
    let mut sum = [0.0; SIZE / 2];
    let mut squared = [0.0; SIZE / 2];
    let mut frames = 0;
    for start in (0..samples.len() - SIZE).step_by(SIZE / 2) {
        let mut bins: Vec<_> = samples[start..start + SIZE]
            .iter()
            .enumerate()
            .map(|(n, sample)| {
                Complex::new(
                    sample * (0.5 - 0.5 * (TAU * n as f64 / SIZE as f64).cos()),
                    0.0,
                )
            })
            .collect();
        fft.process(&mut bins);
        for bin in 64..256 {
            let power = bins[bin].norm_sqr();
            sum[bin] += power;
            squared[bin] += power * power;
        }
        frames += 1;
    }
    (64..256)
        .map(|bin| frames as f64 * squared[bin] / sum[bin].powi(2).max(1e-30))
        .sum::<f64>()
        / 192.0
}

fn resumed_tone(pcm: &[f32], channel: usize, frequency: f64, delay: usize) -> f64 {
    let mut real = 0.0;
    let mut imaginary = 0.0;
    let count = 1920;
    for (n, frame) in pcm
        .chunks_exact(2)
        .skip(92_160 + delay)
        .take(count)
        .enumerate()
    {
        let phase = TAU * frequency * n as f64 / AUDIO_RATE;
        real += frame[channel] as f64 * phase.cos();
        imaginary += frame[channel] as f64 * phase.sin();
    }
    2.0 * real.hypot(imaginary) / count as f64
}

#[test]
fn fm_quiet_passages_do_not_develop_sparse_moving_spectral_peaks() {
    let iq = timed_signal(0.12, true, false, 2.6, |t| {
        if (0.6..1.9).contains(&t) { 0.0 } else { 1.0 }
    });
    let plain = Receiver::new(config(false)).unwrap().process(&iq).unwrap();
    let mut receiver = Receiver::new(config(true)).unwrap();
    let filtered = receiver.process(&iq).unwrap();
    assert!(receiver.stereo_locked());
    let delay = (receiver.nr_status().delay_seconds * AUDIO_RATE).round() as usize;
    for channel in [0, 1] {
        let before = quiet_spectral_kurtosis(&plain, channel);
        let after = quiet_spectral_kurtosis(&filtered, channel);
        eprintln!("quiet channel {channel}: spectral kurtosis {before:.3} -> {after:.3}");
        assert!(
            after < before * 1.2,
            "NR must not turn a quiet noise floor into spectral outliers"
        );
        let frequency = if channel == 0 { 1000.0 } else { 2200.0 };
        let onset = resumed_tone(&filtered, channel, frequency, delay)
            / resumed_tone(&plain, channel, frequency, 0);
        eprintln!("resumed channel {channel}: tone retention {onset:.3}");
        assert!(
            onset > 0.8,
            "Smoothing must preserve program resumption after a pause"
        );
    }
}

fn measure(pcm: &[f32], channel: usize) -> (f64, f64, f64) {
    let samples: Vec<_> = pcm
        .chunks_exact(2)
        .skip(14_400)
        .take(14_400)
        .map(|pair| pair[channel] as f64)
        .collect();
    let mut residual =
        samples.iter().map(|value| value * value).sum::<f64>() / samples.len() as f64;
    let mut amplitudes = Vec::new();
    for frequency in [1000.0, 2200.0] {
        let mut real = 0.0;
        let mut imaginary = 0.0;
        for (n, value) in samples.iter().enumerate() {
            let phase = TAU * frequency * n as f64 / AUDIO_RATE;
            real += value * phase.cos();
            imaginary += value * phase.sin();
        }
        let amplitude = 2.0 * real.hypot(imaginary) / samples.len() as f64;
        residual -= amplitude * amplitude * 0.5;
        amplitudes.push(amplitude);
    }
    (residual.max(0.0).sqrt(), amplitudes[0], amplitudes[1])
}

fn compare(noise: f64, stereo: bool) {
    let iq = signal(noise, stereo, false);
    let mut results = Vec::new();
    for reduce in [false, true] {
        let mut receiver = Receiver::new(config(reduce)).unwrap();
        let pcm = receiver.process(&iq).unwrap();
        let delay = (receiver.nr_status().delay_seconds * AUDIO_RATE).round() as usize;
        let left = measure(&pcm[delay * 2..], 0);
        let right = measure(&pcm[delay * 2..], 1);
        eprintln!(
            "noise {noise}, stereo {stereo}, NR {reduce}: locked {}, L {left:?}, R {right:?}",
            receiver.stereo_locked()
        );
        assert_eq!(receiver.stereo_locked(), stereo);
        assert!(
            pcm.iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        );
        results.push((left, right));
    }
    let (plain, _) = results[0];
    let (filtered, _) = results[1];
    let minimum_snr_improvement = if stereo {
        MIN_STANDARD_STEREO_SNR_IMPROVEMENT_DB
    } else {
        MIN_PROGRAM_SNR_IMPROVEMENT_DB
    };
    let snr_improvement = 20.0 * ((plain.0 / plain.1) / (filtered.0 / filtered.1)).log10();
    eprintln!("program-level matched SNR improvement: {snr_improvement:.3} dB");
    assert!(
        snr_improvement >= minimum_snr_improvement,
        "NR must improve SNR by {minimum_snr_improvement:.2} dB without gaining credit for attenuating the program"
    );
    assert!(
        filtered.1 > plain.1 * 0.8,
        "Reduction must preserve the audio level"
    );
    assert!(
        filtered.1 / filtered.0 > plain.1 / plain.0 * 1.25,
        "The signal-to-noise ratio must improve"
    );
    if stereo {
        let right = results[1].1;
        assert!(right.2 > results[0].1.2 * 0.8);
        let plain_right = results[0].1;
        let right_snr = 20.0 * ((plain_right.0 / plain_right.2) / (right.0 / right.2)).log10();
        eprintln!("right-channel program-level matched SNR improvement: {right_snr:.3} dB");
        assert!(
            right_snr >= minimum_snr_improvement,
            "Right-channel program-normalized SNR must improve by {minimum_snr_improvement:.2} dB"
        );
        assert!(
            filtered.1 > right.1 * 5.0 && right.2 > filtered.2 * 5.0,
            "Reduction must retain stereo separation"
        );
    } else {
        assert_eq!(filtered, results[1].1);
    }
}

#[test]
fn fm_reduction_lowers_continuous_noise_without_muting_stereo_audio() {
    for noise in [0.08, 0.18] {
        compare(noise, true);
    }
}

#[test]
fn fm_reduction_keeps_missing_pilot_mono() {
    compare(0.12, false);
}

#[test]
fn fm_reduction_handles_flat_discriminator_noise_without_a_stereo_pilot() {
    let rate = 2_400_000.0;
    for noise in [0.3, 0.6] {
        let mut random = 0x8a75_251bu32;
        let mut uniform = || {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            (random as f64 + 1.0) / (u32::MAX as f64 + 2.0)
        };
        let mut phase = 0.0;
        let mut iq = Vec::new();
        for n in 0..(rate * 2.6) as usize {
            let t = n as f64 / rate;
            let gaussian = (-2.0 * uniform().ln()).sqrt() * (TAU * uniform()).cos();
            // White frequency perturbations produce a flat discriminator-noise
            // component, unlike the ordinary additive-RF-noise fixture above.
            let program = if (0.6..1.4).contains(&t) {
                0.1
            } else if (1.4..1.9).contains(&t) {
                0.0
            } else {
                1.0
            };
            let mpx = program * 0.15 * (TAU * 1000.0 * t).sin() + noise * gaussian;
            phase = (phase + TAU * (180_000.0 + 75_000.0 * mpx) / rate).rem_euclid(TAU);
            iq.extend([
                (127.5 + 127.5 * 0.4 * phase.cos()).round() as u8,
                (127.5 + 127.5 * 0.4 * phase.sin()).round() as u8,
            ]);
        }
        let render = |reduce| {
            let mut receiver = Receiver::new(Config {
                sample_rate: rate as f32,
                bandwidth_hz: 200_000.0,
                ..config(reduce)
            })
            .unwrap();
            let pcm = receiver.process(&iq).unwrap();
            assert!(!receiver.stereo_locked());
            assert!(pcm.chunks_exact(2).all(|frame| frame[0] == frame[1]));
            (
                pcm,
                (receiver.nr_status().delay_seconds * AUDIO_RATE).round() as usize,
            )
        };
        let (plain_pcm, _) = render(false);
        let (filtered_pcm, delay) = render(true);
        let plain = measure(&plain_pcm[..57_600], 0);
        let filtered = measure(&filtered_pcm[..57_600], 0);
        let improvement = 20.0 * ((plain.0 / plain.1) / (filtered.0 / filtered.1)).log10();
        let retention = filtered.1 / plain.1;
        eprintln!("mono flat noise {noise}: SNR {improvement:.2} dB, retention {retention:.3}");
        assert!(
            retention > 0.8,
            "Do not receive NR credit for muting the program"
        );
        assert!(
            improvement > 3.0,
            "Handle the flat discriminator noise floor"
        );
        // The measurement skips 300 ms: this slice measures the 0.8–1.4 s
        // quiet-program interval, where hard subtraction erased wanted audio.
        let weak_tone = |pcm: &[f32]| measure(&pcm[2 * 24_000..2 * 67_200], 0).1;
        let weak_retention = weak_tone(&filtered_pcm) / weak_tone(&plain_pcm);
        eprintln!("mono flat noise {noise}: quiet program retention {weak_retention:.3}");
        assert!(
            weak_retention > 0.22,
            "Keep quiet audio within the additional 12 dB attenuation budget"
        );
        let before = quiet_spectral_kurtosis(&plain_pcm, 0);
        let after = quiet_spectral_kurtosis(&filtered_pcm, 0);
        eprintln!("mono flat noise {noise}: quiet spectral kurtosis {before:.3} -> {after:.3}");
        assert!(
            after < before * 1.2,
            "Do not replace flat noise with moving spectral peaks"
        );
        assert!(
            resumed_tone(&filtered_pcm, 0, 1000.0, delay)
                > resumed_tone(&plain_pcm, 0, 1000.0, 0) * 0.8
        );
    }
}

#[test]
fn fm_reduction_is_continuous_across_iq_chunks() {
    let iq = signal(0.0, true, false);
    let expected = Receiver::new(config(true)).unwrap().process(&iq).unwrap();
    let mut receiver = Receiver::new(config(true)).unwrap();
    let actual: Vec<_> = iq
        .chunks(8190)
        .flat_map(|part| receiver.process(part).unwrap())
        .collect();
    assert_eq!(expected, actual);
    assert_eq!(actual.len(), 62_400);
    assert!(receiver.stereo_locked());
    let left = measure(&actual, 0);
    let right = measure(&actual, 1);
    eprintln!("clean NR: L {left:?}, R {right:?}");
    assert!(left.1 > 0.07 && right.2 > 0.05);
    assert!(right.1 < left.1 * 0.2 && left.2 < right.2 * 0.2);
}

#[test]
fn fm_reduction_preserves_clean_high_frequency_stereo_content() {
    let iq = signal(0.0, true, true);
    let plain = Receiver::new(config(false)).unwrap().process(&iq).unwrap();
    let mut receiver = Receiver::new(config(true)).unwrap();
    let filtered = receiver.process(&iq).unwrap();
    assert!(receiver.stereo_locked());
    for (channel, frequency) in [(0, 7000.0), (1, 11000.0)] {
        let tone = |pcm: &[f32]| {
            let mut re = 0.0;
            let mut im = 0.0;
            for (n, pair) in pcm.chunks_exact(2).skip(14400).enumerate() {
                let phase = TAU * frequency * n as f64 / AUDIO_RATE;
                re += pair[channel] as f64 * phase.cos();
                im += pair[channel] as f64 * phase.sin();
            }
            re.hypot(im)
        };
        assert!(tone(&plain) > 10.0);
        assert!(
            tone(&filtered) > tone(&plain) * 0.85,
            "High-frequency program detail must not be erased"
        );
    }
}

fn matrix_coefficient(
    pcm: &[f32],
    frequency: f64,
    side: bool,
    delay: usize,
) -> num_complex::Complex64 {
    let mut real = 0.0;
    let mut imaginary = 0.0;
    let mut count = 0;
    for (n, pair) in pcm
        .chunks_exact(2)
        .skip(14_400 + delay)
        .take(19_200)
        .enumerate()
    {
        let sample = (f64::from(pair[0])
            + if side {
                -f64::from(pair[1])
            } else {
                f64::from(pair[1])
            })
            / 2.0;
        let phase = TAU * frequency * n as f64 / AUDIO_RATE;
        real += sample * phase.cos();
        imaginary += sample * phase.sin();
        count += 1;
    }
    num_complex::Complex64::new(real, imaginary) * (2.0 / count as f64)
}

#[test]
fn fm_reduction_preserves_quiet_stereo_cues_under_a_strong_common_program() {
    for rate in [RATE, 2_000_000.0, 2_400_000.0] {
        let iq = channel_signal_at(rate, 0.08, true, 0.8, |t| {
            let mid = 0.12 * (TAU * 1000.0 * t).sin()
                + 0.06 * (TAU * 6000.0 * t).sin()
                + 0.025 * (TAU * 11000.0 * t).sin();
            let side = 0.015 * (TAU * 1000.0 * t).cos()
                + 0.008 * (TAU * 6000.0 * t).cos()
                + 0.003 * (TAU * 11000.0 * t).cos();
            [mid + side, mid - side]
        });
        let render = |reduce| {
            let mut receiver = Receiver::new(Config {
                sample_rate: rate as f32,
                bandwidth_hz: 200_000.0,
                ..config(reduce)
            })
            .unwrap();
            let pcm = receiver.process(&iq).unwrap();
            assert!(receiver.stereo_locked());
            (
                pcm,
                (receiver.nr_status().delay_seconds * AUDIO_RATE).round() as usize,
            )
        };
        let (plain, _) = render(false);
        let (filtered, delay) = render(true);
        for frequency in [1000.0, 6000.0, 11000.0] {
            let ratio = |pcm: &[f32], delay| {
                matrix_coefficient(pcm, frequency, true, delay)
                    / matrix_coefficient(pcm, frequency, false, delay)
            };
            let width = |pcm: &[f32], delay| ratio(pcm, delay).norm();
            let phase_error = (ratio(&filtered, delay) / ratio(&plain, 0)).arg().abs();
            assert!(
                phase_error < 0.3,
                "NR must preserve the phase relationship of stereo cues"
            );
            let retention = width(&filtered, delay) / width(&plain, 0);
            let mid_retention = matrix_coefficient(&filtered, frequency, false, delay).norm()
                / matrix_coefficient(&plain, frequency, false, 0).norm();
            eprintln!(
                "rate {rate}, stereo cue {frequency} Hz: side/mid {:.4} -> {:.4}, retention {retention:.3}, mid retention {mid_retention:.3}",
                width(&plain, 0),
                width(&filtered, delay)
            );
            assert!(
                (0.85..1.15).contains(&retention),
                "NR must retain program stereo cues without artificial widening"
            );
            assert!(
                mid_retention > 0.8,
                "Image preservation must not erase the common program"
            );
        }
    }
}

fn side_noise_levels(pcm: &[f32]) -> [f64; 3] {
    side_noise_levels_in(pcm, [19_200..33_600, 40_800..48_000, 52_800..67_200])
}

fn side_noise_levels_in(pcm: &[f32], windows: [std::ops::Range<usize>; 3]) -> [f64; 3] {
    let alpha = |hz: f64| 1.0 - (-TAU * hz / AUDIO_RATE).exp();
    let (mut dc, mut low) = (0.0, 0.0);
    let mut powers = [0.0; 3];
    for (n, frame) in pcm.chunks_exact(2).enumerate() {
        let side = f64::from(frame[0] - frame[1]) * 0.5;
        dc += alpha(200.0) * (side - dc);
        low += alpha(4000.0) * (side - dc - low);
        for (window, power) in windows.iter().zip(&mut powers) {
            if window.contains(&n) {
                *power += low * low / window.len() as f64;
            }
        }
    }
    powers
}

#[test]
fn diffuse_stereo_stops_without_a_colored_noise_tail() {
    for (noise, side_rms) in [(0.08, 0.01), (0.18, 0.04)] {
        let iq = channel_signal_at(2_400_000.0, noise, true, 2.6, |t| {
            let active = if (0.6..1.9).contains(&t) { 0.0 } else { 1.0 };
            let mid = 0.08 * (TAU * 1000.0 * t).sin();
            let side = (0..32)
                .map(|n| (TAU * (300.0 + n as f64 * 211.0) * t + (n * n) as f64).sin())
                .sum::<f64>()
                * (side_rms / 4.0);
            [(mid + side) * active, (mid - side) * active]
        });
        let render = |reduce| {
            let mut receiver = Receiver::new(Config {
                sample_rate: 2_400_000.0,
                bandwidth_hz: 200_000.0,
                ..config(reduce)
            })
            .unwrap();
            let pcm = receiver.process(&iq).unwrap();
            (
                pcm,
                (receiver.nr_status().delay_seconds * AUDIO_RATE).round() as usize,
            )
        };
        let (plain, _) = render(false);
        let (filtered, delay) = render(true);
        let windows = [31_200..36_000, 40_800..48_000, 62_400..76_800];
        let before = side_noise_levels_in(&plain, windows.clone());
        // Compare the same input epochs after MPX and audio NR delays.
        // Keep the existing 3 dB noise-tail limit, independent of added latency.
        let after =
            side_noise_levels_in(&filtered, windows.map(|r| r.start + delay..r.end + delay));
        for index in 0..2 {
            let change = 10.0 * ((after[index] / after[2]) / (before[index] / before[2])).log10();
            eprintln!("diffuse noise {noise}, window {index}: noise tail {change:.2} dB");
            assert!(
                change.abs() < 3.0,
                "A stopped diffuse program must not leave colored noise"
            );
        }
        for channel in [0, 1] {
            assert!(
                quiet_spectral_kurtosis(&filtered, channel)
                    < quiet_spectral_kurtosis(&plain, channel) * 1.2
            );
            assert!(
                resumed_tone(&filtered, channel, 1000.0, delay)
                    > resumed_tone(&plain, channel, 1000.0, 0) * 0.8
            );
        }
    }
}

#[test]
fn fm_common_program_does_not_modulate_the_stereo_noise_floor() {
    for rate in [RATE, 2_000_000.0, 2_400_000.0] {
        for noise in [0.08, 0.18] {
            let iq = channel_signal_at(rate, noise, true, 1.7, |t| {
                let sample = if t < 0.8 {
                    0.12 * (TAU * 1000.0 * t).sin() + 0.08 * (TAU * 2400.0 * t).sin()
                } else {
                    0.0
                };
                [sample; 2]
            });
            for reduce in [false, true] {
                let mut receiver = Receiver::new(Config {
                    sample_rate: rate as f32,
                    bandwidth_hz: 200_000.0,
                    ..config(reduce)
                })
                .unwrap();
                let pcm = receiver.process(&iq).unwrap();
                let [active, tail, quiet] = side_noise_levels(&pcm);
                for (name, power) in [("active", active), ("tail", tail)] {
                    let change = 10.0 * (power / quiet).log10();
                    eprintln!(
                        "rate {rate}, noise {noise}, NR {reduce}, {name}: side noise change {change:.2} dB"
                    );
                    assert!(
                        change.abs() < 3.0,
                        "A mono program must not imprint its envelope or a tail onto stereo noise"
                    );
                }
            }
        }
    }
}
