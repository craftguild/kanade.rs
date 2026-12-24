//! FM discriminator noise: finite-difference response and robust band fitting.
//! ITU Handbook on Satellite Communications (2002), section 4.1.3 motivates
//! slope/flat noise; all band selection and limits are receiver adaptations.
#![forbid(unsafe_code)]
mod reference;
use nr_core::{
    Domain, EPSILON, Frame, NOISE, NoiseModelObservation, POWER, QuadratureStatus, Signal,
    Specification, SpectralMode, Stage, TARGETS, smoothing,
};
use std::ops::RangeInclusive;

// Empirical receiver choices; the factor four in the difference response is mathematical.
const REFERENCE_SECONDS: f32 = 0.060;
const MAIN_POWER_SECONDS: f32 = 0.100;
const SIDE_POWER_SECONDS: f32 = 0.025;
const CURRENT_POWER_SECONDS: f32 = 0.002;
const CURRENT_POWER_CAP: f32 = 2.0;
const OCCUPIED_COHERENCE: f32 = 0.0625;
const MIN_Q_CONFIDENCE: f32 = 0.2;
const OVERSUBTRACTION: f32 = 2.0;
const SIDE_OVERSUBTRACTION: f32 = 2.1;
const MIN_AMPLITUDE_GAIN: f32 = 0.12;
const FLAT_MIN_POWER_GAIN: f32 = 0.0625;

pub struct FmModel {
    geometry: nr_core::Geometry,
    slope: f32,
    flat: f32,
    references: [f32; 2],
    work: Vec<f32>,
    high: RangeInclusive<usize>,
    extra: [RangeInclusive<usize>; 2],
    rate: f32,
    noise_step: f32,
    power_step: f32,
    current_step: f32,
    shape: Vec<f32>,
    powers: Vec<f32>,
    current_powers: Vec<f32>,
}

impl FmModel {
    pub fn new(rate: f32, size: usize, hop: usize, mode: SpectralMode) -> Self {
        assert!(
            rate >= if mode == SpectralMode::Narrow {
                16_000.0
            } else {
                164_000.0
            },
            "Reference bands exceed the sample rate"
        );
        let bin = |hz: f32| (hz * size as f32 / rate).round() as usize;
        let high: (f32, f32) = if mode == SpectralMode::Narrow {
            (6000.0, 10_000.0)
        } else {
            (60_000.0, 74_000.0)
        };
        Self {
            geometry: nr_core::Geometry::spectral(rate, size, hop),
            slope: 0.0,
            flat: 0.0,
            references: [0.0; 2],
            work: vec![0.0; size / 2 + 1],
            high: bin(high.0)..=bin(high.1.min(rate * 0.45)),
            extra: [bin(25_000.0)..=bin(33_000.0), bin(43_000.0)..=bin(51_000.0)],
            rate,
            noise_step: smoothing(rate, hop, REFERENCE_SECONDS),
            power_step: smoothing(
                rate,
                hop,
                if mode == SpectralMode::WideMain {
                    MAIN_POWER_SECONDS
                } else {
                    SIDE_POWER_SECONDS
                },
            ),
            current_step: smoothing(rate, hop, CURRENT_POWER_SECONDS),
            shape: (0..=size / 2)
                .map(|bin| {
                    4.0 * (std::f32::consts::PI * bin as f32 / size as f32)
                        .sin()
                        .powi(2)
                })
                .collect(),
            powers: vec![0.0; size / 2 + 1],
            current_powers: vec![0.0; size / 2 + 1],
        }
    }
}

