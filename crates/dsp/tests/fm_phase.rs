//! ITU-R BS.450-4 §2.2.2.5: positive S crosses zero upwards at each pilot zero.
//! Independent sine/sine synthesis intentionally does not use receiver helpers.
use kanade_dsp::{AudioMode, Config, Mode, Options, Receiver, SquelchMode};
use std::f64::consts::TAU;
const RATE: f64 = 1_024_000.0;
const AUDIO: f64 = 48_000.0;

fn input(initial_phase: f64, side_only: bool) -> Vec<u8> {
    let mut carrier = 0.0;
    let mut iq = Vec::new();
    for n in 0..(RATE * 0.8) as usize {
        let t = n as f64 / RATE;
        let left = 0.18 * (TAU * 1000.0 * t).sin();
        let right = if side_only {
            -left
        } else {
            0.12 * (TAU * 2200.0 * t).sin()
        };
        let pilot_phase = TAU * 19_000.0 * t + initial_phase;
        let multiplex = (left + right) * 0.5
            + (left - right) * 0.5 * (2.0 * pilot_phase).sin()
            + 0.1 * pilot_phase.sin();
        carrier = (carrier + TAU * (180_000.0 + 75_000.0 * multiplex) / RATE).rem_euclid(TAU);
        iq.extend([carrier.cos(), carrier.sin()].map(|x| (127.5 + 51.0 * x).round() as u8));
    }
    iq
}

fn decode(iq: &[u8], mode: AudioMode, nr: bool) -> Vec<f32> {
    let mut receiver = Receiver::new(Config {
        sample_rate: RATE as f32,
        audio_rate: AUDIO as f32,
        offset_hz: 180_000.0,
        bandwidth_hz: 200_000.0,
        mode: Mode::Wfm,
        emphasis_us: 0.0,
        squelch_dbfs: -120.0,
        options: Options {
            audio_mode: mode,
            noise_reduction: nr,
            iq_correction: false,
            squelch_mode: SquelchMode::Off,
            ..Default::default()
        },
    })
    .unwrap();
    let pcm = iq
        .chunks(65_536)
        .flat_map(|chunk| receiver.process(chunk).unwrap())
        .collect();
    assert!(receiver.signal_observations().pilot.unwrap().locked);
    if nr {
        let q = receiver.signal_observations().quadrature.unwrap();
        // A nearly noiseless pure side tone can expose minute coherent PLL
        // leakage. Rejecting that observation is preferable to learning it.
        assert!(matches!(
            q.status,
            kanade_dsp::QuadratureStatus::Usable | kanade_dsp::QuadratureStatus::SignalLeakage
        ));
        if q.status == kanade_dsp::QuadratureStatus::SignalLeakage {
            assert_eq!(q.confidence, 0.0);
        }
        assert!(
            q.noise_power < q.in_phase_power * 0.01,
            "Wanted side must be in I, not Q: {q:?}"
        );
    }
    pcm
}

fn tone(pcm: &[f32], channel: usize, hz: f64) -> f64 {
    let mut cross = (0.0, 0.0);
    let mut count = 0;
    for (n, frame) in pcm.chunks_exact(2).skip((AUDIO * 0.4) as usize).enumerate() {
        let phase = TAU * hz * n as f64 / AUDIO;
        cross.0 += f64::from(frame[channel]) * phase.cos();
        cross.1 += f64::from(frame[channel]) * phase.sin();
        count += 1;
    }
    2.0 * cross.0.hypot(cross.1) / f64::from(count)
}

#[test]
fn standard_pilot_phase_preserves_left_right_assignment_with_and_without_nr() {
    for phase in [0.0, 0.47, 1.4] {
        let iq = input(phase, false);
        for nr in [false, true] {
            for mode in [AudioMode::Auto, AudioMode::ForceStereo] {
                let pcm = decode(&iq, mode, nr);
                let left = tone(&pcm, 0, 1000.0);
                let right = tone(&pcm, 1, 2200.0);
                assert!(
                    left > 0.12 && right > 0.08,
                    "phase {phase}, NR {nr}: {left}, {right}"
                );
                assert!(tone(&pcm, 1, 1000.0) < left * 0.12);
                assert!(tone(&pcm, 0, 2200.0) < right * 0.12);
            }
            let mono = decode(&iq, AudioMode::Mono, nr);
            assert!(mono.chunks_exact(2).all(|frame| frame[0] == frame[1]));
        }
    }
}

#[test]
fn standard_phase_side_only_program_is_not_classified_as_quadrature_noise() {
    let iq = input(0.47, true);
    for nr in [false, true] {
        let pcm = decode(&iq, AudioMode::ForceStereo, nr);
        assert!(tone(&pcm, 0, 1000.0) > 0.1);
        let tail: Vec<_> = pcm.chunks_exact(2).skip((AUDIO * 0.4) as usize).collect();
        let mid: f64 = tail.iter().map(|p| f64::from(p[0] + p[1]).powi(2)).sum();
        let side: f64 = tail.iter().map(|p| f64::from(p[0] - p[1]).powi(2)).sum();
        assert!(mid < side * 0.001);
    }
}
