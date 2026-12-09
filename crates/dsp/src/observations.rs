//! Raw signal evidence shared with NR, independent of audio output policy.
//! None means unavailable or not measured, not a confirmed absence of signal.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PilotObservation {
    pub amplitude: f32,
    pub phase_error: f32,
    /// Receiver quality score, not a calibrated signal-presence probability.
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
    /// Offsets from the relevant RF/difference carrier actually measured.
    pub offset_band_hz: (f32, f32),
    /// Relative full-scale band powers; these are not calibrated RF dBm.
    pub lower_power: f32,
    pub upper_power: f32,
    /// Squared normalized mirrored cross-spectrum magnitude, bounded to 0..1.
    /// Correlation alone does not establish a recoverable stereo carrier phase.
    pub coherence_power: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignalObservations {
    /// Current channel sample power measured before noise reduction.
    pub input_power: f32,
    pub pilot: Option<PilotObservation>,
    pub sidebands: Option<SidebandObservation>,
}
