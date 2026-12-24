use super::*;
use kanade_dsp::{AudioMode, Config, Mode, Options, Receiver, SquelchMode};

#[test]
fn chunks_preserve_periods_and_both_envelope_transitions() {
    let rate = 2_400_000;
    for am in [false, true] {
        let waveform = Waveform::new(rate, am).unwrap();
        for second in [1, 2] {
            let start = rate as u64 * second - 50;
            let mut whole_clock = start;
            let whole = waveform.read(&mut whole_clock, 300);
            let mut split_clock = start;
            let split: Vec<_> = [13, 29, 258]
                .into_iter()
                .flat_map(|count| waveform.read(&mut split_clock, count))
                .collect();
            assert_eq!(split, whole);
            assert_eq!(split_clock, start + 300);
            assert_eq!(split_clock, whole_clock);
        }
    }
}

#[test]
fn cached_periods_match_direct_synthesis_at_program_boundaries() {
    let rate = 2_400_000;
    let period = rate / PERIODS_PER_SECOND;
    for am in [false, true] {
        let waveform = Waveform::new(rate, am).unwrap();
        for start in [
            0,
            rate as u64 - period as u64,
            rate as u64 * 2 - period as u64,
        ] {
            let count = period as usize * 2;
            let mut clock = start;
            let actual = waveform.read(&mut clock, count);
            let mut phase = 0.0;
            let direct: Vec<_> = (start..start + count as u64)
                .flat_map(|clock| {
                    let envelope = if (clock / rate as u64).is_multiple_of(2) {
                        1.0
                    } else {
                        0.1
                    };
                    pair(rate, am, clock, envelope, &mut phase)
                })
                .collect();
            assert!(
                actual.iter().zip(direct).all(|(a, b)| a.abs_diff(b) <= 1),
                "Wrapping must retain direct RF synthesis within one quantization step"
            );
        }
    }
}

fn tone(pcm: &[f32], channel: usize, frequency: f64) -> f64 {
    let frames = pcm.len() / 2;
    let (mut sin, mut cos) = (0.0, 0.0);
    for (i, frame) in pcm.chunks_exact(2).enumerate() {
        let phase = TAU * frequency * i as f64 / 48_000.0;
        sin += frame[channel] as f64 * phase.sin();
        cos += frame[channel] as f64 * phase.cos();
    }
    2.0 * sin.hypot(cos) / frames as f64
}

#[test]
fn cached_rf_retains_known_am_and_stereo_fm_programs() {
    let rate = 2_400_000;
    for am in [false, true] {
        let waveform = Waveform::new(rate, am).unwrap();
        let mut dsp = Receiver::new(Config {
            sample_rate: rate as f32,
            audio_rate: 48_000.0,
            offset_hz: if am { -512_000.0 } else { -502_000.0 },
            bandwidth_hz: if am { 12_000.0 } else { 200_000.0 },
            mode: if am { Mode::Am } else { Mode::Wfm },
            emphasis_us: 50.0,
            squelch_dbfs: -100.0,
            options: Options {
                audio_mode: if am {
                    AudioMode::Auto
                } else {
                    AudioMode::ForceStereo
                },
                iq_correction: false,
                squelch_mode: SquelchMode::Off,
                ..Options::default()
            },
        })
        .unwrap();
        let mut clock = 0;
        let mut pcm = Vec::new();
        while clock < rate as u64 * 3 / 10 {
            pcm.extend(
                dsp.process(&waveform.read(&mut clock, kanade_protocol::MAX_SAMPLES))
                    .unwrap(),
            );
        }
        let tail = &pcm[pcm.len() - 9_600..];
        let left = tone(tail, 0, 1000.0);
        let right = tone(tail, 1, 1700.0);
        assert!(
            left > 0.01,
            "Known 1 kHz program must survive demodulation: {left}"
        );
        if am {
            assert!(tail.chunks_exact(2).all(|frame| frame[0] == frame[1]));
            assert!(tone(tail, 0, 1700.0) < left * 0.1);
        } else {
            assert!(dsp.stereo_locked());
            assert!(right > 0.01, "Known 1.7 kHz program must survive: {right}");
            assert!(left > tone(tail, 1, 1000.0) * 3.0);
            assert!(right > tone(tail, 0, 1700.0) * 3.0);
        }
    }
}
