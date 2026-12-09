use crate::nr_parameters::{MIN_AMPLITUDE_GAIN, NORMALIZATION_FLOOR, fm, sidebands};
use num_complex::Complex32;

/// Cross-spectral signal estimation adapted to FM difference sidebands.
///
/// Algorithm sources:
/// - I. McCowan and H. Bourlard, "Microphone Array Post-filter based on Noise
///   Field Coherence", IEEE Trans. Speech Audio Processing 11(6), 2003;
///   technical report: https://publications.idiap.ch/downloads/reports/2001/rr01-40.pdf
///   (reviews Zelinski auto/cross-spectrum estimation and Wiener postfilters).
/// - M. Azarpour and G. Enzner, "Binaural noise reduction via cue-preserving
///   MMSE filter and adaptive-blocking-based noise PSD estimation", 2017:
///   https://doi.org/10.1186/s13634-017-0485-9
///   (background on common gains and spatial-cue preservation).
///
/// FM adaptation assumes the pilot-aligned sidebands contain correlated wanted
/// difference content and approximately uncorrelated noise. Pilot alignment,
/// confidence/warmup gates, the distortion weight and the existing gain floor
/// are kanade-specific integration, not a verbatim microphone-array algorithm.
pub struct SidebandProtection {
    pilot: usize,
    carrier: usize,
    limit: usize,
    cross: Vec<Complex32>,
    ratios: Vec<f32>,
    noise: f32,
    alpha: f32,
    ready: f32,
    ready_step: f32,
    current: f32,
    current_alpha: f32,
    presence: f32,
    open_alpha: f32,
    close_alpha: f32,
}
impl SidebandProtection {
    pub fn new(rate: f32, size: usize, hop: usize) -> Self {
        let bin = |hz: f32| (hz / rate * size as f32).round() as usize;
        let limit = bin(fm::AUDIO_LIMIT_HZ);
        Self {
            pilot: bin(fm::PILOT_HZ),
            carrier: bin(fm::DIFFERENCE_CARRIER_HZ),
            limit,
            cross: vec![Complex32::default(); limit + 1],
            ratios: vec![0.0; limit + 1],
            noise: 0.0,
            alpha: -(-(hop as f32) / (rate * sidebands::CROSS_AVERAGE_SECONDS)).exp_m1(),
            ready: sidebands::INITIAL_WARMUP_PROGRESS,
            ready_step: hop as f32 / (rate * sidebands::WARMUP_SECONDS),
            current: 0.0,
            current_alpha: -(-(hop as f32) / (rate * sidebands::CURRENT_CROSS_SECONDS)).exp_m1(),
            presence: 0.0,
            open_alpha: -(-(hop as f32) / (rate * sidebands::PRESENCE_OPEN_SECONDS)).exp_m1(),
            close_alpha: -(-(hop as f32) / (rate * sidebands::PRESENCE_CLOSE_SECONDS)).exp_m1(),
        }
    }
    pub fn protect(
        &mut self,
        spectrum: &[Complex32],
        shape: &[f32],
        noise: f32,
        targets: &mut [f32],
    ) {
        self.noise += self.alpha * (noise - self.noise);
        self.ready = (self.ready + self.ready_step).min(1.0);
        let phase = spectrum[self.pilot] / spectrum[self.pilot].norm().max(NORMALIZATION_FLOOR);
        let carrier = phase * phase;
        // U * conj(V) after conjugating the lower sideband and aligning both
        // observations to twice the pilot phase; FFT parity cancels here.
        let rotation = (carrier * carrier).conj();
        let mut total = 0.0;
        let mut instant = 0.0;
        let mut signal_sum = 0.0;
        let mut signal_squared = 0.0;
        for bin in 1..=self.limit {
            let lower = self.carrier - bin;
            let upper = self.carrier + bin;
            let cross = spectrum[upper] * spectrum[lower] * rotation;
            let estimate = &mut self.cross[bin];
            *estimate += self.alpha * (cross - *estimate);
            let scale = self.noise * (shape[lower] * shape[upper]).sqrt();
            // Keep the sign: taking a magnitude would credit random noise.
            self.ratios[bin] = self.cross[bin].re / scale.max(NORMALIZATION_FLOOR);
            instant += cross.re / scale.max(NORMALIZATION_FLOOR);
            total += self.ratios[bin];
            let signal = (self.ratios[bin]
                - sidebands::LOCAL_CROSS_BIAS_SIGMAS * self.alpha.sqrt())
            .max(0.0);
            signal_sum += signal;
            signal_squared += signal * signal;
        }
        // Approximate window-correlated noise uncertainty, not a calibrated
        // detection probability. Retention and noise-only tests bound its use.
        let sigma =
            (sidebands::WINDOW_NOISE_VARIANCE_FACTOR * self.alpha / self.limit as f32).sqrt();
        self.current += self.current_alpha * (instant / self.limit as f32 - self.current);
        // Short-term cross evidence must still support the longer estimate.
        // Relative decay closes protection promptly even after a strong signal.
        let mean = total / self.limit as f32;
        let present = ((self.current / mean.max(sidebands::BROADBAND_EVIDENCE_SIGMAS * sigma)
            - sidebands::CURRENT_TO_TRACKED_START)
            / sidebands::CURRENT_TO_TRACKED_RAMP)
            .clamp(0.0, 1.0);
        // Do not reopen a stale estimate on a brief positive noise fluctuation.
        let speed = if present > self.presence {
            self.open_alpha
        } else {
            self.close_alpha
        };
        self.presence += speed * (present - self.presence);
        let present = self.presence;
        let confidence = ((mean - sidebands::BROADBAND_EVIDENCE_SIGMAS * sigma)
            / (sidebands::BROADBAND_CONFIDENCE_RAMP_SIGMAS * sigma))
            .clamp(0.0, 1.0)
            * self.ready.max(0.0)
            * present;
        // Inverse spectral concentration: require evidence spread across the
        // difference band before protecting weak diffuse content more strongly.
        let coverage =
            signal_sum * signal_sum / (signal_squared * self.limit as f32).max(NORMALIZATION_FLOOR);
        let diffuse = ((coverage - sidebands::DIFFUSE_COVERAGE_START)
            / sidebands::DIFFUSE_COVERAGE_RAMP)
            .clamp(0.0, 1.0);
        let distortion_weight = sidebands::SPARSE_DISTORTION_WEIGHT
            - sidebands::DIFFUSE_DISTORTION_RELAXATION * diffuse;
        for bin in 1..=self.limit {
            let mut sum = 0.0;
            let mut weights = 0.0;
            let mut squared = 0.0;
            let radius = sidebands::LOCAL_SMOOTHING_RADIUS_BINS;
            let center_weight = radius + 1;
            for nearby in bin.saturating_sub(radius).max(1)..=(bin + radius).min(self.limit) {
                let weight = (center_weight - nearby.abs_diff(bin)) as f32;
                sum += weight * self.ratios[nearby];
                weights += weight;
                squared += weight * weight;
            }
            let local_sigma = (sidebands::WINDOW_NOISE_VARIANCE_FACTOR * self.alpha * squared
                / (weights * weights))
                .sqrt();
            let lower = self.carrier - bin;
            let upper = self.carrier + bin;
            let balance =
                2.0 * (shape[lower] * shape[upper]).sqrt() / (shape[lower] + shape[upper]);
            let local_signal = (sum / weights - local_sigma)
                .max(0.0)
                // A nearby strong tone must not open a noise-only bin.
                .min(
                    (self.ratios[bin] - sidebands::LOCAL_CROSS_BIAS_SIGMAS * self.alpha.sqrt())
                        .max(0.0),
                );
            let snr = local_signal * balance;
            // A low distortion weight protects wanted low-SNR spatial detail.
            let wiener = snr / (snr + distortion_weight);
            let protected =
                MIN_AMPLITUDE_GAIN + confidence * (wiener - MIN_AMPLITUDE_GAIN).max(0.0);
            for sideband in [lower, upper] {
                targets[sideband] = targets[sideband].max(protected);
            }
        }
    }
}
