use kanade_nr_eval::{
    Result,
    config::{GenerateOptions, Modulation},
    evaluate::EvaluateOptions,
};
use serde::de::DeserializeOwned;
use std::{collections::BTreeMap, path::PathBuf};
mod propagation;
mod stereo;
#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GenerateFormat {
    #[default]
    Sigmf,
    Wav,
}

pub const HELP: &str = "Usage: kanade-nr-eval [--help | --version | sbom | generate | test]\n\nCommands:\n  generate  Generate a reference SigMF or listening WAV from WAV/FLAC\n  test      Compare externally processed WAV/FLAC with a reference SigMF\n  sbom      Print the embedded CycloneDX SBOM\n\nUse generate --help or test --help for options.\n";
pub const GENERATE_HELP: &str = "Usage: kanade-nr-eval generate --input FILE --output FILE [OPTIONS]\n\n  --format FORMAT         sigmf (default) or wav (NR OFF listening audio)\n  --mode MODE             wfm (default), nfm, am, dsb, usb, lsb\n  --channels MODE         auto (default), mono, stereo (WFM/AM)\n  --mono-source SOURCE    mix (default), left, right; before modulation\n  --start SEC             Source start (default: 0)\n  --duration SEC          Source duration (default: 10)\n  --padding SEC           Known silence before/after (default: 1)\n  --iq-rate HZ            I/Q sample rate (default: 2400000)\n  --bandwidth-hz HZ       RF receive bandwidth (mode-specific default)\n  --noise-mode MODE       specified (default) or range\n  --rf-snr-db DB          Fixed in-channel RF S/N (default: 20)\n  --rf-snr-range MIN:MAX   Required with range; values are dB\n  --variation MODE        continuous (default) or step, with range\n  --interval SEC          Noise target update interval (default: 2)\n  --seed INTEGER          Reproducible target/noise seed (default: 1)\n  --deviation-hz HZ       FM deviation (WFM: 75000, NFM: 2500)\n  --emphasis-us VALUE     FM emphasis: 0, 50, 75 (WFM: 50, NFM: 0)\n  --pilot MODE            WFM/AM: auto (default), on, off\n  --am-depth VALUE        AM modulation depth (default: 0.8)\n\nStereo impairment (pilot-bearing stereo WFM/AM only):\n  --stereo-side-gain G     Difference amplitude gain: 0..1 (default: 1)\n  --stereo-side-gain-range MIN:MAX  Independent random difference gains\n  --stereo-pilot-gain G    Identifier amplitude gain: 0..1 (default: 1)\n  --stereo-pilot-gain-range MIN:MAX Independent random identifier gains\n  --stereo-variation MODE continuous (default) or step; requires a gain\n  --stereo-interval SEC   Gain target update interval (default: 2)\n\nPropagation flags (no value; default: all disabled):\n  --multipath-reflection\n    --multipath-reflection-delay-us US     5.0 microseconds\n    --multipath-reflection-level-db DB     -6.0 relative power\n    --multipath-reflection-phase-deg DEG   90.0 initial phase\n    --multipath-reflection-doppler-hz HZ   2.0 relative shift\n  --multipath-diffraction\n    --multipath-diffraction-fresnel-v V    1.0 knife-edge parameter\n    --multipath-diffraction-variation-v V  0.5 half-range\n    --multipath-diffraction-interval SEC   2.0 update interval\n  --multipath-scattering\n    --multipath-scattering-paths N         8 extra paths (1..32)\n    --multipath-scattering-level-db DB     -10.0 total relative power\n    --multipath-scattering-delay-spread-us US  2.0 maximum delay\n    --multipath-scattering-doppler-hz HZ   3.0 maximum shift\n  --multipath-refraction\n    --multipath-refraction-delay-us US    5.0 mean delay\n    --multipath-refraction-variation-us US 0.05 half-range\n    --multipath-refraction-interval SEC   2.0 update interval\n    --multipath-refraction-carrier-hz HZ  100000000 nominal RF carrier\n  --multipath-shadowing\n    --multipath-shadowing-loss-db DB      12.0 mean attenuation\n    --multipath-shadowing-variation-db DB  4.0 half-range\n    --multipath-shadowing-interval SEC    2.0 update interval\nDetails require their model flag. Models use independent streams from --seed.\nOrder: reflection, diffraction, scattering, refraction, shadowing.\n\nSmaller RF S/N means more noise. Range targets are uniform in dB.\nSigMF contains I/Q, clean/noisy PCM references and generation metadata.\nWAV contains the noisy NR OFF audio at 48 kHz, including padding.\n";
pub const TEST_HELP: &str = "Usage: kanade-nr-eval test --reference FILE.sigmf --processed FILE [OPTIONS]\n\n  --reference FILE        Generated reference SigMF\n  --processed FILE        Externally NR-processed mono/stereo WAV/FLAC\n  --output FILE           Save the complete JSON report (optional)\n  --format FORMAT         stdout: text (default) or json\n  --delay-ms VALUE        Common output delay; default: auto, +/-500 ms\n\nNo NR algorithm, parameter search, ranking or quality pass threshold is run.\nUndefined measurements include an explicit reason.\n";
pub enum Command {
    Help(&'static str, bool),
    Version,
    Sbom,
    Generate {
        input: PathBuf,
        output: PathBuf,
        format: GenerateFormat,
        options: Box<GenerateOptions>,
    },
    Test {
        reference: PathBuf,
        processed: PathBuf,
        output: Option<PathBuf>,
        json: bool,
        options: EvaluateOptions,
    },
}
pub fn parse(args: &[String]) -> Result<Command> {
    let Some((command, rest)) = args.split_first() else {
        return Ok(Command::Help(HELP, true));
    };
    if args.len() == 1 {
        match command.as_str() {
            "--help" | "-h" => return Ok(Command::Help(HELP, true)),
            "--version" | "-V" => return Ok(Command::Version),
            "sbom" => return Ok(Command::Sbom),
            _ => {}
        }
    }
    let help = match command.as_str() {
        "generate" => GENERATE_HELP,
        "test" => TEST_HELP,
        _ => return Err(invalid_cli("Unknown command; use --help").into()),
    };
    if rest.iter().any(|x| x == "--help" || x == "-h") {
        return Ok(Command::Help(help, false));
    }
    let mut values = BTreeMap::new();
    let mut tokens = rest.iter();
    while let Some(key) = tokens.next() {
        if !key.starts_with("--") {
            return Err(invalid_cli("Expected --option VALUE; use subcommand --help").into());
        }
        let value = if command == "generate" && propagation::is_flag(key) {
            "true".to_owned()
        } else {
            let value = tokens
                .next()
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| invalid_cli(format!("Missing value for {key}")))?;
            value.clone()
        };
        if values.insert(key.clone(), value).is_some() {
            return Err(invalid_cli(format!("Duplicate option: {key}")).into());
        }
    }
    let parsed = if command == "generate" {
        let input = path(&mut values, "--input")?;
        let output = path(&mut values, "--output")?;
        let format = choice(&mut values, "--format")?.unwrap_or_default();
        let mode: Modulation = choice(&mut values, "--mode")?.unwrap_or(Modulation::Wfm);
        let mut options = GenerateOptions::for_mode(mode);
        if let Some(x) = choice(&mut values, "--channels")? {
            options.channels = x;
        }
        if let Some(x) = choice(&mut values, "--mono-source")? {
            options.mono_source = x;
        }
        number(&mut values, "--start", &mut options.start_seconds)?;
        number(&mut values, "--duration", &mut options.duration_seconds)?;
        number(&mut values, "--padding", &mut options.padding_seconds)?;
        number(&mut values, "--iq-rate", &mut options.iq_rate)?;
        number(&mut values, "--bandwidth-hz", &mut options.bandwidth_hz)?;
        if let Some(x) = choice(&mut values, "--noise-mode")? {
            options.noise.mode = x;
        }
        let range = values.remove("--rf-snr-range");
        let fixed = values.contains_key("--rf-snr-db");
        let variable = values.contains_key("--variation") || values.contains_key("--interval");
        if options.noise.mode == kanade_nr_eval::noise::NoiseMode::Range {
            let range =
                range.ok_or_else(|| invalid_cli("range requires --rf-snr-range MIN:MAX"))?;
            let (a, b) = range
                .split_once(':')
                .ok_or_else(|| invalid_cli("Expected MIN:MAX"))?;
            options.noise.range_db = [a.parse()?, b.parse()?];
            if fixed {
                return Err(invalid_cli("--rf-snr-db applies to specified mode").into());
            }
        } else if range.is_some() || variable {
            return Err(invalid_cli("Range/variation options require --noise-mode range").into());
        }
        number(&mut values, "--rf-snr-db", &mut options.noise.snr_db)?;
        number(
            &mut values,
            "--interval",
            &mut options.noise.interval_seconds,
        )?;
        number(&mut values, "--seed", &mut options.noise.seed)?;
        if let Some(x) = choice(&mut values, "--variation")? {
            options.noise.variation = x;
        }
        let fm = matches!(mode, Modulation::Wfm | Modulation::Nfm);
        for key in ["--deviation-hz", "--emphasis-us"] {
            if !fm && values.contains_key(key) {
                return Err(invalid_cli(format!("{key} requires FM")).into());
            }
        }
        if !matches!(mode, Modulation::Wfm | Modulation::Am) && values.contains_key("--pilot") {
            return Err(invalid_cli("--pilot requires WFM or AM").into());
        }
        if mode != Modulation::Am && values.contains_key("--am-depth") {
            return Err(invalid_cli("--am-depth requires AM").into());
        }
        number(&mut values, "--deviation-hz", &mut options.deviation_hz)?;
        number(&mut values, "--emphasis-us", &mut options.emphasis_us)?;
        number(&mut values, "--am-depth", &mut options.am_depth)?;
        if let Some(x) = choice(&mut values, "--pilot")? {
            options.pilot = x;
        }
        options.propagation = propagation::parse(&mut values)?;
        options.stereo_impairment = stereo::parse(&mut values)?;
        options.validate()?;
        if options.stereo_impairment.is_none() {
            options.resolved_channels(1)?;
        }
        Command::Generate {
            input,
            output,
            format,
            options: Box::new(options),
        }
    } else {
        let reference = path(&mut values, "--reference")?;
        let processed = path(&mut values, "--processed")?;
        let output = values.remove("--output").map(PathBuf::from);
        let json = match values.remove("--format").as_deref().unwrap_or("text") {
            "text" => false,
            "json" => true,
            _ => return Err(invalid_cli("--format must be text or json").into()),
        };
        let delay_ms = values
            .remove("--delay-ms")
            .map(|x| x.parse::<f64>())
            .transpose()?;
        if delay_ms.is_some_and(|x| !x.is_finite()) {
            return Err(invalid_cli("Finite delay required").into());
        }
        Command::Test {
            reference,
            processed,
            output,
            json,
            options: EvaluateOptions { delay_ms },
        }
    };
    if let Some((key, _)) = values.first_key_value() {
        return Err(invalid_cli(format!("Unknown option: {key}")).into());
    }
    Ok(parsed)
}
fn path(values: &mut BTreeMap<String, String>, key: &str) -> Result<PathBuf> {
    values
        .remove(key)
        .map(PathBuf::from)
        .ok_or_else(|| invalid_cli(format!("Missing {key}")).into())
}
fn choice<T: DeserializeOwned>(
    values: &mut BTreeMap<String, String>,
    key: &str,
) -> Result<Option<T>> {
    values
        .remove(key)
        .map(|value| {
            serde_json::from_value(serde_json::Value::String(value))
                .map_err(|e| invalid_cli(format!("{key}: {e}")).into())
        })
        .transpose()
}
fn number<T: std::str::FromStr>(
    values: &mut BTreeMap<String, String>,
    key: &str,
    target: &mut T,
) -> Result<()> {
    if let Some(value) = values.remove(key) {
        *target = value
            .parse()
            .map_err(|_| invalid_cli(format!("Invalid number for {key}")))?;
    }
    Ok(())
}
fn invalid_cli(message: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message.into())
}
