use super::{ALGORITHM, PropagationOptions};
pub use crate::metrics::Measurement as RfRatio;
use crate::{Result, invalid};
use num_complex::Complex32;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceivedRfWindow {
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub signal_power: f64,
    pub noise_power: f64,
    pub snr_db_prequant: RfRatio,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropagationMetadata {
    pub algorithm: String,
    pub reference: String,
    pub options: PropagationOptions,
    pub order: Vec<String>,
    pub seed: u64,
    pub working_rate: u32,
    pub working_frames: u64,
    pub windows: Vec<ReceivedRfWindow>,
}
pub(crate) fn power(values: &[Complex32]) -> f64 {
    values
        .iter()
        .map(|s| f64::from(s.re).powi(2) + f64::from(s.im).powi(2))
        .sum::<f64>()
        / values.len() as f64
}
fn ratio(signal: f64, noise: f64) -> RfRatio {
    if signal <= 1e-30 {
        RfRatio::na("no received signal above numerical floor")
    } else {
        RfRatio::ratio_db(signal, noise)
    }
}
impl PropagationMetadata {
    pub(crate) fn observe(
        options: &PropagationOptions,
        seed: u64,
        rate: u32,
        signal: &[Complex32],
        noise: &[Complex32],
    ) -> Self {
        let size = (rate / 4).max(1) as usize;
        let windows = (0..signal.len())
            .step_by(size)
            .map(|start| {
                let end = (start + size).min(signal.len());
                let signal_power = power(&signal[start..end]);
                let noise_power = power(&noise[start..end]);
                ReceivedRfWindow {
                    start_seconds: start as f64 / f64::from(rate),
                    duration_seconds: (end - start) as f64 / f64::from(rate),
                    signal_power,
                    noise_power,
                    snr_db_prequant: ratio(signal_power, noise_power),
                }
            })
            .collect();
        Self {
            algorithm: ALGORITHM.into(),
            reference: "unimpaired-nr-off".into(),
            options: options.clone(),
            order: options.order(),
            seed,
            working_rate: rate,
            working_frames: signal.len() as u64,
            windows,
        }
    }
    pub(crate) fn validate(
        &self,
        options: &crate::config::GenerateOptions,
        original_frames: u64,
    ) -> Result<()> {
        let expected_rate = options.mode.working_rate();
        let expected_frames = (original_frames as f64 * f64::from(expected_rate)
            / f64::from(crate::config::AUDIO_RATE))
        .round() as u64;
        if self.algorithm != ALGORITHM
            || self.reference != "unimpaired-nr-off"
            || self.options != options.propagation
            || self.order != self.options.order()
            || self.seed != options.noise.seed
            || self.working_rate != expected_rate
            || self.working_frames != expected_frames
            || expected_frames == 0
        {
            return Err(
                invalid("Propagation metadata disagrees with generation conditions").into(),
            );
        }
        self.options.validate(
            self.working_rate,
            self.working_frames as f64 / f64::from(self.working_rate),
        )?;
        let size = u64::from(self.working_rate / 4);
        if self.windows.len() as u64 != self.working_frames.div_ceil(size) {
            return Err(invalid("Propagation RF window count mismatch").into());
        }
        for (index, window) in self.windows.iter().enumerate() {
            let first = index as u64 * size;
            let count = size.min(self.working_frames - first);
            let near = |a: f64, b: f64| a.is_finite() && (a - b).abs() <= 1e-9 * b.abs().max(1.0);
            if !near(
                window.start_seconds,
                first as f64 / f64::from(self.working_rate),
            ) || !near(
                window.duration_seconds,
                count as f64 / f64::from(self.working_rate),
            ) || !window.signal_power.is_finite()
                || window.signal_power < 0.0
                || !window.noise_power.is_finite()
                || window.noise_power < 0.0
            {
                return Err(invalid("Invalid received RF power window").into());
            }
            let expected = ratio(window.signal_power, window.noise_power);
            let actual = &window.snr_db_prequant;
            if actual.reason != expected.reason
                || match (actual.value, expected.value) {
                    (Some(a), Some(b)) => !near(a, b),
                    (None, None) => false,
                    _ => true,
                }
            {
                return Err(invalid("Received RF S/N disagrees with recorded powers").into());
            }
        }
        Ok(())
    }
}
