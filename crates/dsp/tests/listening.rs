use kanade_dsp::{Config, Mode, Options, Receiver, SquelchMode};
use num_complex::Complex64;
use std::f64::consts::TAU;

const RATE: f64 = 1_024_000.0;
fn config(mode: Mode) -> Config {
    Config {
        sample_rate: RATE as f32,
        audio_rate: 48_000.0,
        offset_hz: 180_000.0,
        bandwidth_hz: match mode {
            Mode::Cw => 500.0,
            Mode::Usb | Mode::Lsb => 2700.0,
            Mode::Raw => 48_000.0,
            _ => 12_000.0,
        },
        mode,
        emphasis_us: 0.0,
        squelch_dbfs: -80.0,
        options: Options {
            squelch_mode: SquelchMode::Off,
            ..Options::default()
        },
    }
}
fn samples(mode: Mode) -> Vec<u8> {
    let mut output = Vec::new();
    let mut fm_phase = 0.0;
    for n in 0..(RATE * 0.4) as usize {
        let t = n as f64 / RATE;
        let base = match mode {
            Mode::Nfm => {
                fm_phase += TAU * 5000.0 * 0.4 * (TAU * 1000.0 * t).sin() / RATE;
                Complex64::from_polar(0.5, fm_phase)
            }
            Mode::Dsb => Complex64::from_polar(0.5 * (TAU * 1000.0 * t).sin(), 0.9),
            Mode::Usb | Mode::Lsb => {
                Complex64::from_polar(0.3, TAU * 1000.0 * t)
                    + Complex64::from_polar(0.2, -TAU * 2200.0 * t)
            }
            Mode::Cw => Complex64::new(0.5, 0.0),
            _ => {
                Complex64::from_polar(0.3, TAU * 1000.0 * t)
                    + Complex64::from_polar(0.2, TAU * 10000.0 * t)
            }
        };
        let iq = base * Complex64::from_polar(1.0, TAU * 180_000.0 * t);
        output.extend([
            (127.5 + 127.5 * iq.re).round() as u8,
            (127.5 + 127.5 * iq.im).round() as u8,
        ]);
    }
    output
}
fn tone(pcm: &[f32], frequency: f64) -> f64 {
    let mut sum = Complex64::default();
    let mut count = 0;
    for (n, pair) in pcm.chunks_exact(2).skip(9600).enumerate() {
        sum += Complex64::from_polar(pair[0] as f64, TAU * frequency * n as f64 / 48000.0);
        count += 1;
    }
    2.0 * sum.norm() / count as f64
}

#[test]
fn narrow_fm_dsb_cw_and_raw_recover_expected_audio() {
    for (mode, frequency) in [
        (Mode::Nfm, 1000.0),
        (Mode::Dsb, 1000.0),
        (Mode::Cw, 700.0),
        (Mode::Raw, 1000.0),
    ] {
        let input = samples(mode);
        for reduce in [false, true] {
            let mut cfg = config(mode);
            cfg.options.noise_reduction = reduce;
            let pcm = Receiver::new(cfg).unwrap().process(&input).unwrap();
            assert!(
                (pcm.len() as i64 - 38400).abs() < 5,
                "{mode:?}: incorrect audio rate"
            );
            assert!(
                pcm.iter()
                    .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
            );
            assert!(
                tone(&pcm, frequency) > 0.06,
                "{mode:?}, NR {reduce}: expected tone missing"
            );
        }
    }
}

#[test]
fn single_sideband_rejects_the_opposite_sideband() {
    for (mode, wanted, unwanted) in [(Mode::Usb, 1000.0, 2200.0), (Mode::Lsb, 2200.0, 1000.0)] {
        let input = samples(mode);
        for reduce in [false, true] {
            let mut cfg = config(mode);
            cfg.options.noise_reduction = reduce;
            let pcm = Receiver::new(cfg).unwrap().process(&input).unwrap();
            assert!(tone(&pcm, wanted) > 0.06);
            assert!(
                tone(&pcm, wanted) > tone(&pcm, unwanted) * 10.0,
                "{mode:?}, NR {reduce}: sideband separation"
            );
        }
    }
}

#[test]
fn audio_filters_and_decimation_have_observable_effects() {
    let iq = samples(Mode::Raw);
    let plain = Receiver::new(config(Mode::Raw))
        .unwrap()
        .process(&iq)
        .unwrap();
    for (high_pass, low_pass, rejected) in [(5000.0, 0.0, 1000.0), (0.0, 2000.0, 10000.0)] {
        let mut cfg = config(Mode::Raw);
        cfg.options.high_pass = high_pass;
        cfg.options.low_pass = low_pass;
        let filtered = Receiver::new(cfg).unwrap().process(&iq).unwrap();
        assert!(tone(&filtered, rejected) < tone(&plain, rejected) * 0.35);
    }
    let mut cfg = config(Mode::Nfm);
    cfg.options.decimation = 16;
    assert!(Receiver::new(cfg).is_ok());
    cfg.options.decimation = 128;
    assert!(Receiver::new(cfg).is_err());
    cfg.options.decimation = 3;
    assert!(Receiver::new(cfg).is_err());
}

#[test]
fn inverse_iq_and_chunked_processing_preserve_raw_monitoring() {
    let mut cfg = config(Mode::Raw);
    cfg.options.invert_iq = true;
    cfg.offset_hz = -180000.0;
    let iq = samples(Mode::Raw);
    let expected = Receiver::new(cfg).unwrap().process(&iq).unwrap();
    let mut receiver = Receiver::new(cfg).unwrap();
    let actual: Vec<_> = iq
        .chunks(8190)
        .flat_map(|part| receiver.process(part).unwrap())
        .collect();
    assert_eq!(expected, actual);
    assert!(tone(&actual, 1000.0) > 0.05);
}
