use crate::{
    SidebandDomain, SidebandObservation, SignalObservations,
    nr_parameters::{NORMALIZATION_FLOOR, fm, mono, observation},
};
use num_complex::Complex32;
use std::ops::RangeInclusive;

/// Single-channel noise tracking for the audible part of a WFM multiplex.
///
/// Gerkmann & Hendriks, "Unbiased MMSE-Based Noise Power Estimation with Low
/// Complexity and Low Tracking Delay", IEEE TASLP 20(4), 2012, pp. 1383–1393,
/// doi:10.1109/TASL.2011.2180896, equations (18), (22)–(24):
/// https://sps.ewi.tudelft.nl/pubs/gerkmann_unbiasedMMSE_TASL2012.pdf
/// This independent FM adaptation adds measured out-of-band priors/bounds and
/// an MMSE log-spectral amplitude gain; it is not the paper's complete
/// speech enhancement system, nor a claim of its evaluation results for music.
/// Gain: Ephraim & Malah, IEEE ASSP 33(2), 1985, equations (20)–(22),
/// doi:10.1109/TASSP.1985.1164550:
/// https://malah.net.technion.ac.il/files/2017/08/Ephraim_Speech_Enhancement_Minimum_ASSP85.pdf
pub struct MonoNoise {
    noise: Vec<f32>,
    presence: Vec<f32>,
    previous_reference: Vec<f32>,
    clean_power: Vec<f32>,
    references: [RangeInclusive<usize>; 2],
    reference_powers: [f32; 2],
    work: Vec<f32>,
    carrier: usize,
    mirror: RangeInclusive<usize>,
    high_shape: f32,
    noise_alpha: f32,
    presence_alpha: f32,
    reference_alpha: f32,
    snr_alpha: f32,
    spectral_power_scale: f32,
    gain_envelope: Vec<f32>,
    gain_radius: usize,
}

pub struct MonoSpectrum<'a> {
    pub spectrum: &'a [Complex32],
    pub powers: &'a [f32],
    pub shape: &'a [f32],
    pub effective_shape: &'a [f32],
    pub slope: f32,
}

impl MonoNoise {
    pub fn new(rate: f32, size: usize, hop: usize) -> Self {
        let bin = |hz: f32| (hz * size as f32 / rate).round() as usize;
        let smoothing = |seconds: f32| -(-(hop as f32) / (rate * seconds)).exp_m1();
        let noise_anchor_hz = (fm::WFM_NOISE_BAND_HZ.0 + fm::WFM_NOISE_BAND_HZ.1) * 0.5;
        Self {
            noise: vec![0.0; bin(fm::AUDIO_LIMIT_HZ) + 1],
            presence: vec![0.0; bin(fm::AUDIO_LIMIT_HZ) + 1],
            previous_reference: vec![0.0; bin(fm::AUDIO_LIMIT_HZ) + 1],
            clean_power: vec![0.0; bin(fm::AUDIO_LIMIT_HZ) + 1],
            references: mono::REFERENCE_BANDS_HZ.map(|(low, high)| bin(low)..=bin(high)),
            reference_powers: [0.0; 2],
            work: vec![0.0; size / 2],
            carrier: bin(fm::DIFFERENCE_CARRIER_HZ),
            mirror: bin(mono::MIRROR_OFFSETS_HZ.0)..=bin(mono::MIRROR_OFFSETS_HZ.1),
            high_shape: fm::DIFFERENCE_RESPONSE_POWER_SCALE
                * (std::f32::consts::PI * bin(noise_anchor_hz) as f32 / size as f32)
                    .sin()
                    .powi(2),
            // Paper weights 0.8 and 0.9 at its 16 ms hop, expressed in seconds
            // so the estimator retains its behavior at every FM decimation rate.
            noise_alpha: smoothing(-mono::PAPER_HOP_SECONDS / mono::PAPER_NOISE_MEMORY.ln()),
            presence_alpha: smoothing(-mono::PAPER_HOP_SECONDS / mono::PAPER_PRESENCE_MEMORY.ln()),
            reference_alpha: smoothing(mono::REFERENCE_TRACKING_SECONDS),
            snr_alpha: 1.0 - smoothing(mono::PRIOR_SNR_SECONDS),
            spectral_power_scale: observation::SPECTRAL_POWER_NORMALIZER / (size * size) as f32,
            gain_envelope: vec![0.0; bin(fm::AUDIO_LIMIT_HZ) + 1],
            gain_radius: bin(mono::GAIN_SMOOTHING_RADIUS_HZ).max(1),
        }
    }

