//! FM pilot/carrier convention shared by decoding and modulation-aware NR.

/// In-phase and quadrature 38 kHz carriers for a cosine-referenced pilot.
///
/// ITU-R BS.450-4 §2.2.2.5 requires positive difference modulation to cross
/// zero upwards whenever the pilot crosses zero. For `pilot = cos(theta)`,
/// the carrier is `-sin(2 theta) = cos(2 theta + pi/2)`.
/// Its sine quadrature contains no wanted difference program under ideal
/// synchronization. Noise qualification must still check leakage and lock.
pub fn stereo_carriers(pilot_cosine_phase: f32) -> (f32, f32) {
    // Rotate the pair directly: adding pi/2 to a large unwrapped f32 phase
    // would lose precision and manufacture coherent leakage into quadrature.
    let (sin, cos) = (2.0 * pilot_cosine_phase).sin_cos();
    (-sin, cos)
}
