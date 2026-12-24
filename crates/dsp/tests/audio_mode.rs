use kanade_dsp::{
    AudioMode, Config, Mode, Options, Receiver, SidebandDomain, SignalObservations, SquelchMode,
};
use std::f64::consts::TAU;

const RATE: f64 = 1_024_000.0;
const AUDIO: usize = 48_000;

fn config(mode: Mode, audio_mode: AudioMode, reduce: bool) -> Config {
    Config {
        sample_rate: RATE as f32,
        audio_rate: AUDIO as f32,
        offset_hz: 180_000.0,
        bandwidth_hz: if mode.is_wfm() { 200_000.0 } else { 9000.0 },
        mode,
        emphasis_us: 50.0,
        squelch_dbfs: -120.0,
        options: Options {
            audio_mode,
            noise_reduction: reduce,
            iq_correction: false,
            squelch_mode: SquelchMode::Off,
            ..Options::default()
        },
    }
}

fn fm_iq(pilot: f64) -> Vec<u8> {
    let (mut phase, mut iq) = (0.0, Vec::new());
    for n in 0..RATE as usize {
        let t = n as f64 / RATE;
        let mid = 0.1 * (TAU * 1000.0 * t).sin();
        let side = 0.04 * (TAU * 7000.0 * t).sin() + 0.03 * (TAU * 11000.0 * t).sin();
        let mpx =
            mid - side * (TAU * 38000.0 * t + 0.6).sin() + pilot * (TAU * 19000.0 * t + 0.3).cos();
        phase = (phase + TAU * (180000.0 + 75000.0 * mpx) / RATE).rem_euclid(TAU);
        iq.extend([
            (127.5 + 51.0 * phase.cos()).round() as u8,
            (127.5 + 51.0 * phase.sin()).round() as u8,
        ]);
    }
    iq
}

fn energy(pcm: &[f32], side: bool) -> f64 {
    pcm.chunks_exact(2)
        .skip(AUDIO / 2)
        .map(|p| {
            let value = (f64::from(p[0])
                + if side {
                    -f64::from(p[1])
                } else {
                    f64::from(p[1])
                })
                * 0.5;
            value * value
        })
        .sum()
}

#[test]
fn mono_output_keeps_the_same_raw_pilot_and_sideband_observations() {
    let iq = fm_iq(0.1);
    for reduce in [false, true] {
        let mut reference = None;
        for audio_mode in [AudioMode::Auto, AudioMode::Mono, AudioMode::ForceStereo] {
            let mut receiver = Receiver::new(config(Mode::Wfm, audio_mode, reduce)).unwrap();
            let pcm = receiver.process(&iq).unwrap();
            let mut observed = receiver.signal_observations();
            let pilot = observed.pilot.unwrap();
            assert!(pilot.locked && pilot.confidence > 0.8);
            if reduce {
                let bands = observed.sidebands.unwrap();
                assert_eq!(bands.domain, SidebandDomain::FmMultiplex);
                assert!(bands.lower_power > 0.0 && bands.upper_power > 0.0);
                assert!(bands.coherence_power > 0.5);
            }
            // Audio-aligned evidence follows the selected output path's delay.
            observed.audio = None;
            if let Some(before) = reference {
                assert_eq!(observed, before);
            }
            reference = Some(observed);
            if audio_mode == AudioMode::Mono {
                assert!(pcm.chunks_exact(2).all(|p| p[0] == p[1]));
                assert!(!receiver.stereo_locked());
            } else {
                assert!(receiver.stereo_locked() && energy(&pcm, true) > 1e-4);
            }
        }
    }
}

