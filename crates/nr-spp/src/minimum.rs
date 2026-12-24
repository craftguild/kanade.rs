//! Minimum-statistics noise prior inspired by Martin (2001).
//! https://www.iks.rwth-aachen.de/fileadmin/publications/martin01c.pdf
//! Finite minima, local tonal protection and bootstrap are receiver adaptations.
use nr_core::{
    Domain, EPSILON, Frame, Geometry, NOISE, POWER, Signal, Specification, Stage, smoothing,
};

pub struct MinimumStatistics {
    geometry: Geometry,
    limit: usize,
    smooth: Vec<f32>,
    minima: Vec<Vec<f32>>,
    cursor: usize,
    elapsed: usize,
    period: usize,
    step: f32,
    frames: usize,
}
impl MinimumStatistics {
    pub fn new(rate: f32, size: usize, hop: usize, limit_hz: f32) -> Self {
        let count = size / 2 + 1;
        Self {
            geometry: Geometry::spectral(rate, size, hop),
            limit: ((limit_hz * size as f32 / rate).floor() as usize).min(size / 2),
            smooth: vec![0.0; count],
            minima: vec![vec![f32::INFINITY; count]; 8],
            cursor: 0,
            elapsed: 0,
            period: (rate * 0.2 / hop as f32).round().max(1.0) as usize,
            step: smoothing(rate, hop, 0.04),
            frames: 0,
        }
    }
}
impl Stage for MinimumStatistics {
    fn geometry(&self) -> Option<Geometry> {
        Some(self.geometry)
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "minimum-statistics-prior",
            domain: Domain::Spectrum,
            requires: 0,
            provides: POWER | NOISE,
            invalidates: 0,
        }
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Spectrum(data) = &mut frame.signal else {
            return;
        };
        self.frames += 1;
        for bin in 0..data.powers.len() {
            let power = data.bins[bin].norm_sqr().max(EPSILON);
            data.current_powers[bin] = power;
            data.powers[bin] = power;
            self.smooth[bin] = if self.frames == 1 {
                power
            } else {
                self.smooth[bin] + self.step * (power - self.smooth[bin])
            };
            self.minima[self.cursor][bin] = self.minima[self.cursor][bin].min(self.smooth[bin]);
        }
        for bin in 0..data.powers.len() {
            let minimum = self
                .minima
                .iter()
                .map(|x| x[bin])
                .fold(f32::INFINITY, f32::min);
            let mut neighbors = [0.0f32; 8];
            let mut count = 0;
            for other in bin.saturating_sub(5)..=(bin + 5).min(self.limit) {
                if other.abs_diff(bin) <= 1 {
                    continue;
                }
                neighbors[count] = self.smooth[other];
                count += 1;
            }
            neighbors[..count].sort_unstable_by(f32::total_cmp);
            let local = if count > 0 {
                neighbors[count / 2].max(EPSILON)
            } else {
                minimum
            };
            let tonal = self.smooth[bin] > 4.0 * local;
            let prior = if tonal {
                (minimum * 1.5).min(local * 1.5)
            } else {
                minimum * 1.5
            };
            data.reference[bin] = prior.max(EPSILON);
            data.noise[bin] = data.reference[bin];
        }
        self.elapsed += 1;
        if self.elapsed >= self.period {
            self.elapsed = 0;
            self.cursor = (self.cursor + 1) % self.minima.len();
            self.minima[self.cursor].fill(f32::INFINITY);
        }
    }
    fn reset(&mut self) {
        self.smooth.fill(0.0);
        for band in &mut self.minima {
            band.fill(f32::INFINITY);
        }
        self.cursor = 0;
        self.elapsed = 0;
        self.frames = 0;
    }
}
