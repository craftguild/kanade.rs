use nr_core::{EPSILON, SidebandDomain, SidebandObservation, SignalObservations, SpectralFrame};
use num_complex::Complex32;

/// Phase-independent mirrored evidence rejects occupied supplementary bands.
/// It does not recover the carrier or use pilot absence as a noise-only claim.
pub fn observe(data: &SpectralFrame<'_>, rate: f32, observations: &mut SignalObservations) {
    let carrier = data.bin(38_000.0, rate);
    let start = data.bin(5000.0, rate);
    let end = data.bin(13_000.0, rate);
    let (mut lower, mut upper, mut cross) = (0.0, 0.0, Complex32::default());
    for offset in start..=end {
        let l = data.bins[carrier - offset];
        let u = data.bins[carrier + offset];
        lower += l.norm_sqr();
        upper += u.norm_sqr();
        cross += l * u;
    }
    let scale = 2.0 / (data.bins.len() * data.bins.len()) as f32;
    observations.sidebands = Some(SidebandObservation {
        domain: SidebandDomain::FmMultiplex,
        offset_band_hz: (5000.0, 13_000.0),
        lower_power: lower * scale,
        upper_power: upper * scale,
        coherence_power: (cross.norm_sqr() / (lower * upper).max(EPSILON)).clamp(0.0, 1.0),
    });
}
