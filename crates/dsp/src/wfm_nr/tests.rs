use super::*;
use nr_core::{PilotObservation, Stamp};

#[test]
fn qualified_quadrature_changes_only_difference_and_delay_remains_fixed() {
    const RATE: f32 = 48_000.0;
    const TONE: f32 = 1007.8125;
    let mut restoration = SideRestoration::new(300_000.0, RATE, 15_000.0, &[1.0]);
    let size = (restoration.delay_seconds() * f64::from(RATE)).round() as usize;
    let mut state = 13u32;
    let mut random = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / 16_777_216.0 - 0.5
    };
    let mut meter = [0.0f32; 3];
    for n in 0..(9 * RATE as usize) {
        let locked = n < (6.0 * RATE) as usize;
        let tone = |index: usize| (TAU * TONE * index as f32 / RATE).cos();
        let sum = 0.1 * tone(n);
        let side = 0.05 * tone(n);
        let context = AudioNrContext {
            source: Stamp {
                end_sample: n as u64 + 1,
                ..Default::default()
            },
            pilot: Some(PilotObservation {
                amplitude: 0.09,
                locked,
                ..Default::default()
            }),
            ..Default::default()
        };
        let (pcm, mute, delayed) = restoration.push(
            [sum + side, sum - side],
            [side + 0.36 * random(), 0.36 * random()],
            n.is_multiple_of(73),
            context,
        );
        if n >= size {
            let original = n - size;
            let expected = tone(original);
            assert!(((pcm[0] + pcm[1]) * 0.5 - 0.1 * expected).abs() < 1e-7);
            assert_eq!(mute, original.is_multiple_of(73));
            assert_eq!(delayed.source.end_sample, original as u64 + 1);
            let measured = (pcm[0] - pcm[1]) * 0.5;
            if (4 * RATE as usize..5 * RATE as usize).contains(&original) {
                meter[0] += measured * expected;
                meter[1] += 0.05 * expected * expected;
            }
            if original > 7 * RATE as usize {
                meter[2] = meter[2].max((measured - 0.05 * expected).abs());
            }
        }
    }
    assert!(
        meter[0] / meter[1] < 0.55,
        "Qualified midband attenuation must reach the difference output: {meter:?}"
    );
    assert!(
        meter[2] < 1e-7,
        "Pilot loss must restore the untouched delayed fallback"
    );
}
