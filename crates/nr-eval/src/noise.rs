use crate::{Result, invalid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoiseMode {
    #[default]
    Specified,
    Range,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variation {
    Step,
    #[default]
    Continuous,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoiseConfig {
    pub mode: NoiseMode,
    pub snr_db: f64,
    pub range_db: [f64; 2],
    pub variation: Variation,
    pub interval_seconds: f64,
    pub seed: u64,
}
impl Default for NoiseConfig {
    fn default() -> Self {
        Self {
            mode: NoiseMode::Specified,
            snr_db: 20.0,
            range_db: [10.0, 30.0],
            variation: Variation::Continuous,
            interval_seconds: 2.0,
            seed: 1,
        }
    }
}
impl NoiseConfig {
    pub fn validate(&self) -> Result<()> {
        if !self.snr_db.is_finite()
            || self.range_db.iter().any(|x| !x.is_finite())
            || self.range_db[0] > self.range_db[1]
            || !self.interval_seconds.is_finite()
            || self.interval_seconds <= 0.0
        {
            return Err(invalid("Invalid RF S/N range or interval").into());
        }
        // Avoid non-finite noise scaling; this is a numerical domain, not a quality limit.
        if !(-100.0..=150.0).contains(&self.snr_db)
            || self.range_db.iter().any(|x| !(-100.0..=150.0).contains(x))
        {
            return Err(invalid("RF S/N must be between -100 and 150 dB").into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ControlPoint {
    pub seconds: f64,
    pub snr_db: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NoiseSchedule {
    pub algorithm: String,
    pub config: NoiseConfig,
    pub points: Vec<ControlPoint>,
    pub duration_seconds: f64,
}
impl NoiseSchedule {
    pub fn new(config: NoiseConfig, duration_seconds: f64) -> Result<Self> {
        config.validate()?;
        if !duration_seconds.is_finite() || duration_seconds <= 0.0 {
            return Err(invalid("Positive schedule duration required").into());
        }
        let count = if config.mode == NoiseMode::Specified {
            1
        } else {
            let count = (duration_seconds / config.interval_seconds).ceil();
            if count > 1_000_000.0 {
                return Err(invalid("Too many noise control points").into());
            }
            count as usize + 1
        };
        let mut random = Random::new(config.seed ^ 0x7461_7267_6574_7301);
        let points = (0..count)
            .map(|i| ControlPoint {
                seconds: i as f64 * config.interval_seconds,
                snr_db: if config.mode == NoiseMode::Specified {
                    config.snr_db
                } else {
                    config.range_db[0]
                        + random.uniform() * (config.range_db[1] - config.range_db[0])
                },
            })
            .collect();
        Ok(Self {
            algorithm: "splitmix64-boxmuller-smoothstep-v1".into(),
            config,
            points,
            duration_seconds,
        })
    }
    pub fn snr_at(&self, seconds: f64) -> f64 {
        let t = seconds.clamp(0.0, self.duration_seconds);
        let index =
            ((t / self.config.interval_seconds).floor() as usize).min(self.points.len() - 1);
        let current = self.points[index].snr_db;
        if self.config.variation == Variation::Step || index + 1 == self.points.len() {
            return current;
        }
        let fraction =
            ((t - self.points[index].seconds) / self.config.interval_seconds).clamp(0.0, 1.0);
        let smooth = fraction * fraction * (3.0 - 2.0 * fraction);
        current + smooth * (self.points[index + 1].snr_db - current)
    }
}

/// SplitMix64 with open-interval uniforms; seed zero is valid.
pub(crate) struct Random {
    state: u64,
    spare: Option<f64>,
}
impl Random {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed,
            spare: None,
        }
    }
    pub fn uniform(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        ((z >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    pub fn normal(&mut self) -> f32 {
        if let Some(value) = self.spare.take() {
            return value as f32;
        }
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let phase = std::f64::consts::TAU * self.uniform();
        self.spare = Some(radius * phase.sin());
        (radius * phase.cos()) as f32
    }
}
