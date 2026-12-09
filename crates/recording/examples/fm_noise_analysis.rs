//! Offline quiet-passage selection and matched NR comparison clips; never accesses USB.
use std::{error::Error, f64::consts::TAU, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const RATE: usize = 48_000;

fn read(path: &Path) -> Result<Vec<[f64; 2]>> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    if spec.channels != 2 || spec.sample_rate != RATE as u32 || spec.bits_per_sample != 16 {
        return Err("Expected 48 kHz stereo PCM16 comparison audio".into());
    }
    let values = reader
        .samples::<i16>()
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(values
        .chunks_exact(2)
        .map(|frame| [f64::from(frame[0]) / 32768.0, f64::from(frame[1]) / 32768.0])
        .collect())
}

fn quiet_windows(audio: &[[f64; 2]]) -> Vec<(usize, usize, f64)> {
    const BLOCK: usize = RATE / 100;
    let mut low = 0.0;
    let alpha = 1.0 - (-TAU * 3000.0 / RATE as f64).exp();
    let powers: Vec<_> = audio
        .chunks_exact(BLOCK)
        .map(|block| {
            block
                .iter()
                .map(|frame| {
                    low += alpha * ((frame[0] + frame[1]) * 0.5 - low);
                    low * low
                })
                .sum::<f64>()
                / block.len() as f64
        })
        .collect();
    let mut ranked: Vec<_> = (100..powers.len().saturating_sub(125))
        .map(|start| (start, powers[start..start + 25].iter().sum::<f64>() / 25.0))
        .collect();
    ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut selected: Vec<(usize, usize, f64)> = Vec::new();
    for (start, power) in ranked {
        let mut first = start;
        let mut last = start + 25;
        while first > 100 && powers[first - 1] <= power * 4.0 {
            first -= 1;
        }
        while last < powers.len() - 100 && powers[last] <= power * 4.0 {
            last += 1;
        }
        if selected
            .iter()
            .all(|old| old.0.abs_diff(first * BLOCK) >= RATE * 3)
        {
            let mean = powers[first..last].iter().sum::<f64>() / (last - first) as f64;
            selected.push((first * BLOCK, last * BLOCK, mean));
            if selected.len() == 3 {
                break;
            }
        }
    }
    selected
}

fn write_clip(path: &Path, audio: &[[f64; 2]]) -> Result<()> {
    let mut writer = hound::WavWriter::create(
        path,
        hound::WavSpec {
            channels: 2,
            sample_rate: RATE as u32,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    for frame in audio {
        for value in frame {
            writer.write_sample((value * 32768.0).round().clamp(-32768.0, 32767.0) as i16)?;
        }
    }
    writer.finalize()?;
    Ok(())
}

fn tails(audio: &[[f64; 2]], channel: usize) -> f64 {
    const SIZE: usize = 512;
    let window: Vec<_> = (0..SIZE)
        .map(|n| 0.5 - 0.5 * (TAU * n as f64 / SIZE as f64).cos())
        .collect();
    let mut total = 0.0;
    for bin in 32..128 {
        let coefficient = 2.0 * (TAU * bin as f64 / SIZE as f64).cos();
        let mut sum = 0.0;
        let mut squared = 0.0;
        let mut count = 0;
        for start in (0..audio.len() - SIZE).step_by(SIZE / 2) {
            let (mut previous, mut older) = (0.0, 0.0);
            for (n, frame) in audio[start..start + SIZE].iter().enumerate() {
                let value = frame[channel] * window[n] + coefficient * previous - older;
                older = previous;
                previous = value;
            }
            let power =
                (previous * previous + older * older - coefficient * previous * older).max(0.0);
            sum += power;
            squared += power * power;
            count += 1;
        }
        total += count as f64 * squared / sum.powi(2).max(1e-30);
    }
    total / 96.0
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err(
            "Usage: fm_noise_analysis OUTPUT_DIRECTORY NR_OFF_WAV COMPARISON_WAV...".into(),
        );
    }
    let output = Path::new(&args[0]);
    std::fs::create_dir_all(output)?;
    let reference = read(Path::new(&args[1]))?;
    let windows = quiet_windows(&reference);
    drop(reference);
    let mut quiet_peak = 0.0f64;
    for path in &args[2..] {
        let audio = read(Path::new(path))?;
        for &(start, end, _) in &windows {
            for frame in audio
                .get(start..end)
                .ok_or("Comparison audio lengths differ")?
            {
                quiet_peak = quiet_peak.max(frame[0].abs()).max(frame[1].abs());
            }
        }
    }
    let diagnostic_gain = 10.0f64.powf(18.0 / 20.0).min(0.95 / quiet_peak.max(1e-12));
    let mut results = Vec::new();
    for (variant, path) in args[1..].iter().enumerate() {
        let path = Path::new(path);
        let name = path.file_stem().ok_or("No audio name")?.to_string_lossy();
        let audio = read(path)?;
        let mut diagnostic = Vec::new();
        for (rank, &(start, end, program_power)) in windows.iter().enumerate() {
            let quiet = audio
                .get(start..end)
                .ok_or("Comparison audio lengths differ")?;
            if variant > 0 {
                if !diagnostic.is_empty() {
                    diagnostic.extend(vec![[0.0; 2]; RATE * 15 / 100]);
                }
                for (n, frame) in quiet.iter().enumerate() {
                    let fade =
                        ((n + 1).min(quiet.len() - n) as f64 / (RATE as f64 * 0.005)).min(1.0);
                    diagnostic.push([
                        frame[0] * diagnostic_gain * fade,
                        frame[1] * diagnostic_gain * fade,
                    ]);
                }
            }
            let rms: Vec<_> = [0, 1]
                .map(|channel| {
                    10.0 * (quiet
                        .iter()
                        .map(|frame| frame[channel].powi(2))
                        .sum::<f64>()
                        / quiet.len() as f64)
                        .max(1e-30)
                        .log10()
                })
                .into();
            let clip = output.join(format!("quiet-{}-{name}.wav", rank + 1));
            write_clip(&clip, quiet)?;
            let context = output.join(format!("context-{}-{name}.wav", rank + 1));
            write_clip(
                &context,
                &audio[start - RATE / 2..(end + RATE / 2).min(audio.len())],
            )?;
            results.push(serde_json::json!({"rank":rank + 1,"variant":name,
                "quietStartSeconds":start as f64 / RATE as f64,"quietLengthSeconds":(end - start) as f64 / RATE as f64,
                "programBandDbfs":10.0 * program_power.max(1e-30).log10(),"rmsDbfs":rms,
                "spectralPowerKurtosis":[tails(quiet, 0),tails(quiet, 1)],"clip":clip,"contextClip":context,
                "diagnosticGainDb":20.0 * diagnostic_gain.log10()}));
        }
        if variant > 0 {
            write_clip(&output.join(format!("comparison-{name}.wav")), &diagnostic)?;
        }
    }
    let json = serde_json::to_string_pretty(&results)?;
    std::fs::write(output.join("analysis.json"), &json)?;
    println!("{json}");
    Ok(())
}