    pub fn targets(
        &mut self,
        frame: MonoSpectrum<'_>,
        observations: &mut SignalObservations,
        targets: &mut [f32],
    ) {
        let MonoSpectrum {
            spectrum,
            powers,
            shape,
            effective_shape,
            slope,
        } = frame;
        let flat = self.reference_floor(
            spectrum,
            shape,
            slope,
            slope * effective_shape[0],
            observations,
        );
        let xi_h1 = mono::SIGNAL_PRESENT_PRIOR_SNR;
        for bin in 0..self.noise.len() {
            let reference = (slope * shape[bin] + flat * (1.0 - shape[bin] / self.high_shape))
                .max(NORMALIZATION_FLOOR);
            let mut noise = self.noise[bin];
            if noise == 0.0 {
                noise = reference;
            } else {
                // Broadband changes are observed outside the program; a sustained
                // note must not be required to stop before this prior can track.
                noise *= (reference / self.previous_reference[bin].max(NORMALIZATION_FLOOR)).clamp(
                    mono::REFERENCE_STEP_RATIO_MIN,
                    mono::REFERENCE_STEP_RATIO_MAX,
                );
            }
            self.previous_reference[bin] = reference;
            let power = spectrum[bin].norm_sqr().max(NORMALIZATION_FLOOR);
            let gamma = power / noise.max(NORMALIZATION_FLOOR);
            let mut presence = 1.0 / (1.0 + (1.0 + xi_h1) * (-gamma * xi_h1 / (1.0 + xi_h1)).exp());
            self.presence[bin] += self.presence_alpha * (presence - self.presence[bin]);
            if self.presence[bin] > mono::STAGNATION_PRESENCE {
                presence = presence.min(mono::STAGNATION_PRESENCE);
            }
            // E[|N|² | Y] = (1-p)|Y|² + p*previous_noise, equation (22).
            noise += self.noise_alpha * (1.0 - presence) * (power - noise);
            // The FM reference is a measured additional observation. Bound
            // learning so continuous low-SNR music cannot become the noise floor.
            noise = noise.clamp(
                reference * mono::NOISE_PRIOR_RATIO_MIN,
                reference * mono::NOISE_PRIOR_RATIO_MAX,
            );
            self.noise[bin] = noise;
            // Decision-directed prior SNR avoids converting independent noise
            // peaks into a sequence of opened/closed spectral holes. The 100 ms
            // memory, measured FM prior and gain floor are kanade choices.
            let gamma = power / noise;
            let xi = (self.snr_alpha * self.clean_power[bin] / noise
                + (1.0 - self.snr_alpha) * (gamma - 1.0).max(0.0))
            .max(mono::PRIOR_SNR_FLOOR);
            let wiener = xi / (1.0 + xi);
            let v = (gamma * wiener).max(NORMALIZATION_FLOOR);
            // A stable -14 dB residual avoids isolated openings dominating the
            // quiet floor; stronger bins still receive the analytic LSA gain.
            let baseline = (wiener
                * (mono::LSA_LOG_AMPLITUDE_SCALE * exponential_integral(v)).exp())
            .clamp(mono::RECONSTRUCTION_MIN_GAIN, 1.0);
            // Persistent signal evidence can relax the LSA's amplitude bias.
            // This kanade protector never gates the baseline down: uncertainty
            // is used to preserve quiet partials, not to discard them as H0.
            let wanted = (powers[bin] - noise).max(0.0);
            let protected = (wanted
                / (wanted + mono::PRESERVATION_DISTORTION_WEIGHT * noise).max(NORMALIZATION_FLOOR))
            .sqrt();
            let confidence = ((self.presence[bin] - mono::PRESERVATION_PRESENCE_START)
                / mono::PRESERVATION_PRESENCE_RAMP)
                .clamp(0.0, 1.0);
            let gain = baseline + confidence * (protected - baseline).max(0.0);
            // Keep the posterior history tied to this bin's own evidence;
            // neighboring protection must not recursively open a noise bin.
            self.clean_power[bin] = gain * gain * power;
            targets[bin] = gain;
        }
        self.regularize_gains(targets);
    }

    fn regularize_gains(&mut self, targets: &mut [f32]) {
        // A long analysis window can turn narrow gain notches into short
        // ringing. Dilate before triangular smoothing so weak protected
        // harmonics never receive a smaller gain. This is a local FM/music
        // regularizer, not the cepstral method cited for musical-noise context.
        let radius = self.gain_radius;
        let last = self.gain_envelope.len() - 1;
        for (bin, envelope) in self.gain_envelope.iter_mut().enumerate() {
            *envelope = targets[bin.saturating_sub(radius)..=(bin + radius).min(last)]
                .iter()
                .copied()
                .fold(0.0, f32::max);
        }
        for (bin, target) in targets.iter_mut().take(last + 1).enumerate() {
            let (mut sum, mut total) = (0.0, 0.0);
            for neighbor in bin.saturating_sub(radius)..=(bin + radius).min(last) {
                let weight = (radius + 1 - bin.abs_diff(neighbor)) as f32;
                sum += weight * self.gain_envelope[neighbor];
                total += weight;
            }
            *target += mono::GAIN_SMOOTHING_BLEND * (sum / total - *target).max(0.0);
        }
    }

