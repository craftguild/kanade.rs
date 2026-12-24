//! Independent seeded stereo-content and identifier attenuation schedules.
use crate::{
    Result, invalid,
    noise::{Random, Variation},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StereoImpairmentOptions {
    pub side_gain: [f64; 2],
    pub pilot_gain: [f64; 2],
    pub variation: Variation,
    pub interval_seconds: f64,
}
impl Default for StereoImpairmentOptions {
    fn default() -> Self {
        Self {
            side_gain: [1.0; 2],
            pilot_gain: [1.0; 2],
            variation: Variation::Continuous,
            interval_seconds: 2.0,
        }
    }
}
impl StereoImpairmentOptions {
    pub fn validate(&self, duration: f64) -> Result<()> {
        if [self.side_gain, self.pilot_gain].iter().any(|range| {
            range
                .iter()
                .any(|x| !x.is_finite() || !(0.0..=1.0).contains(x))
                || range[0] > range[1]
        }) || !self.interval_seconds.is_finite()
            || self.interval_seconds <= 0.0
            || !duration.is_finite()
            || duration <= 0.0
            || (duration / self.interval_seconds).ceil() > 100_000.0
        {
            return Err(invalid(
                "Stereo gains require 0 <= MIN <= MAX <= 1 and a positive, bounded interval",
            )
            .into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GainPoint {
    pub seconds: f64,
    pub gain: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StereoSchedule {
    pub algorithm: String,
    pub seed: u64,
    pub duration_seconds: f64,
    pub config: StereoImpairmentOptions,
    pub side: Vec<GainPoint>,
    pub pilot: Vec<GainPoint>,
}
impl StereoSchedule {
    pub fn new(config: StereoImpairmentOptions, duration: f64, seed: u64) -> Result<Self> {
        config.validate(duration)?;
        let points = |range: [f64; 2], salt| {
            let count = if range[0] == range[1] {
                1
            } else {
                (duration / config.interval_seconds).ceil() as usize + 1
            };
            let mut random = Random::new(seed ^ salt);
            (0..count)
                .map(|n| GainPoint {
                    seconds: n as f64 * config.interval_seconds,
                    gain: range[0] + (range[1] - range[0]) * random.uniform(),
                })
                .collect()
        };
        Ok(Self {
            algorithm: "splitmix64-stereo-gain-smoothstep-v1".into(),
            seed,
            duration_seconds: duration,
            side: points(config.side_gain, 0x7374_6572_656f_7301),
            pilot: points(config.pilot_gain, 0x7374_6572_656f_7001),
            config,
        })
    }
    pub(crate) fn validate(
        &self,
        config: &StereoImpairmentOptions,
        duration: f64,
        seed: u64,
    ) -> Result<()> {
        let expected = Self::new(config.clone(), duration, seed)?;
        let near = |a: f64, b: f64| a.is_finite() && (a - b).abs() <= 1e-10 * b.abs().max(1.0);
        if self.algorithm != expected.algorithm
            || self.seed != seed
            || !near(self.duration_seconds, duration)
            || serde_json::to_value(&self.config)? != serde_json::to_value(config)?
            || [(&self.side, &expected.side), (&self.pilot, &expected.pilot)]
                .iter()
                .any(|(a, b)| {
                    a.len() != b.len()
                        || a.iter()
                            .zip(b.iter())
                            .any(|(x, y)| !near(x.seconds, y.seconds) || !near(x.gain, y.gain))
                })
        {
            return Err(invalid("Stereo schedule disagrees with generation conditions").into());
        }
        Ok(())
    }
    pub fn gains_at(&self, seconds: f64) -> [f64; 2] {
        let at = |points: &[GainPoint]| {
            let t = seconds.clamp(0.0, self.duration_seconds);
            let n = ((t / self.config.interval_seconds).floor() as usize).min(points.len() - 1);
            let a = &points[n];
            if self.config.variation == Variation::Step || n + 1 == points.len() {
                return a.gain;
            }
            let u = ((t - a.seconds) / self.config.interval_seconds).clamp(0.0, 1.0);
            a.gain + (points[n + 1].gain - a.gain) * u * u * (3.0 - 2.0 * u)
        };
        [at(&self.side), at(&self.pilot)]
    }
}
