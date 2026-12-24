use crate::{Result, invalid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PropagationOptions {
    pub reflection: Option<Reflection>,
    pub diffraction: Option<Diffraction>,
    pub scattering: Option<Scattering>,
    pub refraction: Option<Refraction>,
    pub shadowing: Option<Shadowing>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reflection {
    pub delay_us: f64,
    pub level_db: f64,
    pub phase_deg: f64,
    pub doppler_hz: f64,
}
impl Default for Reflection {
    fn default() -> Self {
        Self {
            delay_us: 5.0,
            level_db: -6.0,
            phase_deg: 90.0,
            doppler_hz: 2.0,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Diffraction {
    pub fresnel_v: f64,
    pub variation_v: f64,
    pub interval: f64,
}
impl Default for Diffraction {
    fn default() -> Self {
        Self {
            fresnel_v: 1.0,
            variation_v: 0.5,
            interval: 2.0,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scattering {
    pub paths: usize,
    pub level_db: f64,
    pub delay_spread_us: f64,
    pub doppler_hz: f64,
}
impl Default for Scattering {
    fn default() -> Self {
        Self {
            paths: 8,
            level_db: -10.0,
            delay_spread_us: 2.0,
            doppler_hz: 3.0,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Refraction {
    pub delay_us: f64,
    pub variation_us: f64,
    pub interval: f64,
    pub carrier_hz: f64,
}
impl Default for Refraction {
    fn default() -> Self {
        Self {
            delay_us: 5.0,
            variation_us: 0.05,
            interval: 2.0,
            carrier_hz: 100_000_000.0,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shadowing {
    pub loss_db: f64,
    pub variation_db: f64,
    pub interval: f64,
}
impl Default for Shadowing {
    fn default() -> Self {
        Self {
            loss_db: 12.0,
            variation_db: 4.0,
            interval: 2.0,
        }
    }
}
impl PropagationOptions {
    pub fn order(&self) -> Vec<String> {
        [
            ("reflection", self.reflection.is_some()),
            ("diffraction", self.diffraction.is_some()),
            ("scattering", self.scattering.is_some()),
            ("refraction", self.refraction.is_some()),
            ("shadowing", self.shadowing.is_some()),
        ]
        .into_iter()
        .filter(|(_, enabled)| *enabled)
        .map(|(name, _)| name.into())
        .collect()
    }
    pub fn is_disabled(&self) -> bool {
        self.order().is_empty()
    }
    pub fn validate(&self, rate: u32, duration: f64) -> Result<()> {
        if rate == 0 || !duration.is_finite() || duration <= 0.0 {
            return Err(invalid("Positive propagation rate and duration required").into());
        }
        if let Some(x) = &self.reflection {
            bound(x.delay_us, 0.0, 1000.0, "reflection delay-us")?;
            bound(x.level_db, -120.0, 120.0, "reflection level-db")?;
            if !x.phase_deg.is_finite() {
                return Err(invalid("Finite reflection phase required").into());
            }
            doppler(x.doppler_hz, rate)?;
        }
        if let Some(x) = &self.diffraction {
            curve(
                x.fresnel_v,
                x.variation_v,
                x.interval,
                duration,
                "diffraction",
            )?;
            bound(
                x.fresnel_v - x.variation_v,
                -10_000.0,
                10_000.0,
                "diffraction v minimum",
            )?;
            bound(
                x.fresnel_v + x.variation_v,
                -10_000.0,
                10_000.0,
                "diffraction v maximum",
            )?;
        }
        if let Some(x) = &self.scattering {
            if !(1..=32).contains(&x.paths) {
                return Err(invalid("Scattering paths must be 1..32").into());
            }
            bound(x.level_db, -120.0, 120.0, "scattering level-db")?;
            bound(x.delay_spread_us, 0.0, 1000.0, "scattering delay-spread-us")?;
            bound(
                x.doppler_hz,
                0.0,
                f64::from(rate) * 0.5,
                "scattering doppler-hz",
            )?;
            doppler(x.doppler_hz, rate)?;
        }
        if let Some(x) = &self.refraction {
            curve(
                x.delay_us,
                x.variation_us,
                x.interval,
                duration,
                "refraction",
            )?;
            bound(
                x.delay_us - x.variation_us,
                0.0,
                1000.0,
                "refraction delay minimum",
            )?;
            bound(
                x.delay_us + x.variation_us,
                0.0,
                1000.0,
                "refraction delay maximum",
            )?;
            bound(x.carrier_hz, 1.0, 10_000_000_000.0, "refraction carrier-hz")?;
            let slope = 3.0 * x.variation_us * 1e-6 / x.interval;
            if slope >= 1.0 {
                return Err(invalid("Refraction delay would reverse time").into());
            }
            doppler(x.carrier_hz * slope, rate)?;
        }
        if let Some(x) = &self.shadowing {
            curve(x.loss_db, x.variation_db, x.interval, duration, "shadowing")?;
            bound(
                x.loss_db - x.variation_db,
                0.0,
                120.0,
                "shadowing loss minimum",
            )?;
            bound(
                x.loss_db + x.variation_db,
                0.0,
                120.0,
                "shadowing loss maximum",
            )?;
        }
        Ok(())
    }
}
fn bound(x: f64, min: f64, max: f64, name: &str) -> Result<()> {
    if !x.is_finite() || !(min..=max).contains(&x) {
        return Err(invalid(format!("{name} must be finite and within {min}..{max}")).into());
    }
    Ok(())
}
fn doppler(x: f64, rate: u32) -> Result<()> {
    if !x.is_finite() || x.abs() >= f64::from(rate) * 0.5 {
        return Err(
            invalid("Propagation Doppler must be below the working Nyquist frequency").into(),
        );
    }
    Ok(())
}
fn curve(center: f64, span: f64, interval: f64, duration: f64, name: &str) -> Result<()> {
    if !center.is_finite()
        || !span.is_finite()
        || span < 0.0
        || !interval.is_finite()
        || interval <= 0.0
        || (span > 0.0 && (duration / interval).ceil() + 1.0 > 1_000_000.0)
    {
        return Err(invalid(format!(
            "Invalid {name} variation or too many control points"
        ))
        .into());
    }
    Ok(())
}
