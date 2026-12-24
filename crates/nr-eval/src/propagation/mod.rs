mod config;
mod curve;
mod delay;
mod effects;
pub mod metadata;
mod paths;
use crate::{Result, invalid};
pub use config::{Diffraction, PropagationOptions, Reflection, Refraction, Scattering, Shadowing};
pub use effects::knife_edge_loss_db;
use num_complex::Complex32;

pub const ALGORITHM: &str = "propagation-smoothstep-finite-paths-v1";
const DIFFRACTION_SEED: u64 = 0x6469_6666_7261_6374;
const SCATTERING_SEED: u64 = 0x7363_6174_7465_7201;
const REFRACTION_SEED: u64 = 0x7265_6672_6163_7401;
const SHADOWING_SEED: u64 = 0x7368_6164_6f77_7301;

/// Apply independent comparison models in a fixed order at complex baseband.
pub fn apply(
    input: &[Complex32],
    rate: u32,
    options: &PropagationOptions,
    seed: u64,
) -> Result<Vec<Complex32>> {
    options.validate(rate, input.len() as f64 / f64::from(rate))?;
    if input.iter().any(|s| !s.re.is_finite() || !s.im.is_finite()) {
        return Err(invalid("Finite propagation I/Q required").into());
    }
    let mut output = input.to_vec();
    if let Some(x) = &options.reflection {
        output = paths::reflection(&output, rate, x);
    }
    if let Some(x) = &options.diffraction {
        output = effects::diffraction(&output, rate, x, seed ^ DIFFRACTION_SEED);
    }
    if let Some(x) = &options.scattering {
        output = paths::scattering(&output, rate, x, seed ^ SCATTERING_SEED);
    }
    if let Some(x) = &options.refraction {
        output = effects::refraction(&output, rate, x, seed ^ REFRACTION_SEED);
    }
    if let Some(x) = &options.shadowing {
        output = effects::shadowing(&output, rate, x, seed ^ SHADOWING_SEED);
    }
    if output
        .iter()
        .any(|s| !s.re.is_finite() || !s.im.is_finite())
    {
        return Err(invalid("Propagation model produced non-finite I/Q").into());
    }
    Ok(output)
}