#[test]
fn standard_wfm_nr_consumes_qualified_quadrature_evidence_even_for_mono_output() {
    let mut iq = fm_iq(0.1);
    let mut random = 0x1999_0903u32;
    for value in &mut iq {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        *value = (i32::from(*value) + (random % 7) as i32 - 3).clamp(0, 255) as u8;
    }
    let mut receiver = Receiver::new(config(Mode::Wfm, AudioMode::Mono, true)).unwrap();
    let pcm = receiver.process(&iq).unwrap();
    assert!(pcm.chunks_exact(2).all(|pair| pair[0] == pair[1]));
    let evidence = receiver.signal_observations();
    assert_eq!(
        evidence.quadrature.unwrap().status,
        kanade_dsp::QuadratureStatus::Usable
    );
    assert!(evidence.noise_model.unwrap().quadrature_applied);
    let context = evidence.audio.unwrap();
    assert_eq!(context.audio_rate, AUDIO as f32);
    assert_eq!(context.source.rate, 256_000.0);
    assert!(context.noise.unwrap().matches(context.source));
    assert!(context.source.end_sample < RATE as u64 / 4);
}

#[test]
fn force_keeps_full_difference_while_auto_blends_a_weak_synchronized_pilot() {
    let iq = fm_iq(0.03);
    let mut results = Vec::new();
    for audio_mode in [AudioMode::Auto, AudioMode::ForceStereo] {
        let mut receiver = Receiver::new(config(Mode::Wfm, audio_mode, false)).unwrap();
        let pcm = receiver.process(&iq).unwrap();
        assert!(receiver.signal_observations().pilot.unwrap().locked);
        assert!(receiver.stereo_locked());
        results.push((energy(&pcm, false), energy(&pcm, true)));
    }
    assert!(
        results[1].1 > results[0].1 * 4.0,
        "Force must have a meaningful full-separation policy"
    );
    assert!(
        (results[0].0 / results[1].0 - 1.0).abs() < 0.01,
        "Blending must not change the sum program"
    );
}

#[test]
fn force_does_not_invent_synchronization_from_unpiloted_sidebands() {
    let iq = fm_iq(0.0);
    for reduce in [false, true] {
        let mut receiver =
            Receiver::new(config(Mode::Wfm, AudioMode::ForceStereo, reduce)).unwrap();
        let pcm = receiver.process(&iq).unwrap();
        assert!(!receiver.signal_observations().pilot.unwrap().locked);
        assert!(!receiver.stereo_locked());
        assert!(pcm.chunks_exact(2).all(|p| p[0] == p[1]));
        if reduce {
            assert!(
                receiver
                    .signal_observations()
                    .sidebands
                    .unwrap()
                    .coherence_power
                    > 0.5
            );
        }
    }
}

#[test]
fn am_uses_rf_observations_without_a_fabricated_fm_pilot_and_resets_them() {
    let mut iq = Vec::new();
    for n in 0..RATE as usize / 2 {
        let t = n as f64 / RATE;
        let amplitude =
            0.4 * (1.0 + 0.2 * (TAU * 800.0 * t).sin() + 0.1 * (TAU * 1600.0 * t).sin());
        let phase = TAU * 180000.0 * t + 0.7;
        iq.extend([
            (127.5 + 127.5 * amplitude * phase.cos()).round() as u8,
            (127.5 + 127.5 * amplitude * phase.sin()).round() as u8,
        ]);
    }
    for audio_mode in [AudioMode::Auto, AudioMode::Mono, AudioMode::ForceStereo] {
        let config = config(Mode::Am, audio_mode, true);
        let mut receiver = Receiver::new(config).unwrap();
        let pcm = receiver.process(&iq).unwrap();
        let observed = receiver.signal_observations();
        assert!(observed.pilot.is_none() && observed.input_power > 0.0);
        let bands = observed.sidebands.unwrap();
        assert_eq!(bands.domain, SidebandDomain::RfBaseband);
        assert!(bands.coherence_power > 0.9 && bands.upper_power > 0.0 && bands.lower_power > 0.0);
        assert!(pcm.iter().all(|s| s.is_finite()));
        if audio_mode != AudioMode::ForceStereo {
            assert!(pcm.chunks_exact(2).all(|p| p[0] == p[1]));
        } else {
            assert!(receiver.am_stereo_observation().unwrap().carrier_locked);
            assert!(!receiver.am_stereo_observation().unwrap().locked);
        }
        receiver.configure(config).unwrap();
        assert_eq!(
            receiver.signal_observations(),
            SignalObservations::default()
        );
    }
}
