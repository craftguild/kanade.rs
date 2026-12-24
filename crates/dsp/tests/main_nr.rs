use kanade_dsp::{AudioMode, Config, Mode, NrApplication, Options, Receiver, SquelchMode};
use std::f64::consts::TAU;
const RATE: usize = 1_024_000;
fn config(mode: Mode, on: bool) -> Config {
    Config {
        sample_rate: RATE as f32,
        audio_rate: 48000.0,
        offset_hz: 180000.0,
        bandwidth_hz: match mode {
            Mode::Wfm => 200000.0,
            Mode::Nfm => 12500.0,
            Mode::Raw => 100000.0,
            Mode::Cw => 1000.0,
            _ => 9000.0,
        },
        mode,
        emphasis_us: 0.0,
        squelch_dbfs: -120.0,
        options: Options {
            audio_mode: AudioMode::Mono,
            noise_reduction: on,
            iq_correction: false,
            squelch_mode: SquelchMode::Off,
            ..Default::default()
        },
    }
}
fn signal(mode: Mode, noise: f64) -> Vec<u8> {
    let mut values = Vec::new();
    let mut phase = 0.0;
    let mut random = 1u64;
    for n in 0..RATE * 2 {
        let t = n as f64 / RATE as f64;
        let tone = if (0.3..1.6).contains(&t) {
            0.3 * (TAU * 1000.0 * t).sin()
        } else {
            0.0
        };
        phase = (phase
            + TAU
                * (180000.0
                    + if mode == Mode::Wfm {
                        75000.0 * tone
                    } else if mode == Mode::Nfm {
                        2500.0 * tone
                    } else {
                        0.0
                    })
                / RATE as f64)
            % TAU;
        let (i, q) = match mode {
            Mode::Am => {
                let a = 0.4 * (1.0 + tone);
                (a * phase.cos(), a * phase.sin())
            }
            Mode::Dsb => (0.4 * tone * phase.cos(), 0.4 * tone * phase.sin()),
            Mode::Usb | Mode::Lsb => {
                let a = if (0.3..1.6).contains(&t) { 0.15 } else { 0.0 };
                let p = phase + TAU * 1000.0 * t * if mode == Mode::Usb { 1.0 } else { -1.0 };
                (a * p.cos(), a * p.sin())
            }
            _ => (0.4 * phase.cos(), 0.4 * phase.sin()),
        };
        for component in [i, q] {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let error = ((random >> 32) as u32 as f64 / u32::MAX as f64 - 0.5) * noise;
            values.push(
                (127.5 + 127.5 * (component + error))
                    .round()
                    .clamp(0.0, 255.0) as u8,
            );
        }
    }
    values
}
fn tone(audio: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, p) in audio
        .chunks_exact(2)
        .enumerate()
        .skip(48000 / 2)
        .take(48000 / 2)
    {
        re += f64::from(p[0]) * (TAU * hz * n as f64 / 48000.0).cos();
        im += f64::from(p[0]) * (TAU * hz * n as f64 / 48000.0).sin();
    }
    re.hypot(im) / 24000.0
}
#[test]
fn each_audio_modulator_has_a_main_stage_and_preserves_continuous_tones() {
    for mode in [
        Mode::Wfm,
        Mode::Nfm,
        Mode::Am,
        Mode::Dsb,
        Mode::Usb,
        Mode::Lsb,
        Mode::Cw,
    ] {
        let iq = signal(mode, 0.04);
        let mut on = Receiver::new(config(mode, true)).unwrap();
        let mut off = Receiver::new(config(mode, false)).unwrap();
        let baseline = off.process(&iq).unwrap();
        let output = on.process(&iq).unwrap();
        assert_eq!(on.nr_status().main, NrApplication::Active, "{mode:?}");
        assert_ne!(on.nr_status().side, NrApplication::Active);
        assert!(output.iter().all(|s| s.is_finite()));
        assert!(output.chunks_exact(2).all(|p| p[0] == p[1]));
        let hz = if mode == Mode::Cw { 700.0 } else { 1000.0 };
        let gain = tone(&output, hz) / tone(&baseline, hz);
        assert!(gain > 0.8, "{mode:?}: wanted tone gain {gain}");
        assert!(on.nr_status().delay_seconds > 0.0);
        assert_eq!(off.nr_status().delay_seconds, 0.0);
    }
}
#[test]
fn raw_bypasses_nr_and_reconfiguration_resets_nr_history() {
    let iq = signal(Mode::Raw, 0.04);
    let mut a = Receiver::new(config(Mode::Raw, false)).unwrap();
    let mut b = Receiver::new(config(Mode::Raw, true)).unwrap();
    assert_eq!(a.process(&iq).unwrap(), b.process(&iq).unwrap());
    assert_eq!(b.nr_status().main, NrApplication::Raw);
    let mut receiver = Receiver::new(config(Mode::Am, true)).unwrap();
    receiver.process(&signal(Mode::Am, 0.0)).unwrap();
    assert!(receiver.nr_transitions().count() > 1);
    receiver.configure(config(Mode::Am, true)).unwrap();
    let events: Vec<_> = receiver.nr_transitions().collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].epoch, 1);
    assert!(events[0].previous.is_none());
}
#[test]
fn non_fm_nr_keeps_chunk_state_and_restarts_without_stale_buffers() {
    let iq = signal(Mode::Am, 0.04);
    let mut full = Receiver::new(config(Mode::Am, true)).unwrap();
    let expected = full.process(&iq).unwrap();
    let mut split = Receiver::new(config(Mode::Am, true)).unwrap();
    let mut actual = Vec::new();
    for chunk in iq.chunks(8190) {
        actual.extend(split.process(chunk).unwrap());
    }
    assert_eq!(actual, expected);
    split.configure(config(Mode::Am, true)).unwrap();
    assert_eq!(split.process(&iq).unwrap(), expected);
}

#[test]
fn first_reconstructed_context_belongs_to_the_current_receiver_epoch() {
    let mut receiver = Receiver::new(config(Mode::Nfm, true)).unwrap();
    receiver.configure(config(Mode::Nfm, true)).unwrap();
    let iq = signal(Mode::Nfm, 0.04);
    for pair in iq.chunks_exact(2) {
        receiver.process(pair).unwrap();
        if let Some(context) = receiver.signal_observations().audio {
            assert_eq!(context.source.epoch, 1);
            assert!(context.source.rate > 0.0);
            return;
        }
    }
    panic!("Expected audio context after the reconstruction delay");
}

#[test]
fn main_nr_reduces_noise_in_program_pauses() {
    for mode in [
        Mode::Wfm,
        Mode::Nfm,
        Mode::Am,
        Mode::Dsb,
        Mode::Usb,
        Mode::Lsb,
    ] {
        let iq = signal(mode, 0.12);
        let mut rms = [0.0; 2];
        for (i, enabled) in [false, true].into_iter().enumerate() {
            let pcm = Receiver::new(config(mode, enabled))
                .unwrap()
                .process(&iq)
                .unwrap();
            let tail = &pcm[pcm.len() - 9600..];
            rms[i] = (tail.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / tail.len() as f64)
                .sqrt();
        }
        assert!(rms[1] < rms[0] * 0.8, "{mode:?}: NR OFF/ON RMS {rms:?}");
    }
}
