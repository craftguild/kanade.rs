use nr_core::{
    Domain, Frame, Geometry, NOISE, POWER, PRESENCE, Signal, Specification, SpectralMode, Stage,
    TARGETS, smoothing,
};

/// Apply one spectral effect to the preceding stage's actual signal. Propagate
/// noise and power through the same gain so another effect can follow without
/// accidentally reading the original unprocessed spectrum or stale estimates.
const GAIN_OPEN_SECONDS: f32 = 0.002;
const GAIN_CLOSE_SECONDS: f32 = 0.025;
const PROTECTED_PILOT_BAND_HZ: std::ops::RangeInclusive<f32> = 18_500.0..=19_500.0;

pub struct GainApplication {
    geometry: Geometry,
    gains: Vec<f32>,
    open: f32,
    close: f32,
}

impl GainApplication {
    pub fn new(rate: f32, size: usize, hop: usize) -> Self {
        Self {
            geometry: Geometry::spectral(rate, size, hop),
            gains: vec![1.0; size / 2 + 1],
            open: smoothing(rate, hop, GAIN_OPEN_SECONDS),
            close: smoothing(rate, hop, GAIN_CLOSE_SECONDS),
        }
    }
}

impl Stage for GainApplication {
    fn geometry(&self) -> Option<Geometry> {
        Some(self.geometry)
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "apply-spectral-gain",
            domain: Domain::Spectrum,
            requires: TARGETS | POWER | NOISE,
            provides: POWER | NOISE,
            invalidates: TARGETS | PRESENCE,
        }
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Spectrum(data) = &mut frame.signal else {
            return;
        };
        for bin in 0..self.gains.len() {
            let hz = bin as f32 * self.geometry.rate / self.geometry.size as f32;
            let target =
                if data.mode == SpectralMode::WideMain && PROTECTED_PILOT_BAND_HZ.contains(&hz) {
                    1.0
                } else {
                    data.targets[bin]
                };
            let step = if target > self.gains[bin] {
                self.open
            } else {
                self.close
            };
            self.gains[bin] += step * (target - self.gains[bin]);
            let gain = self.gains[bin];
            data.bins[bin] *= gain;
            if bin > 0 && bin < self.geometry.size / 2 {
                data.bins[self.geometry.size - bin] *= gain;
            }
            let power = gain * gain;
            data.powers[bin] *= power;
            data.current_powers[bin] *= power;
            data.noise[bin] *= power;
            data.reference[bin] *= power;
            data.targets[bin] = 1.0;
            data.presence[bin] = 0.0;
        }
    }
    fn reset(&mut self) {
        self.gains.fill(1.0);
    }
}
