use crate::SignalObservations;
use crate::filters::lowpass;
use crate::nr_parameters::blanker;
use num_complex::Complex32;
use std::f32::consts::TAU;

#[derive(Default)]
pub struct IqCorrection {
    dc: Complex32,
    power: [f32; 3],
}
impl IqCorrection {
    pub fn push(&mut self, raw: Complex32) -> Complex32 {
        self.dc += 0.00001 * (raw - self.dc);
        let sample = raw - self.dc;
        for (power, value) in self.power.iter_mut().zip([
            sample.re * sample.re,
            sample.im * sample.im,
            sample.re * sample.im,
        ]) {
            *power += 0.00001 * (value - *power);
        }
        let cross = (self.power[2] / self.power[0].max(1e-6)).clamp(-0.4, 0.4);
        let gain = (self.power[0] / (self.power[1] - cross * self.power[2]).max(1e-6))
            .sqrt()
            .clamp(0.8, 1.25);
        Complex32::new(sample.re, (sample.im - cross * sample.re) * gain)
    }
}

pub struct Sideband {
    taps: Vec<Complex32>,
    history: Vec<Complex32>,
    cursor: usize,
}
impl Sideband {
    pub fn new(rate: f32, bandwidth: f32, upper: bool) -> Self {
        let center = (bandwidth + 100.0) * 0.5 * if upper { 1.0 } else { -1.0 };
        let taps = lowpass(255, (bandwidth - 100.0) * 0.5, rate)
            .into_iter()
            .enumerate()
            .map(|(n, tap)| Complex32::from_polar(tap, TAU * center * (n as f32 - 127.0) / rate))
            .collect();
        Self {
            taps,
            history: vec![Complex32::default(); 255],
            cursor: 0,
        }
    }
    pub fn push(&mut self, sample: Complex32) -> Complex32 {
        self.history[self.cursor] = sample;
        let mut output = Complex32::default();
        let mut index = self.cursor;
        for tap in &self.taps {
            output += self.history[index] * tap;
            index = if index == 0 {
                self.taps.len() - 1
            } else {
                index - 1
            };
        }
        self.cursor = (self.cursor + 1) % self.taps.len();
        output
    }
}

pub struct NoiseBlanker {
    power: f32,
    previous: Complex32,
}
impl Default for NoiseBlanker {
    fn default() -> Self {
        Self {
            power: blanker::INITIAL_POWER,
            previous: Complex32::default(),
        }
    }
}
impl NoiseBlanker {
    pub fn push(&mut self, sample: Complex32, observations: &SignalObservations) -> Complex32 {
        let power = observations.input_power;
        if power
            > self.power.max(blanker::MIN_TRACKED_POWER) * blanker::IMPULSE_TO_TRACKED_POWER_RATIO
        {
            return self.previous;
        }
        self.power += blanker::POWER_UPDATE_PER_SAMPLE * (power - self.power);
        self.previous = sample;
        sample
    }
}

pub struct AudioFilter {
    hp: f32,
    lp: f32,
    low: [f32; 2],
    high: [f32; 2],
}
impl AudioFilter {
    pub fn new(rate: f32, high_pass: f32, low_pass: f32) -> Self {
        Self {
            hp: if high_pass > 0.0 {
                1.0 - (-TAU * high_pass / rate).exp()
            } else {
                0.0
            },
            lp: if low_pass > 0.0 {
                1.0 - (-TAU * low_pass / rate).exp()
            } else {
                1.0
            },
            low: [0.0; 2],
            high: [0.0; 2],
        }
    }
    pub fn push(&mut self, mut sample: [f32; 2]) -> [f32; 2] {
        for (channel, value) in sample.iter_mut().enumerate() {
            self.high[channel] += self.hp * (*value - self.high[channel]);
            *value -= self.high[channel];
            self.low[channel] += self.lp * (*value - self.low[channel]);
            *value = self.low[channel];
        }
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blanker_suppresses_impulses_and_preserves_the_previous_signal() {
        let mut blanker = NoiseBlanker::default();
        let signal = Complex32::new(0.2, 0.1);
        let evidence = SignalObservations {
            input_power: signal.norm_sqr(),
            ..SignalObservations::default()
        };
        for _ in 0..200 {
            assert_eq!(blanker.push(signal, &evidence), signal);
        }
        let impulse = Complex32::new(5.0, -6.0);
        let impulse_evidence = SignalObservations {
            input_power: impulse.norm_sqr(),
            ..SignalObservations::default()
        };
        assert_eq!(blanker.push(impulse, &impulse_evidence), signal);
        assert_eq!(blanker.push(signal, &evidence), signal);
    }
}
