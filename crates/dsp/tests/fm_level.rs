use kanade_dsp::{Config, Mode, Receiver};
use std::f64::consts::TAU;

const RATE: f64 = 1_024_000.0;
const AUDIO_RATE: usize = 48_000;

fn program(mode: Mode, error_hz: f64, tone_hz: f64) -> Vec<f32> {
    let narrow = mode == Mode::Nfm;
    let mut receiver = Receiver::new(Config {
        sample_rate: RATE as f32,
        audio_rate: AUDIO_RATE as f32,
        offset_hz: 180_000.0,
        bandwidth_hz: if narrow { 12_500.0 } else { 150_000.0 },
        mode,
        emphasis_us: 50.0,
        squelch_dbfs: -120.0,
        options: Default::default(),
    })
    .unwrap();
    let mut phase = 0.0;
    let mut iq = Vec::new();
    for n in 0..(RATE * 0.8) as usize {
        let t = n as f64 / RATE;
        let amplitude = if t < 0.4 { 0.3 } else { 0.03 };
        let audio = amplitude * (TAU * tone_hz * t).sin();
        let deviation = if narrow { 5_000.0 } else { 75_000.0 };
        phase = (phase + TAU * (180_000.0 + error_hz + deviation * audio) / RATE).rem_euclid(TAU);
        iq.extend([
            (127.5 + 76.5 * phase.cos()).round() as u8,
            (127.5 + 76.5 * phase.sin()).round() as u8,
        ]);
    }
    receiver.process(&iq).unwrap()
}

fn level(pcm: &[f32], start: f64, end: f64) -> (f64, f64) {
    let samples: Vec<_> = pcm
        .chunks_exact(2)
        .skip((start * AUDIO_RATE as f64) as usize)
        .take(((end - start) * AUDIO_RATE as f64) as usize)
        .map(|pair| pair[0] as f64)
        .collect();
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let rms = (samples.iter().map(|v| v * v).sum::<f64>() / samples.len() as f64).sqrt();
    (mean, rms)
}

#[test]
fn fm_pcm_level_follows_program_dynamics_despite_carrier_frequency_error() {
    for (mode, error, tone) in [
        (Mode::Wfm, 10_000.0, 1000.0),
        (Mode::Nfm, 500.0, 1000.0),
        (Mode::Wfm, 10_000.0, 20.0),
    ] {
        let pcm = program(mode, error, tone);
        let loud = level(&pcm, 0.25, 0.35);
        let quiet = level(&pcm, 0.65, 0.75);
        eprintln!("{mode:?} {tone} Hz: loud {loud:?}, quiet {quiet:?}");
        assert!(
            quiet.0.abs() < 0.002,
            "Carrier error must not become audio DC"
        );
        assert!(loud.1 > 0.15, "Useful program audio must remain");
        if tone == 20.0 {
            assert!(loud.1 > 0.2, "Keep the bass within 0.5 dB at 20 Hz");
        }
        assert!(
            (9.0..=11.0).contains(&(loud.1 / quiet.1)),
            "PCM RMS should follow a 20 dB change in program level"
        );
    }
}
