use super::shape::{fixed_gain, taper, treble_response};
use nr_core::smoothing;
use num_complex::Complex32 as Complex;

const EDGES: [f32; 5] = [300.0, 700.0, 1500.0, 2300.0, 3200.0];
// Relative to pilot power, normalized to the periodogram of the reference
// 4096-point periodic Hann at 48 kHz. Local calibration using synthetic FM.
const Q_REFERENCE: [f32; 4] = [94.0, 90.0, 73.0, 55.0];
const FLOOR: f32 = 1e-15;

#[derive(Clone, Copy, Default)]
struct Power {
    i: f32,
    q: f32,
    mid: f32,
    iq: Complex,
    im: Complex,
}

impl Power {
    fn track(&mut self, i: Complex, q: Complex, mid: Complex, step: f32) {
        self.i += step * (i.norm_sqr() - self.i);
        self.q += step * (q.norm_sqr() - self.q);
        self.mid += step * (mid.norm_sqr() - self.mid);
        self.iq += step * (i * q.conj() - self.iq);
        self.im += step * (i * mid.conj() - self.im);
    }

    fn add(&mut self, other: Self) {
        self.i += other.i;
        self.q += other.q;
        self.mid += other.mid;
        self.iq += other.iq;
        self.im += other.im;
    }

    fn phase_safe_weight(self) -> f32 {
        let relation = (self.i * self.q).max(FLOOR).sqrt();
        let in_phase_leakage = (1.0 - (self.iq.re / relation).abs() / 0.35).clamp(0.0, 1.0);
        let coherent_copy = ((0.9 - self.iq.norm() / relation) / 0.2).clamp(0.0, 1.0);
        let comparable = ((self.q / self.i.max(FLOOR) - 0.4) / 0.2).clamp(0.0, 1.0);
        (self.iq.im / self.q.max(FLOOR)).clamp(-0.65, 0.65)
            * in_phase_leakage
            * coherent_copy
            * comparable
    }

    fn retain_treble(self, mid: Complex, i: Complex) -> Complex {
        let coherent = self.im.norm_sqr() / (self.mid * self.i).max(FLOOR);
        let trust = ((coherent - 0.25) / 0.50).clamp(0.0, 1.0);
        let transfer = self.im / self.mid.max(FLOOR);
        let predicted = mid * transfer * (trust / (transfer.norm() / 1.2).max(1.0));
        let residual = (self.i - trust * self.im.norm_sqr() / self.mid.max(FLOOR)).max(0.0);
        let clean = (residual - 1.3 * self.q).max(0.0);
        let gain = (clean / (clean + self.q).max(FLOOR)).clamp(0.2512, 1.0);
        predicted + gain * (i - predicted)
    }
}

struct Bin {
    hz: f32,
    gain: f32,
    cancellation: f32,
    treble: f32,
    response: f32,
    treble_bins: std::ops::Range<usize>,
}

pub(super) struct Estimator {
    power: Vec<Power>,
    bins: Vec<Bin>,
    step: f32,
    fade: f32,
    strength: f32,
    cuts: [f32; 4],
    normalize: f32,
    ranges: [std::ops::Range<usize>; 4],
}

impl Estimator {
    pub fn new(source: f32, rate: f32, size: usize, limit: f32, taps: &[f32]) -> Self {
        let width = rate / size as f32;
        let end = (limit + 500.0).min(15_500.0);
        let bins = (0..=size / 2)
            .map(|bin| {
                let hz = bin as f32 * width;
                let treble = taper(hz, 7500.0, end);
                let radius = ((24.7 + 0.108 * hz) / (2.0 * width)).round() as usize;
                Bin {
                    hz,
                    gain: fixed_gain(hz),
                    cancellation: taper(hz, 7500.0, end),
                    treble,
                    response: if treble > 0.0 {
                        treble_response(hz, source, taps)
                    } else {
                        1.0
                    },
                    treble_bins: bin.saturating_sub(radius)..(bin + radius + 1).min(size / 2 + 1),
                }
            })
            .collect();
        let edge = |hz: f32| (hz / width).ceil() as usize;
        Self {
            power: vec![Power::default(); size / 2 + 1],
            bins,
            step: smoothing(rate, size / 4, 0.55),
            fade: smoothing(rate, size / 4, 0.60),
            strength: 0.0,
            cuts: [0.0; 4],
            normalize: 4096.0 / size as f32 * (48_000.0 / rate) * 0.75,
            ranges: std::array::from_fn(|index| edge(EDGES[index])..edge(EDGES[index + 1])),
        }
    }

