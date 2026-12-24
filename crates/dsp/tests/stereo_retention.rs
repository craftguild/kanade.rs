#[path = "support/stereo_retention.rs"]
mod stereo_retention;
use stereo_retention::*;

#[test]
fn weak_independent_stereo_survives_without_crediting_noise_as_program() {
    validate_measurement();
    let mid = band(0x42ac_9d18);
    let independent = band(0xa7f5_18ce);
    for has_mid in [true, false] {
        let program = program("independent", &mid, &independent, 0.01, false, has_mid);
        for rate in [2_000_000.0, 2_400_000.0] {
            let offset = 180_000.0;
            let clean = iq(&program, rate, offset, 0.0);
            let noisy = iq(&program, rate, offset, 0.08);
            let (reference, _) = decode(&clean, rate, offset, false).unwrap();
            let (plain, _) = decode(&noisy, rate, offset, false).unwrap();
            let (filtered, delay) = decode(&noisy, rate, offset, true).unwrap();
            let before = measure(&reference, &plain, 0.0, program.has_mid);
            let after = measure(&reference, &filtered, delay, program.has_mid);
            let retention = after.side / before.side;
            let quality = after.side_signal_residual_db - before.side_signal_residual_db;
            eprintln!(
                "{}, mid {has_mid}, rate {rate}: wanted side {retention:.3}, signal/residual {quality:.3} dB",
                program.name
            );
            assert!(
                (0.6..1.05).contains(&retention),
                "Preserve known independent side content without artificial widening"
            );
            assert!(
                quality > 0.0,
                "Passing extra noise must not receive credit for retaining program"
            );
            if let Some(mid) = after.mid.zip(before.mid).map(|(a, b)| a / b) {
                assert!(mid > 0.95, "Do not erase the common program");
            }
        }
    }
}
