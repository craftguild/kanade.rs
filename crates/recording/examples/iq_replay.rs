//! Replay a kanade SigMF capture through the current DSP without claiming USB.
use kanade_recording::{
    Encoding, RecordingFormat,
    codec::{
        Writer,
        iq::{CONTEXT_NAME, DATA_NAME, Metadata},
    },
};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const METADATA_BYTES_LIMIT: u64 = 65_536;
const CHUNK_BYTES: usize = 65_536;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("Usage: iq_replay CAPTURE.sigmf NEW_OUTPUT_DIRECTORY".into());
    }
    replay(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))
}

fn replay(input: &std::path::Path, directory: &std::path::Path) -> Result<()> {
    let mut archive = tar::Archive::new(File::open(input)?);
    let (mut data, mut metadata) = (None, None);
    for entry in archive.entries_with_seek()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().into_owned();
        if name == DATA_NAME && entry.header().entry_type().is_file() {
            data = Some((entry.raw_file_position(), entry.size()));
        } else if name == CONTEXT_NAME && entry.size() <= METADATA_BYTES_LIMIT {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            metadata = Some(serde_json::from_slice::<Metadata>(&bytes)?);
        }
    }
    let metadata = metadata.ok_or("Missing kanade capture metadata")?;
    let (position, length) = data.ok_or("Missing raw I/Q dataset")?;
    if metadata.version != 1
        || metadata.capture.sample_rate == 0
        || metadata.sample_count.checked_mul(2) != Some(length)
    {
        return Err("Inconsistent I/Q capture metadata or data length".into());
    }
    metadata.request.validate()?;
    let mut file = archive.into_inner();
    file.seek(SeekFrom::Start(position))?;
    let mut source = file.take(length);
    std::fs::create_dir(directory)?;
    let mut pipelines = Vec::new();
    for reduce in [false, true] {
        let mut config = metadata
            .request
            .tuning
            .config(metadata.capture.sample_rate, metadata.capture.center_hz)?;
        config.options.noise_reduction = reduce;
        let receiver = kanade_dsp::Receiver::new(config).map_err(|e| e.to_string())?;
        let name = if reduce { "nr-on.wav" } else { "nr-off.wav" };
        let writer = Writer::open(
            &directory.join(name),
            &Encoding {
                format: RecordingFormat::Wav,
                ..Default::default()
            },
        )?;
        pipelines.push((receiver, writer));
    }
    let mut remaining = length;
    let mut buffer = vec![0; CHUNK_BYTES];
    while remaining != 0 {
        let count = remaining.min(CHUNK_BYTES as u64) as usize;
        source.read_exact(&mut buffer[..count])?;
        for (receiver, writer) in &mut pipelines {
            writer.write(
                &receiver
                    .process(&buffer[..count])
                    .map_err(|e| e.to_string())?,
            )?;
        }
        remaining -= count as u64;
    }
    for (_, writer) in pipelines {
        writer.finish()?;
    }
    println!(
        "Replayed {} samples at {} S/s, RF center {} Hz, selected {} Hz into {}. NR latency is retained; gain is not normalized.",
        metadata.sample_count,
        metadata.capture.sample_rate,
        metadata.capture.center_hz,
        metadata.request.tuning.frequency,
        directory.display()
    );
    Ok(())
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;
#[cfg(test)]
mod tests {
    use super::*;
    use kanade_recording::codec::iq::{CaptureInfo, Iq};
    #[test]
    fn captured_iq_replays_through_both_nr_settings_into_valid_audio() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sigmf");
        let mut request = common::schedule().request;
        request.encoding.format = RecordingFormat::Iq;
        let center = request.tuning.frequency + 180_000;
        let rate = 1_024_000;
        let mut writer = Iq::open(
            &path,
            Metadata {
                version: 1,
                run_id: "replay".into(),
                part: 0,
                request,
                capture: CaptureInfo {
                    sample_rate: rate,
                    center_hz: center,
                    generation: 1,
                    host_started_at: kanade_recording::now(),
                },
                sample_offset: 0,
                sample_count: 0,
            },
        )
        .unwrap();
        let mut phase = 0.0_f64;
        let mut data = Vec::new();
        for n in 0..rate / 5 {
            let t = f64::from(n) / f64::from(rate);
            let program = 0.2 * (std::f64::consts::TAU * 1000. * t).sin();
            phase = (phase
                + std::f64::consts::TAU * (-180_000. + 75_000. * program) / f64::from(rate))
            .rem_euclid(std::f64::consts::TAU);
            data.extend([
                (127.5 + 51. * phase.cos()).round() as u8,
                (127.5 + 51. * phase.sin()).round() as u8,
            ]);
        }
        writer.write(&data).unwrap();
        writer.finish().unwrap();
        let output = dir.path().join("replay");
        replay(&path, &output).unwrap();
        for name in ["nr-off.wav", "nr-on.wav"] {
            let mut wav = hound::WavReader::open(output.join(name)).unwrap();
            assert_eq!(wav.spec().sample_rate, 48_000);
            assert_eq!(wav.spec().channels, 2);
            assert!((wav.duration() as i64 - 9600).abs() <= 4);
            assert!(
                wav.samples::<i16>()
                    .map(|s| i32::from(s.unwrap()).abs())
                    .max()
                    .unwrap()
                    > 1000
            );
        }
    }
}