    fn reference_floor(
        &mut self,
        spectrum: &[Complex32],
        shape: &[f32],
        slope: f32,
        guard_flat: f32,
        observations: &mut SignalObservations,
    ) -> f32 {
        // ITU-R BS.450: 38 kHz is a suppressed carrier; its 23–53 kHz
        // sidebands may carry L-R even when the 19 kHz pilot is not usable.
        // https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.450-4-201910-I!!PDF-E.pdf
        // A sum of mirrored complex products detects DSB structure without a
        // pilot phase: the unknown carrier phase is common to all these pairs.
        let mut cross = Complex32::default();
        let (mut lower_power, mut upper_power) = (0.0, 0.0);
        for bin in self.mirror.clone() {
            let lower = spectrum[self.carrier - bin];
            let upper = spectrum[self.carrier + bin];
            cross += lower * upper;
            lower_power += lower.norm_sqr();
            upper_power += upper.norm_sqr();
        }
        observations.sidebands = Some(SidebandObservation {
            domain: SidebandDomain::FmMultiplex,
            offset_band_hz: mono::MIRROR_OFFSETS_HZ,
            lower_power: lower_power * self.spectral_power_scale,
            upper_power: upper_power * self.spectral_power_scale,
            coherence_power: (cross.norm_sqr()
                / (lower_power * upper_power).max(NORMALIZATION_FLOOR))
            .clamp(0.0, 1.0),
        });
        let coherent = observations.sidebands.is_some_and(|s| {
            s.domain == SidebandDomain::FmMultiplex
                && s.coherence_power > mono::OCCUPIED_MIRROR_POWER_RATIO
        });
        let mut floors = [guard_flat; 2];
        let mut usable = true;
        for (index, band) in self.references.iter().enumerate() {
            let count = band.clone().count();
            for (slot, bin) in band.clone().enumerate() {
                self.work[slot] = spectrum[bin].norm_sqr();
            }
            self.work[..count].sort_unstable_by(f32::total_cmp);
            let correction: f32 = ((count - count / 2)..=count)
                .map(|rank| 1.0 / rank as f32)
                .sum();
            let observed = self.work[count / 2] / correction;
            self.reference_powers[index] +=
                self.reference_alpha * (observed - self.reference_powers[index]);
            let center_shape = shape[(*band.start() + *band.end()) / 2];
            let prediction =
                slope * center_shape + guard_flat * (1.0 - center_shape / self.high_shape);
            usable &= self.reference_powers[index]
                < mono::MAX_REFERENCE_EXCESS_RATIO * prediction.max(NORMALIZATION_FLOOR);
            floors[index] = ((self.reference_powers[index] - slope * center_shape)
                / (1.0 - center_shape / self.high_shape))
                .max(0.0);
        }
        if usable && !coherent {
            // Both bands must corroborate an overestimated guard-band floor.
            // Supplemental services and hidden stereo can never raise the floor.
            guard_flat.min((floors[0] + floors[1]) * 0.5)
        } else {
            guard_flat
        }
    }
}

/// E1(x) = integral_x^infinity exp(-t)/t dt, x > 0. A convergent series
/// below one and a continued fraction above it avoid large cancelling terms.
fn exponential_integral(x: f32) -> f32 {
    const SERIES_MAX_ARGUMENT: f32 = 1.0;
    const SERIES_TERMS: i32 = 16;
    const CONTINUED_FRACTION_STEPS: i32 = 32;
    const EULER_MASCHERONI: f32 = 0.577_215_7;
    const LARGE_DENOMINATOR: f32 = 1e30;
    const SMALL_DENOMINATOR: f32 = 1e-30;
    const CONVERGENCE_TOLERANCE: f32 = 1e-6;
    if x <= SERIES_MAX_ARGUMENT {
        let (mut term, mut sum) = (1.0, 0.0);
        for k in 1..=SERIES_TERMS {
            term *= -x / k as f32;
            sum += term / k as f32;
        }
        -EULER_MASCHERONI - x.ln() - sum
    } else {
        let mut b = x + 1.0;
        let mut c = LARGE_DENOMINATOR;
        let mut d = 1.0 / b;
        let mut value = d;
        for k in 1..=CONTINUED_FRACTION_STEPS {
            let a = -(k * k) as f32;
            b += 2.0;
            d = 1.0 / (a * d + b).max(SMALL_DENOMINATOR);
            c = b + a / c;
            let change = c * d;
            value *= change;
            if (change - 1.0).abs() < CONVERGENCE_TOLERANCE {
                break;
            }
        }
        value * (-x).exp()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn exponential_integral_matches_reference_values_across_both_branches() {
        for (x, expected) in [
            (0.1, 1.822_924),
            (1.0, 0.219_383_94),
            (2.0, 0.048_900_51),
            (10.0, 4.156_969e-6),
        ] {
            let actual = super::exponential_integral(x);
            assert!(
                (actual - expected).abs() < expected * 1e-5,
                "E1({x}): {actual}"
            );
        }
    }
}
