use nr_core::{Domain, Frame, NOISE, POWER, Signal, Specification, Stage};
use num_complex::Complex64;
use std::f64::consts::TAU;

/// Linear audio-path response, including alias folding during resampling.
pub(super) struct AudioPrior {
    pub(super) weights: Vec<[f32; 2]>,
    rate: f32,
    source: f32,
    size: usize,
}

impl AudioPrior {
    pub fn new(
        source: f32,
        rate: f32,
        size: usize,
        taps: &[f32],
        emphasis: f32,
        post: [f32; 2],
    ) -> Self {
        let source = f64::from(source);
        let destination = f64::from(rate);
        // Mean interpolation power across output phases. Integer ratios have
        // exact repeating phases; the finite mean also handles fractional rates.
        let moment = (1..=1024)
            .map(|n| {
                let fraction = (n as f64 * source / destination).fract();
                fraction * (1.0 - fraction)
            })
            .sum::<f64>()
            / 1024.0;
        let bin = |hz: f64| (hz * 4096.0 / source).round();
        let anchor = 4.0
            * (std::f64::consts::PI * ((bin(60_000.0) + bin(74_000.0)) * 0.5).floor() / 4096.0)
                .sin()
                .powi(2);
        let weights = (0..=size / 2)
            .map(|bin| {
                let hz = bin as f64 * destination / size as f64;
                let post_phase = TAU * hz / destination;
                let post_gain = (Complex64::new(1.0, 0.0) - pole(post[0], post_phase)).norm_sqr()
                    * pole(post[1], post_phase).norm_sqr();
                let first = ((-source * 0.5 - hz) / destination).ceil() as i32;
                let last = ((source * 0.5 - hz) / destination).floor() as i32;
                let mut weights = [0.0; 2];
                for alias in first..=last {
                    let frequency = hz + f64::from(alias) * destination;
                    let phase = TAU * frequency / source;
                    let fir: Complex64 = taps
                        .iter()
                        .enumerate()
                        .map(|(n, &tap)| Complex64::from_polar(f64::from(tap), -phase * n as f64))
                        .sum();
                    let interpolation = 1.0 - 2.0 * moment * (1.0 - phase.cos());
                    let power = fir.norm_sqr()
                        * pole(emphasis, phase).norm_sqr()
                        * interpolation
                        * post_gain;
                    let shape = 4.0 * (phase * 0.5).sin().powi(2);
                    weights[0] += power * shape;
                    weights[1] += power * (1.0 - shape / anchor.max(1e-12)).max(0.0);
                }
                // One-sided PSD -> unnormalized square-root-Hann periodogram.
                weights.map(|w| (w * destination * size as f64 * 0.25) as f32)
            })
            .collect();
        Self {
            weights,
            rate,
            size,
            source: source as f32,
        }
    }
}

fn pole(alpha: f32, phase: f64) -> Complex64 {
    if alpha == 0.0 {
        return Complex64::default();
    }
    Complex64::new(f64::from(alpha), 0.0)
        / (Complex64::new(1.0, 0.0) - Complex64::from_polar(1.0 - f64::from(alpha), -phase))
}

impl Stage for AudioPrior {
    fn specification(&self) -> Specification {
        Specification {
            id: "aligned-audio-noise-prior",
            domain: Domain::Spectrum,
            requires: POWER | NOISE,
            provides: NOISE,
            invalidates: 0,
        }
    }
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(nr_core::Geometry::spectral(
            self.rate,
            self.size,
            self.size / 4,
        ))
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        let Some(context) = frame.observations.audio else {
            return;
        };
        let Some(prior) = context.noise.filter(|p| p.matches(context.source)) else {
            return;
        };
        if context.source.epoch != frame.stamp.epoch
            || context.audio_rate != frame.stamp.rate
            || context.source.rate != self.source
        {
            return;
        }
        let Signal::Spectrum(data) = &mut frame.signal else {
            return;
        };
        for (bin, weights) in self.weights.iter().enumerate() {
            let noise = (weights[0] * prior.slope + weights[1] * prior.flat).max(nr_core::EPSILON);
            data.reference[bin] = noise;
            data.noise[bin] = noise;
        }
    }
    fn reset(&mut self) {}
}
