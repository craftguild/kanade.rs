use crate::{audio::Audio, metrics::Measurement};
use rustfft::{FftPlanner, num_complex::Complex64};
use serde::Serialize;
use std::{f64::consts::TAU, ops::Range};

#[derive(Clone, Debug, Serialize)]
pub struct QuietComponent {
    pub baseline_rms: Measurement,
    pub processed_rms: Measurement,
    pub baseline_kurtosis: Measurement,
    pub processed_kurtosis: Measurement,
    pub kurtosis_ratio: Measurement,
    pub baseline_power_cv: Measurement,
    pub processed_power_cv: Measurement,
    pub baseline_psd: Vec<f64>,
    pub processed_psd: Vec<f64>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Artifacts {
    pub quiet_frames: usize,
    pub psd_bin_hz: f64,
    pub mid: QuietComponent,
    pub side: QuietComponent,
    pub baseline_tail_rms: [Measurement; 2],
    pub processed_tail_rms: [Measurement; 2],
}
pub(crate) fn measure(
    reference: &Audio,
    baseline: &Audio,
    processed: &Audio,
    active: [f64; 2],
    coverage: Range<usize>,
) -> Artifacts {
    let rate = f64::from(reference.sample_rate);
    let frames = reference.frames();
    let mut quiet = Vec::new();
    let first = ((rate * 0.1) as usize).max(coverage.start);
    let before = (((active[0] - 0.05).max(0.0) * rate) as usize).min(coverage.end);
    if before > first {
        quiet.push(first..before.min(frames));
    }
    let after = (((active[1] + 0.2) * rate) as usize).max(coverage.start);
    let last = frames
        .saturating_sub((rate * 0.05) as usize)
        .min(coverage.end);
    if after < last {
        quiet.push(after..last);
    }
    let a = statistics(reference, baseline, &quiet);
    let b = statistics(reference, processed, &quiet);
    let component = |c: usize| {
        let ka = kurtosis(&a, c, &a);
        let kb = kurtosis(&b, c, &a);
        let kurtosis_ratio = match (ka.value, kb.value) {
            (Some(x), Some(y)) if x > 0.0 => Measurement::value(y / x),
            _ => Measurement::na("insufficient quiet spectral power"),
        };
        QuietComponent {
            baseline_rms: a.rms(c),
            processed_rms: b.rms(c),
            baseline_kurtosis: ka,
            processed_kurtosis: kb,
            kurtosis_ratio,
            baseline_power_cv: a.cv(c),
            processed_power_cv: b.cv(c),
            baseline_psd: a.psd(c),
            processed_psd: b.psd(c),
        }
    };
    let tail =
        ((active[1] + 0.02) * rate) as usize..(((active[1] + 0.2) * rate) as usize).min(frames);
    let tail_measure = |audio| {
        if !tail.is_empty() && (tail.start < coverage.start || tail.end > coverage.end) {
            std::array::from_fn(|_| {
                Measurement::na("processed audio does not cover the tail interval")
            })
        } else {
            tail_rms(reference, audio, tail.clone())
        }
    };
    Artifacts {
        quiet_frames: a.samples,
        psd_bin_hz: rate / 1024.0,
        mid: component(0),
        side: component(1),
        baseline_tail_rms: tail_measure(baseline),
        processed_tail_rms: tail_measure(processed),
    }
}
struct Statistics {
    samples: usize,
    square: [f64; 2],
    fft_frames: usize,
    psd: [Vec<f64>; 2],
    p2: [Vec<f64>; 2],
    p4: [Vec<f64>; 2],
    cvs: [Vec<f64>; 2],
}
impl Statistics {
    fn rms(&self, c: usize) -> Measurement {
        if self.samples == 0 {
            Measurement::na("no known quiet interval")
        } else {
            Measurement::value((self.square[c] / self.samples as f64).sqrt())
        }
    }
    fn cv(&self, c: usize) -> Measurement {
        if self.cvs[c].is_empty() {
            Measurement::na("no quiet power windows")
        } else {
            Measurement::value(self.cvs[c].iter().sum::<f64>() / self.cvs[c].len() as f64)
        }
    }
    fn psd(&self, c: usize) -> Vec<f64> {
        self.psd[c]
            .iter()
            .map(|x| x / self.fft_frames.max(1) as f64)
            .collect()
    }
}
fn residual(reference: &Audio, observed: &Audio, n: usize) -> [f64; 2] {
    let a = reference.frame(n);
    let b = observed.frame(n);
    [
        (b[0] + b[1] - a[0] - a[1]) * 0.5,
        (b[0] - b[1] - a[0] + a[1]) * 0.5,
    ]
}
fn statistics(reference: &Audio, observed: &Audio, quiet: &[Range<usize>]) -> Statistics {
    const SIZE: usize = 1024;
    let count = (15_000.0 * SIZE as f64 / f64::from(reference.sample_rate)).floor() as usize + 1;
    let zeros = || std::array::from_fn(|_| vec![0.0; count]);
    let mut stats = Statistics {
        samples: 0,
        square: [0.0; 2],
        fft_frames: 0,
        psd: zeros(),
        p2: zeros(),
        p4: zeros(),
        cvs: [vec![], vec![]],
    };
    let fft = FftPlanner::new().plan_fft_forward(SIZE);
    let window: Vec<_> = (0..SIZE)
        .map(|n| 0.5 - 0.5 * (TAU * n as f64 / SIZE as f64).cos())
        .collect();
    let scale =
        2.0 / (f64::from(reference.sample_rate) * window.iter().map(|x| x * x).sum::<f64>());
    for range in quiet {
        for n in range.clone() {
            let r = residual(reference, observed, n);
            for (c, value) in r.iter().enumerate() {
                stats.square[c] += value * value;
            }
            stats.samples += 1;
        }
        let block = (reference.sample_rate / 100) as usize;
        for c in 0..2 {
            let powers: Vec<_> = (range.start..range.end)
                .step_by(block)
                .filter(|n| n + block <= range.end)
                .map(|start| {
                    (start..start + block)
                        .map(|n| residual(reference, observed, n)[c].powi(2))
                        .sum::<f64>()
                        / block as f64
                })
                .collect();
            if powers.len() >= 2 {
                let mean = powers.iter().sum::<f64>() / powers.len() as f64;
                if mean > 1e-30 {
                    stats.cvs[c].push(
                        (powers.iter().map(|x| (x - mean).powi(2)).sum::<f64>()
                            / powers.len() as f64)
                            .sqrt()
                            / mean,
                    );
                }
            }
        }
        for start in (range.start..range.end.saturating_sub(SIZE) + 1).step_by(SIZE / 2) {
            if start + SIZE > range.end {
                break;
            }
            for c in 0..2 {
                let mut bins: Vec<_> = (0..SIZE)
                    .map(|n| {
                        Complex64::new(residual(reference, observed, start + n)[c] * window[n], 0.0)
                    })
                    .collect();
                fft.process(&mut bins);
                for (bin, value) in bins.iter().enumerate().take(count) {
                    let p = value.norm_sqr() * scale * if bin == 0 { 0.5 } else { 1.0 };
                    stats.psd[c][bin] += p;
                    stats.p2[c][bin] += p * p;
                    stats.p4[c][bin] += p.powi(4);
                }
            }
            stats.fft_frames += 1;
        }
    }
    stats
}
fn kurtosis(stats: &Statistics, c: usize, baseline: &Statistics) -> Measurement {
    if stats.fft_frames < 8 {
        return Measurement::na("fewer than eight quiet spectral frames");
    }
    let peak = baseline.psd[c].iter().copied().fold(0.0f64, f64::max);
    let values: Vec<_> = (1..stats.psd[c].len())
        .filter(|bin| baseline.psd[c][*bin] > peak.max(1e-30) * 1e-8 && stats.p2[c][*bin] > 1e-60)
        .map(|bin| stats.fft_frames as f64 * stats.p4[c][bin] / stats.p2[c][bin].powi(2))
        .collect();
    if values.is_empty() {
        Measurement::na("no quiet spectral power")
    } else {
        Measurement::value(values.iter().sum::<f64>() / values.len() as f64)
    }
}
fn tail_rms(reference: &Audio, observed: &Audio, range: Range<usize>) -> [Measurement; 2] {
    std::array::from_fn(|c| {
        if range.is_empty() {
            Measurement::na("no post-program tail interval")
        } else {
            Measurement::value(
                (range
                    .clone()
                    .map(|n| residual(reference, observed, n)[c].powi(2))
                    .sum::<f64>()
                    / range.len() as f64)
                    .sqrt(),
            )
        }
    })
}
