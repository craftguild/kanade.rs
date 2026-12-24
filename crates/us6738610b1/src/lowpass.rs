use num_complex::Complex32;
use std::f32::consts::TAU;

/// Fixed fourth-order Butterworth response for the 5 kHz observation bandwidth.
#[derive(Clone)]
pub struct Lowpass {
    sections: [Biquad; 2],
}

impl Lowpass {
    pub fn new(rate: f32, cutoff: f32) -> Self {
        Self {
            sections: [
                Biquad::new(rate, cutoff, 0.541_196_1),
                Biquad::new(rate, cutoff, 1.306_563),
            ],
        }
    }

    pub fn push(&mut self, mut sample: f32) -> f32 {
        for section in &mut self.sections {
            sample = section.push(sample);
        }
        sample
    }

    pub fn power_response(&self, hz: f32, rate: f32) -> f32 {
        let z = Complex32::from_polar(1.0, -TAU * hz / rate);
        self.sections
            .iter()
            .map(|s| {
                let numerator = s.b[0] + s.b[1] * z + s.b[2] * z * z;
                let denominator = 1.0 + s.a[0] * z + s.a[1] * z * z;
                (numerator / denominator).norm_sqr()
            })
            .product()
    }
}

#[derive(Clone)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    state: [f32; 2],
}

impl Biquad {
    fn new(rate: f32, cutoff: f32, q: f32) -> Self {
        let (sin, cos) = (TAU * cutoff / rate).sin_cos();
        let alpha = sin / (2.0 * q);
        let norm = 1.0 + alpha;
        Self {
            b: [
                (1.0 - cos) * 0.5 / norm,
                (1.0 - cos) / norm,
                (1.0 - cos) * 0.5 / norm,
            ],
            a: [-2.0 * cos / norm, (1.0 - alpha) / norm],
            state: [0.0; 2],
        }
    }

    fn push(&mut self, input: f32) -> f32 {
        let output = self.b[0] * input + self.state[0];
        self.state[0] = self.b[1] * input - self.a[0] * output + self.state[1];
        self.state[1] = self.b[2] * input - self.a[1] * output;
        output
    }
}
