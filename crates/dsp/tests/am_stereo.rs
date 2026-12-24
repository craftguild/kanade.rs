use kanade_dsp::{AudioMode, Config, Mode, Options, Receiver, SquelchMode};
use std::f64::consts::TAU;
const RATE: usize = 1_024_000;
fn config(mode: AudioMode, nr: bool) -> Config {
    Config {
        sample_rate: RATE as f32,
        audio_rate: 48_000.0,
        offset_hz: 180_000.0,
        bandwidth_hz: 9000.0,
        mode: Mode::Am,
        emphasis_us: 0.0,
        squelch_dbfs: -120.0,
        options: Options {
            audio_mode: mode,
            noise_reduction: nr,
            iq_correction: false,
            squelch_mode: SquelchMode::Off,
            ..Options::default()
        },
    }
}
// Independent BTS-1-1 vector: envelope carries M and atan(Q/E) carries D.
fn vector(seconds: f64, pilot: impl Fn(f64) -> f64, offset: f64, side: f64) -> Vec<u8> {
    let mut iq = Vec::new();
    for n in 0..(seconds * RATE as f64) as usize {
        let t = n as f64 / RATE as f64;
        let l = 0.6 * (TAU * 1000.0 * t).sin();
        let r = 0.6 * (TAU * 1700.0 * t).sin();
        let envelope = 1.0 + (l + r) * 0.5;
        let q = side * (l - r) * 0.5 + pilot(t) * (TAU * 25.0 * t).sin();
        let phase = TAU * (180_000.0 + offset) * t + q.atan2(envelope) + 0.7;
        let amplitude = 0.3 * envelope;
        iq.extend([
            (127.5 + 127.5 * amplitude * phase.cos()).round() as u8,
            (127.5 + 127.5 * amplitude * phase.sin()).round() as u8,
        ]);
    }
    iq
}
fn tone(pcm: &[f32], channel: usize, hz: f64) -> f64 {
    let values = &pcm[pcm.len() / 2 / 2 * 2..];
    let (mut re, mut im) = (0.0, 0.0);
    for (n, pair) in values.chunks_exact(2).enumerate() {
        let phase = TAU * hz * n as f64 / 48_000.0;
        re += f64::from(pair[channel]) * phase.cos();
        im += f64::from(pair[channel]) * phase.sin();
    }
    re.hypot(im) / (values.len() / 2) as f64
}
#[test]
fn cquam_separates_standard_vectors_and_preserves_mono_observations() {
    let iq = vector(1.4, |_| 0.05, 0.0, 1.0);
    for nr in [false, true] {
        let mut observed = None;
        for mode in [AudioMode::Auto, AudioMode::Mono, AudioMode::ForceStereo] {
            let mut receiver = Receiver::new(config(mode, nr)).unwrap();
            let pcm = receiver.process(&iq).unwrap();
            let raw = receiver.am_stereo_observation().unwrap();
            assert!(raw.carrier_locked && raw.locked, "{raw:?}");
            if let Some(previous) = observed {
                assert_eq!(raw, previous);
            }
            observed = Some(raw);
            assert!(pcm.iter().all(|v| v.is_finite()));
            if mode == AudioMode::Mono {
                assert!(pcm.chunks_exact(2).all(|s| s[0] == s[1]));
                assert!(!receiver.stereo_locked());
            } else {
                assert!(receiver.stereo_locked());
                for (channel, wanted, unwanted) in [(0, 1000.0, 1700.0), (1, 1700.0, 1000.0)] {
                    let db = 20.0
                        * (tone(&pcm, channel, wanted) / tone(&pcm, channel, unwanted)).log10();
                    assert!(db >= 20.0, "{mode:?}, NR {nr}, channel {channel}: {db} dB");
                }
            }
        }
    }
}
#[test]
fn carrier_detuning_is_recovered_and_chunking_is_exact() {
    let iq = vector(1.8, |_| 0.05, 20.0, 1.0);
    let mut full = Receiver::new(config(AudioMode::Auto, false)).unwrap();
    let expected = full.process(&iq).unwrap();
    assert!(full.stereo_locked(), "{:?}", full.am_stereo_observation());
    let mut split = Receiver::new(config(AudioMode::Auto, false)).unwrap();
    let actual: Vec<_> = iq
        .chunks(8190)
        .flat_map(|chunk| split.process(chunk).unwrap())
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(split.am_stereo_observation(), full.am_stereo_observation());
    split.configure(config(AudioMode::Auto, false)).unwrap();
    assert_eq!(split.am_stereo_observation().unwrap(), Default::default());
}
#[test]
fn pilot_dropout_returns_to_mono_then_reacquires() {
    let iq = vector(
        3.6,
        |t| if (1.2..2.2).contains(&t) { 0.0 } else { 0.05 },
        0.0,
        1.0,
    );
    let mut receiver = Receiver::new(config(AudioMode::Auto, false)).unwrap();
    receiver.process(&iq[..RATE * 2]).unwrap();
    assert!(receiver.stereo_locked());
    let absent = receiver.process(&iq[RATE * 2..RATE * 4]).unwrap();
    assert!(
        !receiver.stereo_locked(),
        "{:?}",
        receiver.am_stereo_observation()
    );
    let tail = &absent[absent.len() - 9600..];
    assert!(tone(tail, 0, 1000.0) > 0.01);
    assert!(
        tail.chunks_exact(2)
            .map(|s| (s[0] - s[1]).abs())
            .fold(0.0f32, f32::max)
            < 0.002
    );
    receiver.process(&iq[RATE * 4..]).unwrap();
    assert!(receiver.stereo_locked());
}
#[test]
fn pilot_is_required_for_auto_but_not_for_synchronized_force_stereo() {
    let iq = vector(1.4, |_| 0.0, 0.0, 1.0);
    let mut auto = Receiver::new(config(AudioMode::Auto, false)).unwrap();
    let pcm = auto.process(&iq).unwrap();
    assert!(!auto.stereo_locked());
    assert!(pcm.chunks_exact(2).all(|s| s[0] == s[1]));
    let mut forced = Receiver::new(config(AudioMode::ForceStereo, false)).unwrap();
    forced.process(&iq).unwrap();
    assert!(forced.stereo_locked());
    let zeros = vec![128; RATE * 2];
    let output = forced.process(&zeros).unwrap();
    assert!(output.iter().all(|v| v.is_finite()));
    assert!(!forced.stereo_locked());
}

