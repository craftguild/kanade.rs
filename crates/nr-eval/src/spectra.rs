use num_complex::Complex32;
use rustfft::FftPlanner;

pub(crate) fn transform(
    input: &[Complex32],
    operation: impl Fn(usize, usize, &mut Complex32),
) -> Vec<Complex32> {
    let size = input.len().next_power_of_two();
    let mut bins = vec![Complex32::default(); size];
    bins[..input.len()].copy_from_slice(input);
    let mut planner = FftPlanner::new();
    planner.plan_fft_forward(size).process(&mut bins);
    for (bin, value) in bins.iter_mut().enumerate() {
        operation(bin, size, value);
    }
    planner.plan_fft_inverse(size).process(&mut bins);
    bins.truncate(input.len());
    bins.iter_mut().for_each(|x| *x /= size as f32);
    bins
}
pub(crate) fn lowpass(input: &[Complex32], rate: u32, cutoff: f32) -> Vec<Complex32> {
    transform(input, |bin, size, value| {
        let hz = bin.min(size - bin) as f32 * rate as f32 / size as f32;
        let fraction = ((hz / cutoff - 0.9) / 0.1).clamp(0.0, 1.0);
        *value *= 0.5 + 0.5 * (std::f32::consts::PI * fraction).cos();
    })
}
pub(crate) fn analytic(input: &[f32], lower: bool) -> Vec<Complex32> {
    let values: Vec<_> = input.iter().map(|x| Complex32::new(*x, 0.0)).collect();
    let mut output = transform(&values, |bin, size, value| {
        if bin > 0 && bin < size / 2 {
            *value *= 2.0;
        } else if bin > size / 2 {
            *value = Complex32::default();
        }
    });
    if lower {
        output.iter_mut().for_each(|x| *x = x.conj());
    }
    output
}
