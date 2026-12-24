use craftguild_cli::{Brand, help, sbom, version};
use kanade_nr_eval::{
    Result,
    evaluate::{self, Report},
    generate,
    noise::NoiseMode,
};
use std::{io::Write, path::Path};
mod cli;
mod generation_progress;
include!(concat!(env!("OUT_DIR"), "/craftguild.rs"));

fn main() {
    if let Err(error) = run() {
        eprintln!("kanade-nr-eval: {error}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let command = cli::parse(&args)?;
    let brand = Brand {
        banner: include_str!("../../../assets/banner.txt"),
        project: "kanade",
    };
    let mut out = std::io::stdout().lock();
    match command {
        cli::Command::Help(text, true) => help(&mut out, brand, text)?,
        cli::Command::Help(text, false) => out.write_all(text.as_bytes())?,
        cli::Command::Version => version(&mut out, brand, BUILD_INFO)?,
        cli::Command::Sbom => sbom(&mut out, SBOM)?,
        cli::Command::Generate {
            input,
            output,
            format,
            options,
        } => {
            let mut progress = generation_progress::GenerationProgress::new()?;
            let (frames, rate, channels, unit, quantization) = match format {
                cli::GenerateFormat::Sigmf => {
                    let manifest =
                        generate::generate_with_progress(&input, &output, &options, |event| {
                            progress.update(event)
                        })?;
                    let iq = manifest.recordings.iter().find(|r| r.role == "iq").unwrap();
                    (
                        iq.frames,
                        iq.sample_rate,
                        manifest.channels,
                        "I/Q",
                        manifest.quantization,
                    )
                }
                cli::GenerateFormat::Wav => {
                    let audition =
                        generate::generate_wav_with_progress(&input, &output, &options, |event| {
                            progress.update(event)
                        })?;
                    (
                        audition.frames as u64,
                        audition.sample_rate,
                        audition.channels,
                        "PCM",
                        audition.quantization,
                    )
                }
            };
            drop(progress);
            writeln!(
                out,
                "Wrote {}: {} {} frames at {} S/s; {} channel(s), seed {}.",
                output.display(),
                frames,
                unit,
                rate,
                channels,
                options.noise.seed
            )?;
            match options.noise.mode {
                NoiseMode::Specified => {
                    writeln!(out, "In-channel RF S/N: {:.2} dB.", options.noise.snr_db)?
                }
                NoiseMode::Range => writeln!(
                    out,
                    "In-channel RF S/N range: {:.2}..{:.2} dB; {:?}, every {:.3} s.",
                    options.noise.range_db[0],
                    options.noise.range_db[1],
                    options.noise.variation,
                    options.noise.interval_seconds
                )?,
            }
            writeln!(
                out,
                "Clipped I/Q components: {}.",
                quantization.clipped_components
            )?;
            if let Some(stereo) = &options.stereo_impairment {
                writeln!(
                    out,
                    "Stereo amplitude gains: side {:?}, pilot {:?}; {:?}, every {:.3} s.",
                    stereo.side_gain, stereo.pilot_gain, stereo.variation, stereo.interval_seconds
                )?;
            }
            if !options.propagation.is_disabled() {
                writeln!(
                    out,
                    "Propagation: {}. RF S/N is referenced before propagation.",
                    options.propagation.order().join(" -> ")
                )?;
            }
        }
        cli::Command::Test {
            reference,
            processed,
            output,
            json,
            options,
        } => {
            eprintln!("test: verifying SigMF and measuring externally processed audio");
            let report = evaluate::evaluate(&reference, &processed, &options)?;
            let bytes = serde_json::to_vec_pretty(&report)?;
            if let Some(path) = output {
                save(&path, &bytes)?;
            }
            if json {
                out.write_all(&bytes)?;
                writeln!(out)?;
            } else {
                text_report(&mut out, &report)?;
            }
        }
    }
    out.flush()?;
    Ok(())
}
fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path).map_err(|error| error.error)?;
    Ok(())
}
fn text_report(out: &mut impl Write, report: &Report) -> Result<()> {
    let number =
        |metric: &evaluate::Metric| metric.value.map_or("N/A".into(), |x| format!("{x:.3}"));
    writeln!(
        out,
        "Output: {}; alignment {:.3} samples ({}, correlation {:.4}).",
        report.processed.channel_structure,
        report.processed.alignment.delay_samples,
        report.processed.alignment.method,
        report.processed.alignment.correlation
    )?;
    writeln!(
        out,
        "Component   Wanted gain   Reference SDR   SDR improvement"
    )?;
    for (name, component, improvement) in [
        (
            "M",
            &report.processed.measures.mid,
            &report.mid_sdr_improvement_db,
        ),
        (
            "D",
            &report.processed.measures.side,
            &report.side_sdr_improvement_db,
        ),
    ] {
        writeln!(
            out,
            "{name:<11} {:>11} {:>12} dB {:>13} dB",
            number(&component.gain),
            number(&component.reference_sdr_db),
            number(improvement)
        )?;
    }
    writeln!(
        out,
        "Relative D/M gain: {}. Mono collapse: {}. Side polarity reversed: {}.",
        number(&report.processed.measures.relative_side_gain),
        report.processed.measures.mono_collapse,
        report.processed.measures.side_polarity_reversed
    )?;
    writeln!(
        out,
        "{} time windows; {} RF S/N bands. Undefined ratios are N/A; JSON includes reasons.",
        report.time_windows.len(),
        report.rf_snr_bands.len()
    )?;
    Ok(())
}
