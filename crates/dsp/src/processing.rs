use crate::filters::lowpass;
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

pub struct AudioFilter {
    hp: f32,
    lp: f32,
    low: [f32; 2],
    high: [f32; 2],
}
impl AudioFilter {
    pub(crate) fn coefficients(&self) -> [f32; 2] {
        [self.hp, self.lp]
    }
    pub fn new(rate: f32, high_pass: f32, low_pass: f32) -> Self {
        Self::from_coefficients([
            if high_pass > 0.0 {
                1.0 - (-TAU * high_pass / rate).exp()
            } else {
                0.0
            },
            if low_pass > 0.0 {
                1.0 - (-TAU * low_pass / rate).exp()
            } else {
                1.0
            },
        ])
    }
    pub(crate) fn from_coefficients([hp, lp]: [f32; 2]) -> Self {
        Self {
            hp,
            lp,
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
