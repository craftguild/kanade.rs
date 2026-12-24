use crate::resample::Kernel;
use num_complex::Complex32;

pub(super) struct Delay<'a> {
    input: &'a [Complex32],
    kernel: Kernel,
    rate: f64,
}
impl<'a> Delay<'a> {
    pub fn new(input: &'a [Complex32], rate: u32) -> Self {
        Self {
            input,
            kernel: Kernel::new(rate, rate),
            rate: f64::from(rate),
        }
    }
    pub fn at(&self, index: usize, microseconds: f64) -> Complex32 {
        let position = index as f64 - microseconds * 1e-6 * self.rate;
        if (position - position.round()).abs() < 1e-9 {
            let n = position.round() as isize;
            if n < 0 {
                Complex32::default()
            } else {
                self.input.get(n as usize).copied().unwrap_or_default()
            }
        } else {
            self.kernel.complex(self.input, position)
        }
    }
}
