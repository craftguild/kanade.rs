//! Offline stereo audit with known broadband programs, not side-noise energy.
use kanade_dsp::{Config, Mode, Options, Receiver, SquelchMode};
use serde::Serialize;
use std::{
    error::Error,
    f64::consts::{PI, TAU},
};
const AUDIO: f64 = 48_000.0;
const GRID: f64 = 96_000.0;
const SECONDS: f64 = 1.2;
pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Random(u32);
impl Random {
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (f64::from(self.0) + 1.0) / (f64::from(u32::MAX) + 2.0)
    }
    fn normal(&mut self) -> f64 {
        (-2.0 * self.uniform().ln()).sqrt() * (TAU * self.uniform()).cos()
    }
}
pub fn band(seed: u32) -> Vec<f64> {
    let lowpass = |hz: f64| {
        let mut taps: Vec<_> = (0..257)
            .map(|n| {
                let x = n as f64 - 128.0;
                let sinc = if x == 0.0 {
                    2.0 * hz / GRID
                } else {
                    (TAU * hz / GRID * x).sin() / (PI * x)
                };
                sinc * (0.42 - 0.5 * (TAU * n as f64 / 256.0).cos()
                    + 0.08 * (2.0 * TAU * n as f64 / 256.0).cos())
            })
            .collect();
        let sum: f64 = taps.iter().sum();
        for tap in &mut taps {
            *tap /= sum;
        }
        taps
    };
    let taps: Vec<_> = lowpass(8000.0)
        .iter()
        .zip(lowpass(300.0))
        .map(|(a, b)| a - b)
        .collect();
    let mut random = Random(seed);
    let input: Vec<_> = (0..(GRID * SECONDS) as usize + 258)
        .map(|_| random.normal())
        .collect();
    let output: Vec<_> = (257..input.len())
        .map(|n| {
            taps.iter()
                .enumerate()
                .map(|(k, h)| h * input[n - k])
                .sum::<f64>()
        })
        .collect();
    let rms = (output.iter().map(|x| x * x).sum::<f64>() / output.len() as f64).sqrt();
    output.iter().map(|x| x / rms).collect()
}
fn interpolate(program: &[f64], position: f64) -> f64 {
    let index = position as usize;
    let fraction = position - index as f64;
    program[index] + fraction * (program[index + 1] - program[index])
}
pub struct Program {
    pub name: &'static str,
    mid: Vec<f64>,
    side: Vec<f64>,
    pub has_mid: bool,
}
pub fn program(
    name: &'static str,
    mid: &[f64],
    independent: &[f64],
    side_rms: f64,
    delayed: bool,
    has_mid: bool,
) -> Program {
    Program {
        name,
        has_mid,
        mid: mid
            .iter()
            .map(|x| if has_mid { x * 0.08 } else { 0.0 })
            .collect(),
        side: independent
            .iter()
            .enumerate()
            .map(|(n, x)| {
                side_rms
                    * if delayed {
                        mid[n.saturating_sub(48)]
                    } else {
                        *x
                    }
            })
            .collect(),
    }
}
pub fn iq(program: &Program, rate: f64, offset: f64, noise: f64) -> Vec<u8> {
    let mut random = Random(0x8a75_251b);
    let mut phase = 0.0;
    let mut output = Vec::with_capacity((rate * SECONDS) as usize * 2);
    for n in 0..(rate * SECONDS) as usize {
        let t = n as f64 / rate;
        let mid = interpolate(&program.mid, t * GRID);
        let side = interpolate(&program.side, t * GRID);
        let mpx = mid + side * (TAU * 38_000.0 * t).cos() + 0.1 * (TAU * 19_000.0 * t).cos();
        phase = (phase + TAU * (offset + 75_000.0 * mpx) / rate).rem_euclid(TAU);
        for carrier in [phase.cos(), phase.sin()] {
            output.push(
                (127.5 + 127.5 * (0.4 * carrier + noise * random.normal()))
                    .round()
                    .clamp(0.0, 255.0) as u8,
            );
        }
    }
    output
}
pub fn decode(input: &[u8], rate: f64, offset: f64, reduce: bool) -> Result<Vec<[f32; 2]>> {
    let mut receiver = Receiver::new(Config {
        sample_rate: rate as f32,
        audio_rate: AUDIO as f32,
        offset_hz: offset as f32,
        bandwidth_hz: 200_000.0,
        mode: Mode::Wfm,
        emphasis_us: 50.0,
        squelch_dbfs: -120.0,
        options: Options {
            noise_reduction: reduce,
            squelch_mode: SquelchMode::Off,
            ..Options::default()
        },
    })?;
    let pcm = receiver.process(input)?;
    if !receiver.stereo_locked() {
        return Err("Pilot did not lock for audit vector".into());
    }
    Ok(pcm.chunks_exact(2).map(|p| [p[0], p[1]]).collect())
}
pub fn delay(rate: f64) -> f64 {
    let mut intermediate = rate;
    while intermediate / 2.0 >= 256_000.0 {
        intermediate /= 2.0;
    }
    4096.0 * AUDIO / intermediate
}
fn sample(input: &[[f32; 2]], position: f64) -> [f64; 2] {
    let center = position.floor() as isize;
    let mut output = [0.0; 2];
    let mut total = 0.0;
    for delta in -16..=16 {
        let index = center + delta;
        let x = position - index as f64;
        if x.abs() >= 16.0 {
            continue;
        }
        let sinc = if x.abs() < 1e-10 {
            1.0
        } else {
            (PI * x).sin() / (PI * x)
        };
        let weight = sinc * (0.42 + 0.5 * (PI * x / 16.0).cos() + 0.08 * (TAU * x / 16.0).cos());
        total += weight;
        for (channel, value) in output.iter_mut().enumerate() {
            *value += f64::from(input[index as usize][channel]) * weight;
        }
    }
    output.map(|x| x / total)
}
#[derive(Debug, Serialize)]
pub struct Transfer {
    pub mid: Option<f64>,
    pub side: f64,
    pub side_signal_residual_db: f64,
    pub mid_to_side: Option<f64>,
    pub side_to_mid: Option<f64>,
}
pub fn measure(reference: &[[f32; 2]], observed: &[[f32; 2]], lag: f64, has_mid: bool) -> Transfer {
    let mut xx = [[0.0; 2]; 2];
    let mut xy = [[0.0; 2]; 2];
    let mut yy = [0.0; 2];
    let (mut sx, mut sy) = ([0.0; 2], [0.0; 2]);
    let range = 19_200..52_800;
    let count = range.len() as f64;
    for n in range {
        let a = reference[n].map(f64::from);
        let b = sample(observed, n as f64 + lag);
        let x = [(a[0] + a[1]) * 0.5, (a[0] - a[1]) * 0.5];
        let y = [(b[0] + b[1]) * 0.5, (b[0] - b[1]) * 0.5];
        for i in 0..2 {
            sx[i] += x[i];
            sy[i] += y[i];
            yy[i] += y[i] * y[i];
            for j in 0..2 {
                xx[i][j] += x[i] * x[j];
                xy[i][j] += x[i] * y[j];
            }
        }
    }
    for i in 0..2 {
        yy[i] -= sy[i] * sy[i] / count;
        for j in 0..2 {
            xx[i][j] -= sx[i] * sx[j] / count;
            xy[i][j] -= sx[i] * sy[j] / count;
        }
    }
    let signal_residual = |gain: f64| {
        let signal = gain * gain * xx[1][1];
        let residual = yy[1] - 2.0 * gain * xy[1][1] + signal;
        10.0 * (signal.max(1e-20) / residual.max(1e-20)).log10()
    };
    if !has_mid {
        return Transfer {
            mid: None,
            side: xy[1][1] / xx[1][1],
            side_signal_residual_db: signal_residual(xy[1][1] / xx[1][1]),
            mid_to_side: None,
            side_to_mid: None,
        };
    }
    let determinant = xx[0][0] * xx[1][1] - xx[0][1] * xx[1][0];
    assert!(
        determinant > 1e-10,
        "Audit reference must have independent mid/side information"
    );
    let coefficient = |input: usize, output: usize| {
        (xy[input][output] * xx[1 - input][1 - input]
            - xy[1 - input][output] * xx[input][1 - input])
            / determinant
    };
    Transfer {
        mid: Some(coefficient(0, 0)),
        side: coefficient(1, 1),
        side_signal_residual_db: signal_residual(coefficient(1, 1)),
        mid_to_side: Some(coefficient(0, 1)),
        side_to_mid: Some(coefficient(1, 0)),
    }
}
pub fn validate_measurement() {
    let signal = |t: f64| {
        [
            (TAU * 1000.0 * t).sin() * 0.08,
            (TAU * 6000.0 * t).cos() * 0.03,
        ]
    };
    let reference: Vec<_> = (0..57_600)
        .map(|n| {
            let [m, s] = signal(n as f64 / AUDIO);
            [(m + s) as f32, (m - s) as f32]
        })
        .collect();
    for lag in [49.152, 81.92, 96.0, 393.216, 655.36] {
        let observed: Vec<_> = (0..57_600)
            .map(|n| {
                let [m, s] = signal((n as f64 - lag) / AUDIO);
                [(0.8 * m + 0.4 * s) as f32, (0.8 * m - 0.4 * s) as f32]
            })
            .collect();
        let measured = measure(&reference, &observed, lag, true);
        assert!(
            (measured.mid.unwrap() - 0.8).abs() < 0.001 && (measured.side - 0.4).abs() < 0.001,
            "Fractional alignment must recover known gains: {measured:?}"
        );
    }
}
