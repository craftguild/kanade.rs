use crate::{
    audio::Audio,
    config::{GenerateOptions, Modulation},
    spectra,
    stereo::StereoSchedule,
};
use num_complex::Complex32;
use std::f64::consts::TAU;

pub(super) fn modulate(
    audio: &Audio,
    options: &GenerateOptions,
    rate: u32,
    schedule: Option<&StereoSchedule>,
) -> Vec<Complex32> {
    let mono: Vec<_> = audio
        .samples
        .chunks_exact(usize::from(audio.channels))
        .map(|s| s[0])
        .collect();
    match options.mode {
        Modulation::Usb => spectra::analytic(&mono, false),
        Modulation::Lsb => spectra::analytic(&mono, true),
        _ => {
            let mut phase = 0.0;
            (0..audio.frames())
                .map(|n| {
                    let [left, right] = audio.frame(n);
                    let t = n as f64 / f64::from(rate);
                    match options.mode {
                        Modulation::Am if audio.channels == 1 && !options.pilot_enabled(1) => {
                            Complex32::new((1.0 + f64::from(options.am_depth) * left) as f32, 0.0)
                        }
                        Modulation::Am => {
                            let [side, pilot] = schedule.map_or([1.0; 2], |x| x.gains_at(t));
                            let envelope = 1.0 + f64::from(options.am_depth) * (left + right) * 0.5;
                            let difference =
                                f64::from(options.am_depth) * (left - right) * 0.5 * side
                                    + if options.pilot_enabled(audio.channels) {
                                        0.05 * pilot * (TAU * 25.0 * t).sin()
                                    } else {
                                        0.0
                                    };
                            let angle = difference.atan2(envelope);
                            Complex32::new(
                                (envelope * angle.cos()) as f32,
                                (envelope * angle.sin()) as f32,
                            )
                        }
                        Modulation::Dsb => Complex32::new(left as f32, 0.0),
                        _ => {
                            let multiplex = if options.mode == Modulation::Wfm {
                                let pilot = TAU * 19_000.0 * t;
                                let [side_gain, pilot_gain] =
                                    schedule.map_or([1.0; 2], |x| x.gains_at(t));
                                (left + right) * 0.5
                                    + (left - right) * 0.5 * (2.0 * pilot).sin() * side_gain
                                    + if options.pilot_enabled(audio.channels) {
                                        0.1 * pilot.sin() * pilot_gain
                                    } else {
                                        0.0
                                    }
                            } else {
                                left
                            };
                            phase = (phase
                                + TAU * f64::from(options.deviation_hz) * multiplex
                                    / f64::from(rate))
                            .rem_euclid(TAU);
                            Complex32::new(phase.cos() as f32, phase.sin() as f32)
                        }
                    }
                })
                .collect()
        }
    }
}
