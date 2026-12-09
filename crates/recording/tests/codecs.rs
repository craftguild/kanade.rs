use kanade_recording::{Encoding, codec::Writer};
use symphonia::core::{
    codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions,
    probe::Hint,
};
fn decode(path: &std::path::Path) -> (usize, usize, u32, f64) {
    let stream = MediaSourceStream::new(
        Box::new(std::fs::File::open(path).unwrap()),
        Default::default(),
    );
    let mut hint = Hint::new();
    hint.with_extension(path.extension().unwrap().to_str().unwrap());
    let mut format = symphonia::default::get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .unwrap_or_else(|e| {
            panic!(
                "{}: {e:?}; {} bytes, header {:?}",
                path.display(),
                std::fs::metadata(path).unwrap().len(),
                &std::fs::read(path).unwrap()[..16]
            )
        })
        .format;
    let track = format.default_track().unwrap();
    let id = track.id;
    let channels = track.codec_params.channels.unwrap().count();
    let rate = track.codec_params.sample_rate.unwrap();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .unwrap();
    let mut frames = 0;
    let mut power = 0.;
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != id {
            continue;
        }
        let audio = decoder.decode(&packet).unwrap();
        frames += audio.frames();
        let mut buffer = symphonia::core::audio::SampleBuffer::<f32>::new(
            audio.capacity() as u64,
            *audio.spec(),
        );
        buffer.copy_interleaved_ref(audio);
        power += buffer
            .samples()
            .iter()
            .map(|v| (*v as f64).powi(2))
            .sum::<f64>();
    }
    (frames, channels, rate, power)
}
#[test]
fn three_formats_and_mp3_bitrate_modes_are_decodable_with_real_audio_and_final_metadata() {
    let dir = tempfile::tempdir().unwrap();
    for (format, mode) in [
        (kanade_recording::RecordingFormat::Wav, "vbr"),
        (kanade_recording::RecordingFormat::Flac, "vbr"),
        (kanade_recording::RecordingFormat::Mp3, "cbr"),
        (kanade_recording::RecordingFormat::Mp3, "abr"),
        (kanade_recording::RecordingFormat::Mp3, "vbr"),
    ] {
        let settings = Encoding {
            format,
            bitrate_mode: mode.into(),
            ..Encoding::default()
        };
        let path = dir
            .path()
            .join(format!("{format}-{mode}.{}", format.extension()));
        let mut writer = Writer::open(&path, &settings).unwrap();
        let frames = 48_000;
        for start in (0..frames).step_by(997) {
            let mut pcm = Vec::new();
            for frame in start..(start + 997).min(frames) {
                pcm.push((std::f32::consts::TAU * 440. * frame as f32 / 48_000.).sin() * 0.3);
                pcm.push((std::f32::consts::TAU * 880. * frame as f32 / 48_000.).sin() * 0.2);
            }
            writer.write(&pcm).unwrap();
        }
        writer.finish().unwrap();
        let (decoded, channels, rate, power) = decode(&path);
        assert_eq!(channels, 2, "{format}/{mode}");
        assert_eq!(rate, 48_000);
        assert!(power > 100., "{format}/{mode}");
        if format == kanade_recording::RecordingFormat::Mp3 {
            assert!((47_000..=51_000).contains(&decoded), "{decoded}");
        } else {
            assert_eq!(decoded, 48_000);
        }
    }
}
#[test]
fn flac_effort_levels_produce_valid_streams_without_accumulating_the_whole_recording() {
    let dir = tempfile::tempdir().unwrap();
    for compression in [0, 5, 8] {
        let path = dir.path().join(format!("{compression}.flac"));
        let mut writer = Writer::open(
            &path,
            &Encoding {
                format: kanade_recording::RecordingFormat::Flac,
                compression,
                ..Encoding::default()
            },
        )
        .unwrap();
        for _ in 0..20 {
            writer.write(&vec![0.1; 206]).unwrap();
        }
        writer.finish().unwrap();
        assert_eq!(decode(&path).0, 2060);
    }
}

#[test]
fn flac_final_frames_smaller_than_the_minimum_normal_block_are_decodable() {
    let dir = tempfile::tempdir().unwrap();
    for frames in 1..16 {
        let path = dir.path().join(format!("short-{frames}.flac"));
        let mut writer = Writer::open(
            &path,
            &Encoding {
                format: kanade_recording::RecordingFormat::Flac,
                ..Encoding::default()
            },
        )
        .unwrap();
        let pcm: Vec<f32> = (0..frames * 2)
            .map(|n| ((n as f32) * 0.57).sin() * 0.3)
            .collect();
        writer.write(&pcm).unwrap();
        writer.finish().unwrap();
        assert_eq!(decode(&path).0, frames);
    }
}
