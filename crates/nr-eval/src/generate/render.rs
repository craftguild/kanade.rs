use super::Progress;
use crate::{
    Result,
    archive::Quantization,
    audio::Audio,
    config::{AUDIO_RATE, GenerateOptions},
    waveform::{IqInterpolator, Waveform},
};
use kanade_dsp::Receiver;
use std::{fs::File, io::Write};

pub(super) struct Rendered {
    pub clean: Option<Audio>,
    pub noisy: Audio,
    pub frames: u64,
    pub quantization: Quantization,
}
pub(super) fn render(
    waveform: &Waveform,
    options: &GenerateOptions,
    mut iq: Option<&mut File>,
    progress: &mut dyn FnMut(Progress),
) -> Result<Rendered> {
    let mut clean = iq
        .is_some()
        .then(|| Receiver::new(options.receiver(waveform.channels)))
        .transpose()?;
    let mut noisy = Receiver::new(options.receiver(waveform.channels))?;
    let mut clean_pcm = Vec::new();
    let mut noisy_pcm = Vec::new();
    let mut interpolator = IqInterpolator::new(waveform, options.iq_rate);
    let total = interpolator.total_frames();
    progress(Progress::Rendering {
        completed: 0,
        total,
    });
    let mut clean_bytes = Vec::with_capacity(65_536);
    let mut noisy_bytes = Vec::with_capacity(65_536);
    let mut quantization = Quantization::default();
    let mut frames = 0u64;
    while let Some((reference, sample)) = interpolator.next(clean.is_some()) {
        if let Some(reference) = reference {
            clean_bytes.push(quantize(reference.re, None));
            clean_bytes.push(quantize(reference.im, None));
        }
        noisy_bytes.push(quantize(sample.re, Some(&mut quantization)));
        noisy_bytes.push(quantize(sample.im, Some(&mut quantization)));
        frames += 1;
        if noisy_bytes.len() == 65_536 {
            if let Some(clean) = &mut clean {
                clean_pcm.extend(clean.process(&clean_bytes)?);
            }
            noisy_pcm.extend(noisy.process(&noisy_bytes)?);
            if let Some(file) = &mut iq {
                file.write_all(&noisy_bytes)?;
            }
            progress(Progress::Rendering {
                completed: frames,
                total,
            });
            clean_bytes.clear();
            noisy_bytes.clear();
        }
    }
    if !noisy_bytes.is_empty() {
        if let Some(clean) = &mut clean {
            clean_pcm.extend(clean.process(&clean_bytes)?);
        }
        noisy_pcm.extend(noisy.process(&noisy_bytes)?);
        if let Some(file) = &mut iq {
            file.write_all(&noisy_bytes)?;
        }
        progress(Progress::Rendering {
            completed: frames,
            total,
        });
    }
    let audio = |samples: Vec<f32>| Audio {
        samples: if waveform.channels == 1 {
            samples.chunks_exact(2).map(|s| s[0]).collect()
        } else {
            samples
        },
        sample_rate: AUDIO_RATE,
        channels: waveform.channels,
    };
    Ok(Rendered {
        clean: clean.map(|_| audio(clean_pcm)),
        noisy: audio(noisy_pcm),
        frames,
        quantization,
    })
}
fn quantize(value: f32, stats: Option<&mut Quantization>) -> u8 {
    let raw = 127.5 + 127.5 * value;
    let result = raw.round().clamp(0.0, 255.0) as u8;
    if let Some(stats) = stats {
        stats.components += 1;
        stats.clipped_components += u64::from(!(-1.0..=1.0).contains(&value));
        stats.squared_error += (f64::from(result) / 127.5 - 1.0 - f64::from(value)).powi(2);
    }
    result
}