    pub fn reset(&mut self) {
        self.power.fill(Power::default());
        self.strength = 0.0;
        self.cuts = [0.0; 4];
    }

    pub fn correction(
        &mut self,
        output: &mut [Complex],
        i: &[Complex],
        q: &[Complex],
        mid: &[Complex],
        pilot_power: f32,
    ) -> bool {
        for (bin, power) in self.power.iter_mut().enumerate() {
            power.track(i[bin], q[bin], mid[bin], self.step);
        }

        let mut excess = [0.0f32; 4];
        for (band, range) in self.ranges.iter().enumerate() {
            let power = self.sum(range.clone());
            let leakage = power.iq.re.abs() / (power.i * power.q).max(FLOOR).sqrt();
            if leakage < 0.45 {
                let normalized =
                    self.normalize * power.q / (range.len() as f32 * pilot_power.max(FLOOR));
                excess[band] = normalized / Q_REFERENCE[band];
            }
            let target = 4.5 * (excess[band].max(FLOOR).log10() / 0.6).clamp(0.0, 1.0);
            self.cuts[band] += self.fade * (target - self.cuts[band]);
        }
        excess.sort_unstable_by(f32::total_cmp);
        let target = ((excess[1] - 1.3) / 3.0).clamp(0.0, 1.0);
        self.strength += self.fade * (target - self.strength);
        if self.strength < 0.001 {
            return false;
        }

        let size = output.len();
        for (k, bin) in self.bins.iter().enumerate() {
            let mut cut = self.cuts[0];
            for (edge, next) in EDGES[1..4].iter().zip(&self.cuts[1..]) {
                cut += ((bin.hz - edge + 70.0) / 140.0).clamp(0.0, 1.0) * (next - cut);
            }
            let middle = (bin.hz - 300.0).min(3200.0 - bin.hz);
            let middle = (middle / 50.0).clamp(0.0, 1.0);
            let smooth = middle * middle * (3.0 - 2.0 * middle);
            let gain = bin.gain * 10.0_f32.powf(-cut * smooth / 20.0);
            let mut side = i[k];
            if bin.cancellation > 0.0 {
                let neighborhood = self.sum(k.saturating_sub(1)..(k + 2).min(self.bins.len()));
                side -= Complex::I * q[k] * (bin.cancellation * neighborhood.phase_safe_weight());
            }
            let reference = side * gain;
            let wanted = if bin.treble > 0.0 {
                self.sum(bin.treble_bins.clone())
                    .retain_treble(mid[k], side)
                    * bin.response
            } else {
                reference
            };
            let preferred = reference + bin.treble * (wanted - reference);
            let coverage = (1.0 - (bin.hz - 15_000.0) / 1000.0).clamp(0.0, 1.0);
            output[k] = self.strength * coverage * (preferred - output[k]);
            if k > 0 && k < size / 2 {
                output[size - k] = output[k].conj();
            }
        }
        true
    }

    fn sum(&self, range: std::ops::Range<usize>) -> Power {
        let mut total = Power::default();
        for power in &self.power[range] {
            total.add(*power);
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadrature_subtraction_rejects_copies_of_the_wanted_signal() {
        for contaminated in [Complex::new(0.6, 0.4), Complex::new(0.0, 0.99)] {
            let estimate = Power {
                i: 1.0,
                q: 1.0,
                iq: contaminated,
                ..Default::default()
            };
            assert!(estimate.phase_safe_weight().abs() < 0.001);
        }
        let asymmetric_noise = Power {
            i: 1.0,
            q: 1.0,
            iq: Complex::new(0.0, -0.45),
            ..Default::default()
        };
        assert!((asymmetric_noise.phase_safe_weight() + 0.45).abs() < 0.001);
    }
}
