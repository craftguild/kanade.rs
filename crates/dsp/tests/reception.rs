use kanade_dsp::{Config, FFT_SIZE, Mode, Receiver, Spectrum};
use num_complex::Complex32;
use std::f64::consts::TAU;

const RATE: f64 = 1_024_000.0;
fn config(mode: Mode) -> Config {
    Config {
        sample_rate: RATE as f32,
        audio_rate: 48_000.0,
        offset_hz: 180_000.0,
        bandwidth_hz: if mode == Mode::Am { 9_000.0 } else { 200_000.0 },
        mode,
        emphasis_us: 0.0,
        squelch_dbfs: -120.0,
        options: Default::default(),
    }
}
fn signal(mode: Mode, seconds: f64, stereo: bool) -> Vec<u8> {
    signal_at_rate(mode, seconds, stereo, RATE)
}
fn signal_at_rate(mode: Mode, seconds: f64, stereo: bool, rate: f64) -> Vec<u8> {
    let mut phase = 0.0;
    let mut iq = Vec::new();
    for n in 0..(rate * seconds) as usize {
        let t = n as f64 / rate;
        let left = 0.3 * (TAU * 1000.0 * t).sin();
        let right = 0.2 * (TAU * 2200.0 * t).sin();
        let mpx = if stereo {
            (left + right) / 2.0 - (left - right) / 2.0 * (TAU * 38_000.0 * t).sin()
                + 0.1 * (TAU * 19_000.0 * t).cos()
        } else {
            left
        };
        phase = (phase
            + TAU
                * (180_000.0
                    + if mode == Mode::Am {
                        0.0
                    } else {
                        75_000.0 * mpx
                    })
                / rate)
            .rem_euclid(TAU);
        let amplitude = if mode == Mode::Am {
            0.5 * (1.0 + left)
        } else {
            0.6
        };
        iq.push((127.5 + 127.5 * amplitude * phase.cos()).round() as u8);
        iq.push((127.5 + 127.5 * amplitude * phase.sin()).round() as u8);
    }
    iq
}
fn tone(pcm: &[f32], channel: usize, frequency: f64) -> f64 {
    let data = pcm.chunks_exact(2).skip(9_600);
    let mut real = 0.0;
    let mut imaginary = 0.0;
    let mut count = 0;
    for (index, sample) in data.enumerate() {
        let angle = TAU * frequency * index as f64 / 48_000.0;
        real += sample[channel] as f64 * angle.cos();
        imaginary += sample[channel] as f64 * angle.sin();
        count += 1;
    }
    2.0 * real.hypot(imaginary) / count as f64
}

#[test]
fn am_and_fm_recover_audio_and_keep_chunk_state() {
    for mode in [Mode::Am, Mode::Wfm] {
        let iq = signal(mode, 0.35, false);
        let mut whole = Receiver::new(config(mode)).unwrap();
        let expected = whole.process(&iq).unwrap();
        let mut split = Receiver::new(config(mode)).unwrap();
        let actual: Vec<_> = iq
            .chunks(2006)
            .flat_map(|chunk| split.process(chunk).unwrap())
            .collect();
        assert_eq!(expected, actual);
        assert!((expected.len() as i64 - 33_600).abs() <= 4);
        assert!(
            tone(&actual, 0, 1000.0) > 0.08,
            "{mode:?}: tone not recovered"
        );
        assert!(tone(&actual, 0, 3000.0) < 0.01);
        assert!(actual.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
    }
}

#[test]
fn fm_stereo_separates_channels_and_missing_pilot_is_mono() {
    let mut receiver = Receiver::new(config(Mode::Wfm)).unwrap();
    let audio = receiver.process(&signal(Mode::Wfm, 0.55, true)).unwrap();
    assert!(receiver.stereo_locked());
    let left = tone(&audio, 0, 1000.0);
    let right = tone(&audio, 1, 2200.0);
    assert!(left > 0.15 && right > 0.1, "L {left}, R {right}");
    assert!(tone(&audio, 1, 1000.0) < left * 0.15);
    assert!(tone(&audio, 0, 2200.0) < right * 0.15);
    receiver.configure(config(Mode::Wfm)).unwrap();
    let mono = receiver.process(&signal(Mode::Wfm, 0.3, false)).unwrap();
    assert!(!receiver.stereo_locked());
    assert!(
        mono.chunks_exact(2)
            .all(|channels| (channels[0] - channels[1]).abs() < 1e-6)
    );
}

#[test]
fn fallback_wfm_uses_eighth_rate_without_losing_stereo_or_audio_time() {
    let mut cfg = config(Mode::Wfm);
    cfg.sample_rate = 2_048_000.0;
    let input = signal_at_rate(Mode::Wfm, 0.55, true, cfg.sample_rate as f64);
    let mut automatic = Receiver::new(cfg).unwrap();
    let audio = automatic.process(&input).unwrap();
    assert!(automatic.stereo_locked());
    assert!((audio.len() as i64 - 52_800).abs() <= 4);
    let left = tone(&audio, 0, 1000.0);
    let right = tone(&audio, 1, 2200.0);
    assert!(left > 0.15 && right > 0.1, "L {left}, R {right}");
    assert!(tone(&audio, 1, 1000.0) < left * 0.15);
    assert!(tone(&audio, 0, 2200.0) < right * 0.15);

    cfg.options.decimation = 8;
    let mut explicit = Receiver::new(cfg).unwrap();
    let chunked: Vec<_> = input
        .chunks(65_536)
        .flat_map(|chunk| explicit.process(chunk).unwrap())
        .collect();
    assert_eq!(audio, chunked);
    cfg.options.decimation = 16;
    assert!(Receiver::new(cfg).is_err());
}

#[test]
fn fft_frequency_axis_and_dbfs_are_normalized() {
    let mut spectrum = Spectrum::default();
    for n in 0..FFT_SIZE {
        let angle = std::f32::consts::TAU * 128.0 * n as f32 / FFT_SIZE as f32;
        spectrum.push(Complex32::from_polar(0.5, angle));
    }
    let bins = spectrum.bins();
    let (peak, &level) = bins
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();
    assert_eq!(peak, FFT_SIZE / 2 + 128);
    assert!((level + 6.0206).abs() < 0.02);
}

#[test]
fn rejects_invalid_configuration_and_squelches_noise() {
    let mut invalid = config(Mode::Am);
    invalid.offset_hz = f32::NAN;
    assert!(Receiver::new(invalid).is_err());
    let mut cfg = config(Mode::Am);
    cfg.squelch_dbfs = -3.0;
    let mut receiver = Receiver::new(cfg).unwrap();
    assert!(
        receiver
            .process(&signal(Mode::Am, 0.03, false))
            .unwrap()
            .iter()
            .all(|v| *v == 0.0)
    );
}
