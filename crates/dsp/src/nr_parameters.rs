//! Internal NR parameters, grouped by the filter that owns them.
//! Frequencies use Hz and time constants use seconds. Gains are linear amplitude
//! unless explicitly named as power. Paper parameters and FM system constants
//! retain their sources in the owning filter; empirical values remain tunable
//! here without conflating unrelated thresholds that happen to share a value.

/// Numerical division guard, not an estimate of physical receiver noise.
pub const NORMALIZATION_FLOOR: f32 = 1e-12;
pub const MIN_AMPLITUDE_GAIN: f32 = 0.12;

pub mod fm {
    // FM multiplex system frequencies.
    pub const AUDIO_LIMIT_HZ: f32 = 15_000.0;
    pub const PILOT_HZ: f32 = 19_000.0;
    pub const DIFFERENCE_CARRIER_HZ: f32 = 38_000.0;

    pub const SHORT_FFT_SAMPLES: usize = 512;
    pub const MONO_FFT_SAMPLES: usize = 4096;
    /// Four hops per window give 75% overlap with a square-root Hann window.
    pub const HOPS_PER_WINDOW: usize = 4;
    pub const HANN_HALF: f32 = 0.5;
    pub const OVERLAP_ADD_WINDOW_SUM: usize = 2;
    pub const DIFFERENCE_RESPONSE_POWER_SCALE: f32 = 4.0;

    pub const WFM_NOISE_BAND_HZ: (f32, f32) = (60_000.0, 74_000.0);
    pub const NFM_NOISE_BAND_HZ: (f32, f32) = (6000.0, 10_000.0);
    pub const WFM_GUARD_BAND_HZ: (f32, f32) = (20_500.0, 22_000.0);
    pub const MAX_REFERENCE_RATE_FRACTION: f32 = 0.45;

    pub const NOISE_TRACKING_SECONDS: f32 = 0.060;
    pub const MONO_POWER_SECONDS: f32 = 0.100;
    pub const SHORT_POWER_SECONDS: f32 = 0.025;
    pub const CURRENT_POWER_SECONDS: f32 = 0.002;
    pub const GAIN_OPEN_SECONDS: f32 = 0.002;
    pub const GAIN_CLOSE_SECONDS: f32 = 0.025;
    pub const COHERENCE_SECONDS: f32 = 0.100;
    pub const PILOT_BLEND_SECONDS: f32 = 0.020;

    pub const CURRENT_POWER_CAP_RATIO: f32 = 2.0;
    pub const SLOPE_OVERSUBTRACTION: f32 = 2.0;
    pub const FLAT_OVERSUBTRACTION: f32 = 2.0;
    /// Added flat-stage floor: power 1/16, amplitude 1/4, about -12 dB.
    pub const FLAT_MIN_POWER_GAIN: f32 = 0.0625;
    pub const GUARD_EXCESS_RATIO: f32 = 1.5;
    pub const MID_SIGNAL_SNR_START: f32 = 2.0;
    pub const MID_SIGNAL_SNR_RAMP: f32 = 4.0;
    pub const MID_SIDE_COHERENCE_START: f32 = 0.025;
    pub const MID_SIDE_COHERENCE_RAMP: f32 = 0.05;
}

pub mod mono {
    pub const REFERENCE_BANDS_HZ: [(f32, f32); 2] = [(25_000.0, 33_000.0), (43_000.0, 51_000.0)];
    pub const MIRROR_OFFSETS_HZ: (f32, f32) = (5000.0, 13_000.0);
    /// Squared normalized mirror correlation; magnitude threshold is 0.25.
    pub const OCCUPIED_MIRROR_POWER_RATIO: f32 = 0.0625;
    pub const MAX_REFERENCE_EXCESS_RATIO: f32 = 1.5;
    pub const REFERENCE_TRACKING_SECONDS: f32 = 0.060;
    pub const REFERENCE_STEP_RATIO_MIN: f32 = 0.5;
    pub const REFERENCE_STEP_RATIO_MAX: f32 = 2.0;
    pub const NOISE_PRIOR_RATIO_MIN: f32 = 0.1;
    pub const NOISE_PRIOR_RATIO_MAX: f32 = 1.25;

    // Gerkmann–Hendriks fixed-prior SPP parameters and reference hop.
    pub const PAPER_HOP_SECONDS: f32 = 0.016;
    pub const PAPER_NOISE_MEMORY: f32 = 0.8;
    pub const PAPER_PRESENCE_MEMORY: f32 = 0.9;
    /// Linear power SNR corresponding to the paper's fixed H1 value of 15 dB.
    pub const SIGNAL_PRESENT_PRIOR_SNR: f32 = 31.622_776;
    pub const STAGNATION_PRESENCE: f32 = 0.99;

