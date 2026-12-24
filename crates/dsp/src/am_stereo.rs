//! C-QUAM recovery with envelope-compatible mono and a 25 Hz stereo identifier.
//! Signal equations: ISED BTS-1-1, sections 3.4 and 3.7.
use crate::AudioMode;
use num_complex::{Complex32, Complex64};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AmStereoObservation {
    pub carrier_locked: bool,
    pub pilot_amplitude: f32,
    pub confidence: f32,
    pub locked: bool,
}

pub(crate) struct AmStereo {
    rate: f64,
    phase: f64,
    frequency: f64,
    rotation: Complex64,
    carrier: Complex64,
    envelope: f64,
    error: f64,
    pilot_phase: f64,
    pilot: Complex64,
    elapsed: u64,
    qualified: u64,
    blend: f64,
    notch: Notch,
    observed: AmStereoObservation,
}
impl AmStereo {
    pub fn new(rate: f32) -> Self {
        Self {
            rate: f64::from(rate),
            phase: 0.0,
            frequency: 0.0,
            rotation: Complex64::new(1.0, 0.0),
            carrier: Complex64::default(),
            envelope: 0.0,
            error: 0.0,
            pilot_phase: 0.0,
            pilot: Complex64::default(),
            elapsed: 0,
            qualified: 0,
            blend: 0.0,
            notch: Notch::new(f64::from(rate)),
            observed: AmStereoObservation::default(),
        }
    }
    fn alpha(&self, seconds: f64) -> f64 {
        1.0 - (-1.0 / (self.rate * seconds)).exp()
    }

    /// Observe pre-NR I/Q regardless of the selected audio mode.
    pub fn observe(&mut self, sample: Complex32) {
        self.rotation = Complex64::from_polar(1.0, -self.phase);
        let rotated = Complex64::new(f64::from(sample.re), f64::from(sample.im)) * self.rotation;
        let envelope = rotated.norm();
        self.envelope += self.alpha(0.04) * (envelope - self.envelope);
        self.carrier += self.alpha(0.06) * (rotated - self.carrier);
        let error = if envelope > 1e-9 { rotated.arg() } else { 0.0 };
        self.error += self.alpha(0.04) * (error - self.error);
        // Second-order carrier loop; the audio and identifier are above its bandwidth.
        let w = TAU * 2.0 / self.rate;
        self.frequency = (self.frequency + w * w * error)
            .clamp(-TAU * 200.0 / self.rate, TAU * 200.0 / self.rate);
        self.phase = (self.phase + self.frequency + 2.0 * 0.707 * w * error).rem_euclid(TAU);
        self.elapsed += 1;
        let carrier_locked = self.elapsed as f64 > self.rate * 0.2
            && self.envelope > 1e-7
            && self.carrier.re > self.envelope * 0.3
            && self.error.abs() < 0.12;
        let q = corrected(rotated).unwrap_or(0.0) / self.envelope.max(1e-9);
        let mixer = Complex64::from_polar(2.0, -self.pilot_phase);
        self.pilot += self.alpha(0.08) * (mixer * q - self.pilot);
        self.pilot_phase = (self.pilot_phase + TAU * 25.0 / self.rate).rem_euclid(TAU);
        let amplitude = self.pilot.norm();
        let threshold = if self.observed.locked { 0.005 } else { 0.012 };
        if carrier_locked && amplitude >= threshold {
            self.qualified += 1;
        } else {
            self.qualified = 0;
        }
        let locked = carrier_locked && self.qualified as f64 >= self.rate * 0.28;
        self.observed = AmStereoObservation {
            carrier_locked,
            pilot_amplitude: amplitude as f32,
            confidence: ((amplitude - 0.005) / 0.03).clamp(0.0, 1.0) as f32,
            locked,
        };
    }
    pub fn components(&mut self, sample: Complex32, mono: f32) -> [f32; 2] {
        let rotated = Complex64::new(f64::from(sample.re), f64::from(sample.im)) * self.rotation;
        let q = corrected(rotated).unwrap_or(0.0);
        [mono, self.notch.push(q) as f32]
    }
    pub fn blend(&mut self, mode: AudioMode) -> f32 {
        let target = if self.observed.carrier_locked {
            match mode {
                AudioMode::Mono => 0.0,
                AudioMode::Auto if self.observed.locked => f64::from(self.observed.confidence),
                AudioMode::ForceStereo => 1.0,
                _ => 0.0,
            }
        } else {
            0.0
        };
        self.blend += self.alpha(0.03) * (target - self.blend);
        self.blend as f32
    }
    pub fn decode(&mut self, sample: Complex32, mono: f32, mode: AudioMode) -> [f32; 2] {
        let rotated = Complex64::new(f64::from(sample.re), f64::from(sample.im)) * self.rotation;
        let difference = self.notch.push(corrected(rotated).unwrap_or(0.0));
        self.blend(mode);
        // Apply the stereo blend in f64 before reducing the difference to f32.
        let side = (difference * self.blend) as f32;
        [mono + side, mono - side]
    }
    pub fn observation(&self) -> AmStereoObservation {
        self.observed
    }
    pub fn audible(&self, mode: AudioMode) -> bool {
        self.observed.carrier_locked
            && match mode {
                AudioMode::Mono => false,
                AudioMode::Auto => self.observed.locked,
                AudioMode::ForceStereo => true,
            }
    }
}
fn corrected(value: Complex64) -> Option<f64> {
    let envelope = value.norm();
    (envelope > 1e-9 && value.re > envelope * 0.08).then(|| envelope * value.im / value.re)
}

struct Notch {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}
impl Notch {
    fn new(rate: f64) -> Self {
        let w = TAU * 25.0 / rate;
        let alpha = w.sin() / 20.0;
        let scale = 1.0 / (1.0 + alpha);
        Self {
            b: [scale, -2.0 * w.cos() * scale, scale],
            a: [-2.0 * w.cos() * scale, (1.0 - alpha) * scale],
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }
    fn push(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}