#[test]
fn cquam_nr_reduces_difference_noise_while_preserving_an_independent_tone() {
    const AUDIO_RATE: usize = 48_000;
    const SIDE_HZ: f64 = 1700.0;
    let mut rng = 1u64;
    let mut iq = Vec::with_capacity(RATE * 6);
    for n in 0..RATE * 3 {
        let t = n as f64 / RATE as f64;
        let envelope = 1.0 + 0.45 * (TAU * 750.0 * t).sin();
        let difference = if t < 2.0 {
            0.07 * (TAU * SIDE_HZ * t).sin()
        } else {
            0.0
        };
        let q = difference + 0.05 * (TAU * 25.0 * t).sin();
        let phase = TAU * 180_000.0 * t + q.atan2(envelope);
        for x in [phase.cos(), phase.sin()] {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let noise = ((rng >> 32) as f64 / f64::from(u32::MAX) - 0.5) * 0.24;
            iq.push((127.5 + 127.5 * (0.38 * envelope * x + noise)).round() as u8);
        }
    }
    let measure = |enabled| {
        let mut receiver = Receiver::new(config(AudioMode::Auto, enabled)).unwrap();
        let pcm = receiver.process(&iq).unwrap();
        assert!(receiver.stereo_locked());
        let delay = (receiver.nr_status().delay_seconds * AUDIO_RATE as f64).round() as usize;
        let side = |sample: usize| {
            let start = 2 * (sample + delay);
            f64::from(pcm[start] - pcm[start + 1]) * 0.5
        };
        let (sin, cos, power) =
            (AUDIO_RATE..AUDIO_RATE * 3 / 2).fold((0.0, 0.0, 0.0), |(sin, cos, power), n| {
                let phase = TAU * SIDE_HZ * n as f64 / AUDIO_RATE as f64;
                let value = side(n);
                (
                    sin + value * phase.sin(),
                    cos + value * phase.cos(),
                    power + value * value,
                )
            });
        let count = (AUDIO_RATE / 2) as f64;
        let amplitude = 2.0 * sin.hypot(cos) / count;
        let error = (power / count - 0.5 * amplitude * amplitude).sqrt();
        let pause = ((AUDIO_RATE * 5 / 2..AUDIO_RATE * 11 / 4)
            .map(|n| side(n).powi(2))
            .sum::<f64>()
            / (AUDIO_RATE / 4) as f64)
            .sqrt();
        (amplitude, error, pause)
    };
    let off = measure(false);
    let on = measure(true);
    let retention = on.0 / off.0;
    let improvement = 20.0 * ((on.0 / on.1) / (off.0 / off.1)).log10();
    let pause_reduction = 20.0 * (off.2 / on.2).log10();
    eprintln!(
        "C-QUAM side: tone retention {retention:.3}, matched SNR +{improvement:.2} dB, pause noise reduction {pause_reduction:.2} dB"
    );
    assert!(retention >= 0.85, "side tone retention {retention}");
    assert!(improvement >= 2.0, "side SNR improvement {improvement} dB");
    assert!(
        pause_reduction >= 3.0,
        "pause noise reduction {pause_reduction} dB"
    );
}

#[test]
fn nr_application_tracks_audio_policy_without_changing_raw_measurements() {
    use kanade_dsp::NrApplication;
    let iq = vector(1.4, |_| 0.05, 0.0, 1.0);
    let mut reference = None;
    for mode in [AudioMode::Mono, AudioMode::Auto, AudioMode::ForceStereo] {
        let mut receiver = Receiver::new(config(mode, true)).unwrap();
        let pcm = receiver.process(&iq).unwrap();
        let observation = receiver.am_stereo_observation().unwrap();
        if let Some(old) = reference {
            assert_eq!(old, observation);
        }
        reference = Some(observation);
        assert_eq!(receiver.nr_status().main, NrApplication::Active);
        assert_eq!(
            receiver.nr_status().side,
            if mode == AudioMode::Mono {
                NrApplication::MonoOutput
            } else {
                NrApplication::Active
            }
        );
        assert!(
            receiver
                .nr_transitions()
                .all(|e| e.input_sample <= iq.len() as u64 / 2)
        );
        if mode == AudioMode::Mono {
            assert!(pcm.chunks_exact(2).all(|p| p[0] == p[1]));
        }
        receiver.process(&vec![128; RATE * 2]).unwrap();
        assert_ne!(receiver.nr_status().side, NrApplication::Active);
        assert_eq!(receiver.nr_status().main, NrApplication::Active);
        receiver.process(&iq).unwrap();
        assert_eq!(
            receiver.nr_status().side,
            if mode == AudioMode::Mono {
                NrApplication::MonoOutput
            } else {
                NrApplication::Active
            }
        );
    }
}
