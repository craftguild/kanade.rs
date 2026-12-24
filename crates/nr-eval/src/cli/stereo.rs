use super::{choice, invalid_cli, number};
use kanade_nr_eval::{Result, stereo::StereoImpairmentOptions};
use std::collections::BTreeMap;

pub fn parse(values: &mut BTreeMap<String, String>) -> Result<Option<StereoImpairmentOptions>> {
    let gain_present = [
        "--stereo-side-gain",
        "--stereo-side-gain-range",
        "--stereo-pilot-gain",
        "--stereo-pilot-gain-range",
    ]
    .iter()
    .any(|x| values.contains_key(*x));
    if !gain_present {
        if values.contains_key("--stereo-variation") || values.contains_key("--stereo-interval") {
            return Err(invalid_cli("Stereo variation requires a side or pilot gain").into());
        }
        return Ok(None);
    }
    let gain =
        |values: &mut BTreeMap<String, String>, fixed: &str, range: &str| -> Result<[f64; 2]> {
            let a = values.remove(fixed);
            let b = values.remove(range);
            match (a, b) {
                (Some(_), Some(_)) => {
                    Err(invalid_cli(format!("{fixed} conflicts with {range}")).into())
                }
                (Some(x), None) => Ok([x.parse()?; 2]),
                (None, Some(x)) => {
                    let (lo, hi) = x
                        .split_once(':')
                        .ok_or_else(|| invalid_cli("Expected MIN:MAX"))?;
                    Ok([lo.parse()?, hi.parse()?])
                }
                _ => Ok([1.0; 2]),
            }
        };
    let mut config = StereoImpairmentOptions {
        side_gain: gain(values, "--stereo-side-gain", "--stereo-side-gain-range")?,
        pilot_gain: gain(values, "--stereo-pilot-gain", "--stereo-pilot-gain-range")?,
        ..Default::default()
    };
    if let Some(x) = choice(values, "--stereo-variation")? {
        config.variation = x;
    }
    number(values, "--stereo-interval", &mut config.interval_seconds)?;
    Ok(Some(config))
}
