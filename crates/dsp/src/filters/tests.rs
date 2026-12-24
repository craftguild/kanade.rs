use super::*;
use std::collections::VecDeque;

fn input(state: &mut u64) -> [f32; 2] {
    std::array::from_fn(|_| {
        *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (*state >> 40) as f32 / 16777216.0 - 0.5
    })
}

#[test]
fn fir_streams_match_direct_convolution_across_wraps_and_skipped_outputs() {
    for count in [1, 2, 3, 31, 63, 127] {
        let taps: Vec<_> = (0..count).map(|n| (n % 7) as f32 / 20.0 - 0.15).collect();
        let mut complex = ComplexFir::new(taps.clone());
        let mut stereo = StereoFir {
            taps: taps.clone(),
            history: vec![[0.0; 2]; count * 2],
            cursor: 0,
        };
        let mut history = VecDeque::from(vec![[0.0; 2]; count]);
        let mut random = 1;
        for n in 0usize..2048 {
            let sample = input(&mut random);
            history.pop_back();
            history.push_front(sample);
            let mut expected = [0.0f32; 2];
            for (sample, tap) in history.iter().zip(&taps) {
                for channel in 0..2 {
                    expected[channel] += sample[channel] * tap;
                }
            }
            let evaluate = !n.is_multiple_of(3);
            let actual = complex.push(Complex32::new(sample[0], sample[1]), evaluate);
            let reference = if evaluate { expected } else { [0.0; 2] };
            assert_eq!(
                [actual.re, actual.im].map(f32::to_bits),
                reference.map(f32::to_bits),
                "complex taps={count}, n={n}"
            );
            assert_eq!(
                stereo.push(sample).map(f32::to_bits),
                expected.map(f32::to_bits),
                "stereo taps={count}, n={n}"
            );
        }
    }
}
