//! Offline stereo audit with known broadband programs, not side-noise energy.
#[path = "../../dsp/tests/support/stereo_retention.rs"]
mod stereo_retention;
use std::{fs::OpenOptions, io::Write};
use stereo_retention::*;

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or("Usage: fm_stereo_retention OUTPUT_JSON [PROGRAM]")?;
    let only_program = std::env::args().nth(2);
    let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
    validate_measurement();
    let mid = band(0x42ac_9d18);
    let independent = band(0xa7f5_18ce);
    let programs = [
        program("delayed_weak_side", &mid, &independent, 0.01, true, true),
        program("independent_side", &mid, &independent, 0.04, false, true),
        program(
            "independent_weak_side",
            &mid,
            &independent,
            0.01,
            false,
            true,
        ),
        program("side_only", &mid, &independent, 0.04, false, false),
        program("weak_side_only", &mid, &independent, 0.01, false, false),
    ];
    if only_program
        .as_deref()
        .is_some_and(|name| !programs.iter().any(|p| p.name == name))
    {
        return Err("Unknown audit program".into());
    }
    let mut report = Vec::new();
    for rate in [1_024_000.0, 2_000_000.0, 2_400_000.0] {
        for offset in [11.0, 180_000.0] {
            for program in &programs {
                if only_program
                    .as_deref()
                    .is_some_and(|name| name != program.name)
                {
                    continue;
                }
                let clean = iq(program, rate, offset, 0.0);
                let (reference, _) = decode(&clean, rate, offset, false)?;
                for noise in [0.0, 0.08, 0.18] {
                    let noisy = if noise == 0.0 {
                        &clean
                    } else {
                        &iq(program, rate, offset, noise)
                    };
                    let off = if noise == 0.0 {
                        reference.clone()
                    } else {
                        decode(noisy, rate, offset, false)?.0
                    };
                    let (on, delay) = decode(noisy, rate, offset, true)?;
                    let plain = measure(&reference, &off, 0.0, program.has_mid);
                    let reduced = measure(&reference, &on, delay, program.has_mid);
                    let side = reduced.side / plain.side;
                    let mid = reduced.mid.zip(plain.mid).map(|(a, b)| a / b);
                    let width = mid.map(|m| side / m);
                    let signal_residual_change =
                        reduced.side_signal_residual_db - plain.side_signal_residual_db;
                    let row = serde_json::json!({"program":program.name,"sampleRate":rate,"offsetHz":offset,"rfNoise":noise,"off":plain,"on":reduced,"sideAmplitudeRetention":side,"midAmplitudeRetention":mid,"sideMidRatioRetention":width,"sideSignalResidualChangeDb":signal_residual_change});
                    println!(
                        "{} rate={rate} offset={offset} noise={noise}: side={side:.3} mid={mid:?} width={width:?}",
                        program.name
                    );
                    report.push(row);
                }
            }
        }
    }
    file.write_all(&serde_json::to_vec_pretty(&report)?)?;
    Ok(())
}
