//! Offline comparison of program stereo cues; input is matched 16-bit stereo WAV.
use serde::Serialize;
use std::{error::Error, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
struct Audio {
    name: String,
    rate: u32,
    frames: Vec<[f32; 2]>,
}
impl Audio {
    fn read(path: &Path) -> Result<Self> {
        let mut reader = hound::WavReader::open(path)?;
        let spec = reader.spec();
        if spec.channels != 2
            || spec.bits_per_sample != 16
            || spec.sample_format != hound::SampleFormat::Int
        {
            return Err("Expected 16-bit stereo WAV from fm_noise_probe".into());
        }
        let samples = reader
            .samples::<i16>()
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(Self {
            name: path
                .file_stem()
                .ok_or("No file name")?
                .to_string_lossy()
                .into_owned(),
            rate: spec.sample_rate,
            frames: samples
                .chunks_exact(2)
                .map(|v| [f32::from(v[0]) / 32768.0, f32::from(v[1]) / 32768.0])
                .collect(),
        })
    }
}
#[derive(Serialize)]
struct Metrics {
    mid_dbfs: f64,
    side_dbfs: f64,
    side_over_mid_db: f64,
    correlation: f64,
}
fn metrics(frames: &[[f32; 2]], rate: u32) -> Metrics {
    let alpha = |hz: f64| 1.0 - (-std::f64::consts::TAU * hz / f64::from(rate)).exp();
    let (high, low) = (alpha(200.0), alpha(4000.0));
    let (mut dc, mut band) = ([0.0; 2], [0.0; 2]);
    let (mut mid, mut side, mut left, mut right, mut cross) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for frame in frames {
        for channel in 0..2 {
            dc[channel] += high * (f64::from(frame[channel]) - dc[channel]);
            band[channel] += low * (f64::from(frame[channel]) - dc[channel] - band[channel]);
        }
        mid += ((band[0] + band[1]) * 0.5).powi(2);
        side += ((band[0] - band[1]) * 0.5).powi(2);
        left += band[0].powi(2);
        right += band[1].powi(2);
        cross += band[0] * band[1];
    }
    let db = |power: f64| 10.0 * power.max(1e-20).log10();
    Metrics {
        mid_dbfs: db(mid / frames.len() as f64),
        side_dbfs: db(side / frames.len() as f64),
        side_over_mid_db: db(side / mid.max(1e-20)),
        correlation: cross / (left * right).sqrt().max(1e-20),
    }
}
fn write(path: &Path, audio: &Audio, windows: &[usize], length: usize) -> Result<()> {
    write_segments(
        path,
        audio.rate,
        windows
            .iter()
            .map(|&start| &audio.frames[start..start + length]),
    )
}
fn write_segments<'a>(
    path: &Path,
    rate: u32,
    segments: impl IntoIterator<Item = &'a [[f32; 2]]>,
) -> Result<()> {
    if path.exists() {
        return Err("Comparison file already exists".into());
    }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for (number, frames) in segments.into_iter().enumerate() {
        if number != 0 {
            for _ in 0..rate / 4 {
                writer.write_sample(0i16)?;
                writer.write_sample(0i16)?;
            }
        }
        let fade = rate as usize / 200;
        for (n, frame) in frames.iter().enumerate() {
            let envelope = (n.min(frames.len() - 1 - n) as f32 / fade as f32).min(1.0);
            for sample in frame {
                writer
                    .write_sample((sample * envelope * 32767.0).clamp(-32768.0, 32767.0) as i16)?;
            }
        }
    }
    writer.finalize()?;
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err(
            "Usage: fm_stereo_analysis OUTPUT_DIRECTORY NR_OFF_WAV COMPARISON_WAV...".into(),
        );
    }
    let directory = Path::new(&args[0]);
    std::fs::create_dir_all(directory)?;
    let audio = args[1..]
        .iter()
        .map(|p| Audio::read(Path::new(p)))
        .collect::<Result<Vec<_>>>()?;
    let reference = &audio[0];
    if audio
        .iter()
        .any(|a| a.rate != reference.rate || a.frames.len() != reference.frames.len())
    {
        return Err("All comparisons must have matching sample rate and length".into());
    }
    let rate = reference.rate as usize;
    let length = rate * 6;
    if reference.frames.len() < length + 2 * rate {
        return Err("Need at least eight seconds".into());
    }
    let mut candidates: Vec<_> = (rate..reference.frames.len() - length - rate)
        .step_by(rate)
        .map(|start| {
            (
                start,
                metrics(&reference.frames[start..start + length], reference.rate),
            )
        })
        .collect();
    let maximum = candidates
        .iter()
        .map(|(_, m)| m.mid_dbfs)
        .fold(f64::NEG_INFINITY, f64::max);
    candidates.retain(|(_, m)| m.mid_dbfs > (maximum - 9.0).max(-40.0));
    candidates.sort_by(|a, b| b.1.side_over_mid_db.total_cmp(&a.1.side_over_mid_db));
    let mut selected: Vec<usize> = Vec::new();
    for (start, _) in candidates {
        if selected
            .iter()
            .all(|old| old.abs_diff(start) >= length + rate)
        {
            selected.push(start);
        }
        if selected.len() == 3 {
            break;
        }
    }
    if selected.is_empty() {
        return Err("No active program candidates found".into());
    }
    selected.sort_unstable();
    let mut report = Vec::new();
    for variant in &audio {
        let combined = directory.join(format!("stereo-comparison-{}.wav", variant.name));
        write(&combined, variant, &selected, length)?;
        for (number, &start) in selected.iter().enumerate() {
            let clip = directory.join(format!("stereo-{}-{}.wav", number + 1, variant.name));
            write(&clip, variant, &[start], length)?;
            let measured = metrics(&variant.frames[start..start + length], variant.rate);
            report.push(serde_json::json!({"variant":variant.name,"startSeconds":start as f64 / f64::from(variant.rate),"lengthSeconds":6,"metrics":measured,"clip":clip}));
        }
        println!("{}", combined.display());
    }
    let start = selected[0];
    let sequence = directory.join("comparison-sequence.wav");
    write_segments(
        &sequence,
        reference.rate,
        audio
            .iter()
            .map(|variant| &variant.frames[start..start + length]),
    )?;
    println!("{}: input order, six seconds each", sequence.display());
    std::fs::write(
        directory.join("analysis.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(())
}
