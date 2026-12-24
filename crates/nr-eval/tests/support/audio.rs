#![allow(dead_code)]
use kanade_nr_eval::audio::Audio;
use std::{f64::consts::TAU, path::Path};
pub fn source(seconds: f64) -> Audio {
    let samples = (0..(48_000.0 * seconds).round() as usize)
        .flat_map(|n| {
            let t = n as f64 / 48_000.0;
            [
                (0.12 * (TAU * 997.0 * t).sin()) as f32,
                (0.09 * (TAU * 2203.0 * t).sin()) as f32,
            ]
        })
        .collect();
    Audio {
        sample_rate: 48_000,
        channels: 2,
        samples,
    }
}
pub fn wav(path: &Path, audio: &Audio) {
    let mut writer = hound::WavWriter::create(
        path,
        hound::WavSpec {
            channels: audio.channels,
            sample_rate: audio.sample_rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for sample in &audio.samples {
        writer.write_sample(*sample).unwrap();
    }
    writer.finalize().unwrap();
}
pub fn flac(path: &Path, audio: &Audio) {
    use flacenc::{component::BitRepr, error::Verify};
    let config = flacenc::config::Encoder::default().into_verified().unwrap();
    let samples: Vec<i32> = audio
        .samples
        .iter()
        .map(|x| (x * 32768.0).round() as i32)
        .collect();
    let source = flacenc::source::MemSource::from_samples(
        &samples,
        audio.channels as usize,
        16,
        audio.sample_rate as usize,
    );
    let mut stream = flacenc::encode_with_fixed_block_size(&config, source, 4096).unwrap();
    // The final short frame does not change a fixed-block stream's block size.
    stream
        .stream_info_mut()
        .set_block_sizes(4096, 4096)
        .unwrap();
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).unwrap();
    std::fs::write(path, sink.as_slice()).unwrap();
}
