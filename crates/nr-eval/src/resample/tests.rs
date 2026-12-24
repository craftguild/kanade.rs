use super::*;
use num_complex::Complex64;

fn scalar(kernel: &Kernel, input: &[Complex32], position: f64) -> Complex32 {
    let (start, weights) = kernel.parts(position);
    let mut sum = Complex64::default();
    for (n, weight) in weights.iter().enumerate() {
        let index = start + n as isize;
        if index >= 0 && (index as usize) < input.len() {
            sum += Complex64::new(
                f64::from(input[index as usize].re),
                f64::from(input[index as usize].im),
            ) * weight;
        }
    }
    Complex32::new(sum.re as f32, sum.im as f32)
}

#[test]
fn interpolation_matches_zero_extended_scalar_convolution_at_edges_and_inside() {
    for (source, destination) in [
        (300000, 2400000),
        (48000, 300000),
        (48000, 48000),
        (300000, 48000),
    ] {
        let kernel = Kernel::new(source, destination);
        for length in [0, 1, 2, 31, 63, 64, 65, 128] {
            let input: Vec<_> = (0..length)
                .map(|n| Complex32::new((n as f32 * 0.13).sin(), (n as f32 * 0.27).cos()))
                .collect();
            for step in -512..=(length + 64) * 8 {
                let position = f64::from(step) / 8.0;
                let actual = kernel.complex(&input, position);
                let expected = scalar(&kernel, &input, position);
                assert_eq!(
                    [actual.re.to_bits(), actual.im.to_bits()],
                    [expected.re.to_bits(), expected.im.to_bits()],
                    "{source}/{destination}, len={length}, pos={position}"
                );
            }
        }
    }
}
