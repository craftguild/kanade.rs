use crate::audio::Audio;
use num_complex::Complex64;
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Measurement {
    pub value: Option<f64>,
    pub reason: Option<String>,
}
impl Measurement {
    pub fn value(value: f64) -> Self {
        if value.is_finite() {
            Self {
                value: Some(value),
                reason: None,
            }
        } else {
            Self::na("non-finite result")
        }
    }
    pub fn na(reason: &str) -> Self {
        Self {
            value: None,
            reason: Some(reason.into()),
        }
    }
    pub fn ratio_db(signal: f64, error: f64) -> Self {
        if signal <= 1e-30 {
            Self::na("no reference signal")
        } else if error <= 1e-30 {
            Self::na("zero error; ratio is unbounded")
        } else {
            Self::value(10.0 * (signal / error).log10())
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Component {
    pub reference_rms: f64,
    pub output_rms: f64,
    pub reference_error_rms: f64,
    pub reference_sdr_db: Measurement,
    pub gain: Measurement,
    pub phase_degrees: Measurement,
    pub residual_rms: Measurement,
    pub coherent_signal_residual_db: Measurement,
}
#[derive(Clone, Debug, Serialize)]
pub struct Measures {
    pub mid: Component,
    pub side: Component,
    pub mid_to_side: Measurement,
    pub side_to_mid: Measurement,
    pub relative_side_gain: Measurement,
    pub side_polarity_reversed: bool,
    pub mono_collapse: bool,
}

pub(crate) fn components(frame: [f64; 2]) -> [Complex64; 2] {
    [
        Complex64::new((frame[0] + frame[1]) * 0.5, 0.0),
        Complex64::new((frame[0] - frame[1]) * 0.5, 0.0),
    ]
}
#[derive(Clone, Default)]
pub(crate) struct CrossPower {
    xx: [[Complex64; 2]; 2],
    xy: [[Complex64; 2]; 2],
    yy: [f64; 2],
    count: usize,
    reference_floor: f64,
}
impl CrossPower {
    pub fn push(&mut self, x: [Complex64; 2], y: [Complex64; 2]) {
        for i in 0..2 {
            self.yy[i] += y[i].norm_sqr();
            for j in 0..2 {
                self.xx[i][j] += x[i].conj() * x[j];
                self.xy[i][j] += x[i].conj() * y[j];
            }
        }
        self.count += 1;
    }
    fn coefficient(&self, input: usize, output: usize) -> Option<Complex64> {
        let a = self.xx[input][input].re;
        let b = self.xx[1 - input][1 - input].re;
        let floor = ((a + b).max(1e-20) * 1e-10).max(self.reference_floor);
        if a <= floor {
            return None;
        }
        if b <= floor {
            return Some(self.xy[input][output] / a);
        }
        let determinant = a * b - self.xx[input][1 - input].norm_sqr();
        if determinant <= a * b * 1e-7 {
            return None;
        }
        Some(
            (self.xy[input][output] * b - self.xx[input][1 - input] * self.xy[1 - input][output])
                / determinant,
        )
    }
    fn gain(&self, input: usize, output: usize) -> Measurement {
        self.coefficient(input, output).map_or_else(
            || Measurement::na("absent or non-independent reference component"),
            |value| Measurement::value(value.norm()),
        )
    }
    fn component(&self, index: usize, divisor: f64) -> Component {
        let reference = self.xx[index][index].re;
        let error = (self.yy[index] + reference - 2.0 * self.xy[index][index].re).max(0.0);
        let coefficient = self.coefficient(index, index);
        let fitted = (0..2)
            .filter_map(|i| {
                self.coefficient(i, index)
                    .map(|a| (a.conj() * self.xy[i][index]).re)
            })
            .sum::<f64>();
        let residual = (self.yy[index] - fitted).max(0.0);
        let reason = "absent or non-independent reference component";
        Component {
            reference_rms: (reference / divisor).sqrt(),
            output_rms: (self.yy[index] / divisor).sqrt(),
            reference_error_rms: (error / divisor).sqrt(),
            reference_sdr_db: if reference <= self.reference_floor {
                Measurement::na("no reference signal in this band")
            } else {
                Measurement::ratio_db(reference, error)
            },
            gain: coefficient
                .map_or_else(|| Measurement::na(reason), |v| Measurement::value(v.norm())),
            phase_degrees: coefficient.map_or_else(
                || Measurement::na(reason),
                |v| {
                    if v.norm_sqr() <= 1e-30 {
                        Measurement::na("zero gain; phase is undefined")
                    } else {
                        Measurement::value(v.arg().to_degrees())
                    }
                },
            ),
            residual_rms: coefficient.map_or_else(
                || Measurement::na(reason),
                |_| Measurement::value((residual / divisor).sqrt()),
            ),
            coherent_signal_residual_db: coefficient.map_or_else(
                || Measurement::na(reason),
                |a| Measurement::ratio_db(a.norm_sqr() * reference, residual),
            ),
        }
    }
    pub fn measures(&self, divisor: f64) -> Measures {
        let mid = self.component(0, divisor);
        let side = self.component(1, divisor);
        let relative_side_gain = match (mid.gain.value, side.gain.value) {
            (Some(m), Some(s)) if m > 1e-10 => Measurement::value(s / m),
            _ => Measurement::na("no independent mid/side gain ratio"),
        };
        let side_polarity_reversed = self.coefficient(0, 0).is_some_and(|x| x.re > 0.0)
            && self
                .coefficient(1, 1)
                .is_some_and(|x| x.re < 0.0 && x.im.abs() < x.re.abs() * 0.01);
        let mono_collapse = side.reference_rms > 1e-10 && side.output_rms <= 1e-12;
        Measures {
            mid,
            side,
            mid_to_side: self.gain(0, 1),
            side_to_mid: self.gain(1, 0),
            relative_side_gain,
            side_polarity_reversed,
            mono_collapse,
        }
    }
}
pub fn measure(reference: &Audio, observed: &Audio, range: Range<usize>) -> Measures {
    let mut cross = CrossPower::default();
    for n in range {
        cross.push(
            components(reference.frame(n)),
            components(observed.frame(n)),
        );
    }
    cross.measures(cross.count.max(1) as f64)
}

#[derive(Clone, Debug, Serialize)]
pub struct Band {
    pub low_hz: f64,
    pub high_hz: f64,
    pub measures: Measures,
}
pub fn bands(reference: &Audio, observed: &Audio, range: Range<usize>) -> Vec<Band> {
    use rustfft::FftPlanner;
    use std::f64::consts::TAU;
    const SIZE: usize = 1024;
    const EDGES: [f64; 7] = [0.0, 300.0, 1000.0, 3000.0, 6000.0, 10000.0, 15000.0];
    let mut sums: Vec<_> = (0..EDGES.len() - 1)
        .map(|_| CrossPower::default())
        .collect();
    let window: Vec<_> = (0..SIZE)
        .map(|n| 0.5 - 0.5 * (TAU * n as f64 / SIZE as f64).cos())
        .collect();
    let scale = (2.0 / (SIZE as f64 * window.iter().map(|x| x * x).sum::<f64>())).sqrt();
    let fft = FftPlanner::new().plan_fft_forward(SIZE);
    let mut buffers = vec![vec![Complex64::default(); SIZE]; 4];
    let mut frames = 0;
    for start in (range.start..range.end.saturating_sub(SIZE) + 1).step_by(SIZE / 2) {
        if start + SIZE > range.end {
            break;
        }
        for (k, w) in window.iter().enumerate() {
            let x = components(reference.frame(start + k));
            let y = components(observed.frame(start + k));
            for c in 0..2 {
                buffers[c][k] = x[c] * w;
                buffers[c + 2][k] = y[c] * w;
            }
        }
        for buffer in &mut buffers {
            fft.process(buffer);
        }
        for (bin, _) in buffers[0].iter().enumerate().take(SIZE / 2) {
            let hz = bin as f64 * f64::from(reference.sample_rate) / SIZE as f64;
            let Some(band) = EDGES[1..].iter().position(|edge| hz < *edge) else {
                continue;
            };
            let s = if bin == 0 { scale / 2f64.sqrt() } else { scale };
            sums[band].push(
                [buffers[0][bin] * s, buffers[1][bin] * s],
                [buffers[2][bin] * s, buffers[3][bin] * s],
            );
        }
        frames += 1;
    }
    let reference_floor = sums
        .iter()
        .map(|s| s.xx[0][0].re + s.xx[1][1].re)
        .sum::<f64>()
        * 1e-8;
    for sum in &mut sums {
        sum.reference_floor = reference_floor;
    }
    sums.iter()
        .enumerate()
        .map(|(i, sum)| Band {
            low_hz: EDGES[i],
            high_hz: EDGES[i + 1],
            measures: sum.measures(frames.max(1) as f64),
        })
        .collect()
}