    pub const PRIOR_SNR_SECONDS: f32 = 0.100;
    pub const PRIOR_SNR_FLOOR: f32 = 1e-6;
    pub const LSA_LOG_AMPLITUDE_SCALE: f32 = 0.5;
    pub const RECONSTRUCTION_MIN_GAIN: f32 = 0.2;
    pub const PRESERVATION_DISTORTION_WEIGHT: f32 = 0.15;
    pub const PRESERVATION_PRESENCE_START: f32 = 0.2;
    pub const PRESERVATION_PRESENCE_RAMP: f32 = 0.2;
    /// Regularize narrow reconstruction-gain features without reducing a
    /// protected partial's gain; width is independent of intermediate rate.
    pub const GAIN_SMOOTHING_RADIUS_HZ: f32 = 150.0;
    /// Limit relaxation of suppression while reducing narrow gain features.
    pub const GAIN_SMOOTHING_BLEND: f32 = 0.5;
}

pub mod sidebands {
    pub const CROSS_AVERAGE_SECONDS: f32 = 0.100;
    pub const WARMUP_SECONDS: f32 = 0.100;
    pub const INITIAL_WARMUP_PROGRESS: f32 = -1.0;
    pub const CURRENT_CROSS_SECONDS: f32 = 0.010;
    pub const PRESENCE_OPEN_SECONDS: f32 = 0.030;
    pub const PRESENCE_CLOSE_SECONDS: f32 = 0.002;

    pub const LOCAL_CROSS_BIAS_SIGMAS: f32 = 2.0;
    pub const WINDOW_NOISE_VARIANCE_FACTOR: f32 = 1.5;
    pub const BROADBAND_EVIDENCE_SIGMAS: f32 = 2.0;
    pub const BROADBAND_CONFIDENCE_RAMP_SIGMAS: f32 = 2.0;
    pub const CURRENT_TO_TRACKED_START: f32 = 0.3;
    pub const CURRENT_TO_TRACKED_RAMP: f32 = 0.4;
    pub const DIFFUSE_COVERAGE_START: f32 = 0.2;
    pub const DIFFUSE_COVERAGE_RAMP: f32 = 0.2;
    pub const SPARSE_DISTORTION_WEIGHT: f32 = 0.2;
    /// Reduces the sparse weight toward approximately 0.04 for diffuse content.
    pub const DIFFUSE_DISTORTION_RELAXATION: f32 = 0.16;
    pub const LOCAL_SMOOTHING_RADIUS_BINS: usize = 2;
}

pub mod blanker {
    pub const INITIAL_POWER: f32 = 0.1;
    pub const MIN_TRACKED_POWER: f32 = 1e-6;
    pub const IMPULSE_TO_TRACKED_POWER_RATIO: f32 = 16.0;
    /// Existing per-I/Q-sample update weight, not a fixed duration in seconds.
    pub const POWER_UPDATE_PER_SAMPLE: f32 = 0.002;
}

pub mod pilot {
    pub const DETECTOR_CUTOFF_HZ: f32 = 150.0;
    pub const TRACKING_MIN_AMPLITUDE: f32 = 0.015;
    pub const FREQUENCY_UPDATE_PER_SAMPLE: f32 = 0.000_000_5;
    pub const MAX_FREQUENCY_CORRECTION_RADIANS: f32 = 0.003;
    pub const PHASE_UPDATE_PER_SAMPLE: f32 = 0.0005;
    pub const LOCK_MIN_AMPLITUDE: f32 = 0.02;
    pub const LOCK_MAX_PHASE_ERROR_RADIANS: f32 = 0.5;
    pub const LOCK_STABLE_SECONDS: f32 = 0.060;
    pub const AUTO_FULL_AMPLITUDE: f32 = 0.060;
    pub const AUDIO_BLEND_SECONDS: f32 = 0.030;
}

pub mod observation {
    pub const RF_FFT_SAMPLES: usize = 512;
    /// Omit the carrier and its window leakage from RF sideband comparisons.
    pub const RF_FIRST_SIDEBAND_BIN: usize = 3;
    pub const MAX_RATE_FRACTION: f32 = 0.45;
    pub const HANN_HALF: f32 = 0.5;
    /// A Hann/square-root-Hann analysis window has mean squared weight 1/2.
    pub const SPECTRAL_POWER_NORMALIZER: f32 = 2.0;
}
