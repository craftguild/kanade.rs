use super::number;
use kanade_nr_eval::{
    Result,
    propagation::{Diffraction, PropagationOptions, Reflection, Refraction, Scattering, Shadowing},
};
use std::collections::BTreeMap;

pub(super) fn is_flag(key: &str) -> bool {
    [
        "reflection",
        "diffraction",
        "scattering",
        "refraction",
        "shadowing",
    ]
    .iter()
    .any(|name| key == format!("--multipath-{name}"))
}
pub(super) fn parse(values: &mut BTreeMap<String, String>) -> Result<PropagationOptions> {
    let mut options = PropagationOptions::default();
    if enabled(values, "reflection")? {
        let mut x = Reflection::default();
        fields(
            values,
            "reflection",
            &mut [
                ("delay-us", &mut x.delay_us),
                ("level-db", &mut x.level_db),
                ("phase-deg", &mut x.phase_deg),
                ("doppler-hz", &mut x.doppler_hz),
            ],
        )?;
        options.reflection = Some(x);
    }
    if enabled(values, "diffraction")? {
        let mut x = Diffraction::default();
        fields(
            values,
            "diffraction",
            &mut [
                ("fresnel-v", &mut x.fresnel_v),
                ("variation-v", &mut x.variation_v),
                ("interval", &mut x.interval),
            ],
        )?;
        options.diffraction = Some(x);
    }
    if enabled(values, "scattering")? {
        let mut x = Scattering::default();
        number(values, "--multipath-scattering-paths", &mut x.paths)?;
        fields(
            values,
            "scattering",
            &mut [
                ("level-db", &mut x.level_db),
                ("delay-spread-us", &mut x.delay_spread_us),
                ("doppler-hz", &mut x.doppler_hz),
            ],
        )?;
        options.scattering = Some(x);
    }
    if enabled(values, "refraction")? {
        let mut x = Refraction::default();
        fields(
            values,
            "refraction",
            &mut [
                ("delay-us", &mut x.delay_us),
                ("variation-us", &mut x.variation_us),
                ("interval", &mut x.interval),
                ("carrier-hz", &mut x.carrier_hz),
            ],
        )?;
        options.refraction = Some(x);
    }
    if enabled(values, "shadowing")? {
        let mut x = Shadowing::default();
        fields(
            values,
            "shadowing",
            &mut [
                ("loss-db", &mut x.loss_db),
                ("variation-db", &mut x.variation_db),
                ("interval", &mut x.interval),
            ],
        )?;
        options.shadowing = Some(x);
    }
    Ok(options)
}
fn enabled(values: &mut BTreeMap<String, String>, name: &str) -> Result<bool> {
    let flag = format!("--multipath-{name}");
    let enabled = values.remove(&flag).is_some();
    if !enabled && values.keys().any(|k| k.starts_with(&format!("{flag}-"))) {
        return Err(super::invalid_cli(format!("Detailed {name} options require {flag}")).into());
    }
    Ok(enabled)
}
fn fields(
    values: &mut BTreeMap<String, String>,
    model: &str,
    fields: &mut [(&str, &mut f64)],
) -> Result<()> {
    for (name, value) in fields {
        number(values, &format!("--multipath-{model}-{name}"), *value)?;
    }
    Ok(())
}
