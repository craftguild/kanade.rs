use crate::SignalObservations;
use num_complex::Complex32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    Complex,
    Multiplex,
    Spectrum,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub rate: f32,
    /// Zero for a streaming waveform, FFT size for a spectral frame.
    pub size: usize,
    pub hop: usize,
}

impl Geometry {
    pub fn stream(rate: f32) -> Self {
        assert!(
            rate.is_finite() && rate > 0.0,
            "Positive finite sample rate required"
        );
        Self {
            rate,
            size: 0,
            hop: 1,
        }
    }

    pub fn spectral(rate: f32, size: usize, hop: usize) -> Self {
        assert!(
            size >= 8 && size.is_power_of_two() && hop > 0 && hop <= size,
            "Invalid spectral geometry"
        );
        Self {
            size,
            hop,
            ..Self::stream(rate)
        }
    }
}

/// Immutable source span available during this invocation.
#[derive(Clone, Copy, Debug)]
pub struct OriginalIq<'a> {
    pub bytes: &'a [u8],
    pub rate: f32,
    pub first_sample: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stamp {
    pub epoch: u64,
    /// End-exclusive sample position in this domain, including warmup.
    pub end_sample: u64,
    pub rate: f32,
    pub delay_samples: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectralMode {
    WideMain,
    WideSide,
    Narrow,
}

pub struct SpectralFrame<'a> {
    pub bins: &'a mut [Complex32],
    pub powers: &'a mut [f32],
    pub current_powers: &'a mut [f32],
    /// Noise periodogram in the same window/power units as bins.
    pub noise: &'a mut [f32],
    pub reference: &'a mut [f32],
    pub presence: &'a mut [f32],
    pub shape: &'a mut [f32],
    pub targets: &'a mut [f32],
    pub hop: usize,
    pub mode: SpectralMode,
}

impl SpectralFrame<'_> {
    pub fn bin(&self, hz: f32, rate: f32) -> usize {
        (hz * self.bins.len() as f32 / rate).round() as usize
    }
}

pub enum Signal<'a> {
    Complex(&'a mut [Complex32]),
    Multiplex(&'a mut [f32]),
    Spectrum(SpectralFrame<'a>),
}

impl Signal<'_> {
    pub fn domain(&self) -> Domain {
        match self {
            Self::Complex(_) => Domain::Complex,
            Self::Multiplex(_) => Domain::Multiplex,
            Self::Spectrum(_) => Domain::Spectrum,
        }
    }
}

pub struct Frame<'a> {
    pub original: OriginalIq<'a>,
    pub stamp: Stamp,
    pub signal: Signal<'a>,
    pub observations: &'a mut SignalObservations,
}
