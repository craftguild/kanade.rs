//! Raw evidence is independent of audio output selection.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PilotObservation {
    pub amplitude: f32,
    pub phase_error: f32,
    /// Receiver quality, not a calibrated probability.
    pub confidence: f32,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SidebandDomain {
    FmMultiplex,
    RfBaseband,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebandObservation {
    pub domain: SidebandDomain,
    pub offset_band_hz: (f32, f32),
    pub lower_power: f32,
    pub upper_power: f32,
    pub coherence_power: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum QuadratureStatus {
    WarmingUp,
    Unsynchronized,
    SignalLeakage,
    Usable,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadratureObservation {
    pub status: QuadratureStatus,
    pub noise_power: f32,
    pub in_phase_power: f32,
    pub coherence_power: f32,
    pub bandwidth_hz: f32,
    pub confidence: f32,
    pub sample: u64,
}

/// Reference-noise components in the owning FFT's periodogram units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseModelObservation {
    pub slope: f32,
    pub flat: f32,
    pub supplementary_flat: [f32; 2],
    pub occupied: bool,
    pub quadrature_applied: bool,
    pub sample: u64,
    pub fft_size: usize,
    pub rate: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignalObservations {
    /// Evidence aligned with the most recently reconstructed audio sample.
    pub audio: Option<crate::AudioNrContext>,
    pub input_power: f32,
    pub pilot: Option<PilotObservation>,
    /// Cosine-referenced 19 kHz oscillator phase for the current raw MPX sample.
    pub pilot_phase: Option<f32>,
    pub delayed_pilot: Option<PilotObservation>,
    pub sidebands: Option<SidebandObservation>,
    /// None means not measured, rather than zero noise.
    pub quadrature: Option<QuadratureObservation>,
    pub noise_model: Option<NoiseModelObservation>,
}