impl Stage for FmModel {
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(self.geometry)
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "fm-discriminator-model",
            domain: Domain::Spectrum,
            requires: 0,
            provides: POWER | NOISE | TARGETS,
            invalidates: 0,
        }
    }

    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Spectrum(data) = &mut frame.signal else {
            return;
        };
        let size = data.bins.len();
        let oversubtraction = if data.mode == SpectralMode::WideSide {
            SIDE_OVERSUBTRACTION
        } else {
            OVERSUBTRACTION
        };
        data.shape.copy_from_slice(&self.shape);
        for (slot, bin) in self.high.clone().enumerate() {
            self.work[slot] = data.bins[bin].norm_sqr() / data.shape[bin].max(EPSILON);
        }
        let count = self.high.clone().count();
        self.work[..count].sort_unstable_by(f32::total_cmp);
        let slope = self.work[count / 2] / std::f32::consts::LN_2;
        self.slope += self.noise_step * (slope - self.slope);
        let anchor = data.shape[(*self.high.start() + *self.high.end()) / 2];
        // Unavailable/occupied references do not measure zero noise. Retain
        // the last qualified prior until another observation can update it.
        let mut flat = self.flat;
        let mut fitted = [0.0; 2];
        let mut occupied = false;
        let mut quadrature_applied = false;
        if data.mode != SpectralMode::Narrow {
            if data.mode == SpectralMode::WideMain {
                reference::observe(data, self.rate, frame.observations);
            }
            occupied = frame
                .observations
                .sidebands
                .is_some_and(|s| s.coherence_power > OCCUPIED_COHERENCE);
            for (index, band) in self.extra.iter().enumerate() {
                let count = band.clone().count();
                for (slot, bin) in band.clone().enumerate() {
                    self.work[slot] = data.bins[bin].norm_sqr();
                }
                self.work[..count].sort_unstable_by(f32::total_cmp);
                let bias: f32 = ((count - count / 2)..=count)
                    .map(|rank| 1.0 / rank as f32)
                    .sum();
                let level = self.work[count / 2] / bias;
                self.references[index] += self.noise_step * (level - self.references[index]);
                let shape = data.shape[(*band.start() + *band.end()) / 2];
                fitted[index] = ((self.references[index] - self.slope * shape)
                    / (1.0 - shape / anchor))
                    .max(0.0);
            }
            if !occupied {
                flat = fitted[0].min(fitted[1]);
            }
            // The US6738610B1 detector supplies a restricted-band variance.
            // Convert time variance to this window's periodogram scale. The
            // response is locally nearly constant around the 38 kHz carrier.
            if let Some(q) = frame
                .observations
                .quadrature
                .filter(|q| q.status == QuadratureStatus::Usable && q.confidence > MIN_Q_CONFIDENCE)
            {
                let bin = data.bin(38_000.0, self.rate);
                let periodogram = q.noise_power * self.rate * size as f32 / (8.0 * q.bandwidth_hz);
                let observed_flat = ((periodogram - self.slope * data.shape[bin])
                    / (1.0 - data.shape[bin] / anchor))
                    .max(0.0);
                flat = (1.0 - q.confidence) * flat + q.confidence * observed_flat;
                quadrature_applied = true;
            }
            flat = flat.min(self.slope * anchor);
        }
        // Each reference already has the physical 60 ms averaging time.
        // A second lowpass biases startup low and can trap SPP in H1.
        self.flat = flat;
        if data.mode == SpectralMode::WideMain {
            frame.observations.noise_model = Some(NoiseModelObservation {
                slope: self.slope,
                flat: self.flat,
                supplementary_flat: fitted,
                occupied,
                quadrature_applied,
                sample: frame.stamp.end_sample,
                fft_size: size,
                rate: self.rate,
            });
        }
        for bin in 0..data.powers.len() {
            let power = data.bins[bin].norm_sqr().max(EPSILON);
            self.powers[bin] += self.power_step * (power - self.powers[bin]);
            self.current_powers[bin] += self.current_step * (power - self.current_powers[bin]);
            self.powers[bin] = self.powers[bin].min(CURRENT_POWER_CAP * self.current_powers[bin]);
            data.powers[bin] = self.powers[bin];
            data.current_powers[bin] = self.current_powers[bin];
            let shaped = self.slope * data.shape[bin];
            let addition = self.flat * (1.0 - data.shape[bin] / anchor).max(0.0);
            data.reference[bin] = (shaped + addition).max(EPSILON);
            data.noise[bin] = data.reference[bin];
            let baseline = (1.0 - oversubtraction * shaped / data.powers[bin].max(EPSILON))
                .clamp(MIN_AMPLITUDE_GAIN, 1.0);
            let soft = (1.0 - oversubtraction * addition / data.powers[bin].max(EPSILON))
                .clamp(FLAT_MIN_POWER_GAIN, 1.0)
                .sqrt();
            data.targets[bin] = (baseline * soft).max(MIN_AMPLITUDE_GAIN);
        }
    }

    fn reset(&mut self) {
        self.slope = 0.0;
        self.flat = 0.0;
        self.references = [0.0; 2];
        self.powers.fill(0.0);
        self.current_powers.fill(0.0);
    }
}
