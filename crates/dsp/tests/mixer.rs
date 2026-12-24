#[path = "../src/mixer.rs"]
mod mixer;

use mixer::Mixer;
use num_complex::{Complex32, Complex64};
use std::f64::consts::TAU;

#[test]
fn translation_preserves_amplitude_and_phase_over_many_normalization_intervals() {
    let rate = 2_000_000.0;
    let input = Complex32::new(0.7, -0.3);
    for offset in [0.0, 500_000.0, -500_000.0, 325_123.5, -891_234.25] {
        let mut mixer = Mixer::new(offset, rate);
        for index in 0..327_681 {
            let actual = mixer.push(input);
            let angle = -TAU * offset as f64 * index as f64 / rate as f64;
            let expected = Complex64::new(input.re as f64, input.im as f64)
                * Complex64::from_polar(1.0, angle);
            assert!(
                (actual.re as f64 - expected.re).abs() < 2e-6
                    && (actual.im as f64 - expected.im).abs() < 2e-6,
                "offset {offset}, sample {index}: {actual} != {expected}"
            );
        }
    }
}
