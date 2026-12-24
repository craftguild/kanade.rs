use crate::{
    Result,
    archive::RfWindow,
    audio::Audio,
    config::{AUDIO_RATE, GenerateOptions, Modulation, MonoSource},
    invalid,
    noise::{NoiseSchedule, Random},
    propagation::{self, metadata::PropagationMetadata},
    resample::Kernel,
    spectra,
};
use num_complex::Complex32;
use std::f64::consts::TAU;
mod modulation;

pub(crate) struct Waveform {
    pub original: Audio,
    pub signal: Vec<Complex32>,
    pub propagated: Option<Vec<Complex32>>,
    pub noise: Vec<Complex32>,
    pub rate: u32,
    pub channels: u16,
    pub audio_gain: f64,
    pub iq_gain: f64,
    pub signal_power: f64,
    pub active_seconds: [f64; 2],
    pub schedule: NoiseSchedule,
    pub windows: Vec<RfWindow>,
    pub propagation: PropagationMetadata,
    pub stereo: Option<crate::stereo::StereoSchedule>,
}

pub(crate) fn prepare(selected: &Audio, options: &GenerateOptions) -> Result<Waveform> {
    options.validate()?;
    let selected = selected.to_rate(AUDIO_RATE)?;
    let channels = options.resolved_channels(selected.channels)?;
    let padding = (options.padding_seconds * f64::from(AUDIO_RATE)).round() as usize;
    let mut samples = vec![0.0; padding * usize::from(channels)];
    for n in 0..selected.frames() {
        let frame = selected.frame(n);
        if channels == 2 {
            samples.extend(frame.map(|x| x as f32));
        } else {
            samples.push(match options.mono_source {
                MonoSource::Mix => ((frame[0] + frame[1]) * 0.5) as f32,
                MonoSource::Left => frame[0] as f32,
                MonoSource::Right => frame[1] as f32,
            });
        }
    }
    samples.resize(samples.len() + padding * usize::from(channels), 0.0);
    let original = Audio {
        sample_rate: AUDIO_RATE,
        channels,
        samples,
    };
    let active_seconds = [
        padding as f64 / f64::from(AUDIO_RATE),
        (padding + selected.frames()) as f64 / f64::from(AUDIO_RATE),
    ];
    let schedule =
        NoiseSchedule::new(options.noise.clone(), active_seconds[1] - active_seconds[0])?;
    let (audio, audio_gain) = transmit_audio(&original, options);
    let rate = options.mode.working_rate();
    let audio = audio.to_rate(rate)?;
    let stereo = options
        .stereo_impairment
        .as_ref()
        .map(|config| {
            crate::stereo::StereoSchedule::new(
                config.clone(),
                audio.frames() as f64 / f64::from(rate),
                options.noise.seed,
            )
        })
        .transpose()?;
    let signal = modulation::modulate(&audio, options, rate, None);
    let first = (active_seconds[0] * f64::from(rate)).round() as usize;
    let last = (active_seconds[1] * f64::from(rate)).round() as usize;
    let in_band = spectra::transform(&signal, |bin, size, value| {
        if bin.min(size - bin) as f32 * rate as f32 / size as f32 > options.bandwidth_hz * 0.5 {
            *value = Complex32::default();
        }
    });
    let signal_power = power(&in_band[first..last]);
    if signal_power < 1e-20 {
        return Err(invalid("No transmitted RF power in the source interval").into());
    }
    let impaired = stereo
        .as_ref()
        .map(|schedule| modulation::modulate(&audio, options, rate, Some(schedule)));
    let propagated = if !options.propagation.is_disabled() {
        Some(propagation::apply(
            impaired.as_deref().unwrap_or(&signal),
            rate,
            &options.propagation,
            options.noise.seed,
        )?)
    } else {
        impaired
    };
    let mut random = Random::new(options.noise.seed ^ 0x6e6f_6973_6500_0001);
    let raw: Vec<_> = (0..signal.len())
        .map(|_| Complex32::new(random.normal(), random.normal()))
        .collect();
    let mut noise = spectra::lowpass(&raw, rate, options.bandwidth_hz * 0.5);
    let normalization = power(&noise[first..last]).sqrt();
    for (n, value) in noise.iter_mut().enumerate() {
        let snr = schedule.snr_at(n as f64 / f64::from(rate) - active_seconds[0]);
        *value *= (signal_power / 10f64.powf(snr / 10.0)).sqrt() as f32 / normalization as f32;
    }
    let received = propagated.as_deref().unwrap_or(&signal);
    let peak = signal
        .iter()
        .zip(received)
        .zip(&noise)
        .fold(0.0f32, |peak, ((original, s), n)| {
            peak.max(original.norm())
                .max(s.norm())
                .max((*s + *n).norm())
        });
    // One common headroom factor for clean/noisy paths, including interpolation overshoot.
    let iq_gain = 0.45 / f64::from(peak.max(1e-20));
    let mut windows = Vec::new();
    let size = (rate / 4) as usize;
    for start in (0..noise.len()).step_by(size) {
        let end = (start + size).min(noise.len());
        let duration_seconds = (end - start) as f64 / f64::from(rate);
        let start_seconds = start as f64 / f64::from(rate);
        windows.push(RfWindow {
            start_seconds,
            duration_seconds,
            target_snr_db: schedule
                .snr_at(start_seconds + duration_seconds * 0.5 - active_seconds[0]),
            realized_snr_db_prequant: 10.0
                * (signal_power / power(&noise[start..end]).max(1e-30)).log10(),
        });
    }
    let received_in_band = if propagated.is_some() {
        spectra::transform(received, |bin, size, value| {
            if bin.min(size - bin) as f32 * rate as f32 / size as f32 > options.bandwidth_hz * 0.5 {
                *value = Complex32::default();
            }
        })
    } else {
        in_band
    };
    let noise_in_band = spectra::transform(&noise, |bin, size, value| {
        if bin.min(size - bin) as f32 * rate as f32 / size as f32 > options.bandwidth_hz * 0.5 {
            *value = Complex32::default();
        }
    });
    let propagation = PropagationMetadata::observe(
        &options.propagation,
        options.noise.seed,
        rate,
        &received_in_band,
        &noise_in_band,
    );
    Ok(Waveform {
        original,
        signal,
        propagated,
        noise,
        rate,
        channels,
        audio_gain,
        iq_gain,
        signal_power,
        active_seconds,
        schedule,
        windows,
        propagation,
        stereo,
    })
}

fn transmit_audio(original: &Audio, options: &GenerateOptions) -> (Audio, f64) {
    let cutoff = match options.mode {
        Modulation::Wfm => 15_000.0,
        Modulation::Nfm => 3_200.0,
        Modulation::Am | Modulation::Dsb => (options.bandwidth_hz * 0.45).clamp(1_200.0, 15_000.0),
        Modulation::Usb | Modulation::Lsb => options.bandwidth_hz - 100.0,
    };
    let mut output = original.clone();
    let channels = usize::from(original.channels);
    for c in 0..channels {
        let alpha = if options.emphasis_us > 0.0 {
            1.0 - (-1.0 / (AUDIO_RATE as f32 * options.emphasis_us * 1e-6)).exp()
        } else {
            1.0
        };
        let mut previous = 0.0;
        let values: Vec<_> = original
            .samples
            .chunks_exact(channels)
            .map(|s| {
                let value = (s[c] - (1.0 - alpha) * previous) / alpha;
                previous = s[c];
                Complex32::new(value, 0.0)
            })
            .collect();
        let filtered = spectra::lowpass(&values, AUDIO_RATE, cutoff);
        for (n, value) in filtered.iter().enumerate() {
            output.samples[n * channels + c] = value.re;
        }
    }
    let peak = output
        .samples
        .iter()
        .map(|x| x.abs())
        .fold(0.0f32, f32::max);
    let gain = if peak > 1e-20 {
        (if options.mode == Modulation::Wfm {
            0.9
        } else {
            1.0
        }) / peak
    } else {
        1.0
    };
    output.samples.iter_mut().for_each(|x| *x *= gain);
    (output, f64::from(gain))
}
fn power(values: &[Complex32]) -> f64 {
    values.iter().map(|x| f64::from(x.norm_sqr())).sum::<f64>() / values.len() as f64
}

pub(crate) struct IqInterpolator<'a> {
    waveform: &'a Waveform,
    kernel: Kernel,
    phase: num_complex::Complex64,
    step: num_complex::Complex64,
    cursor: u64,
    frames: u64,
    rate: u32,
}
impl<'a> IqInterpolator<'a> {
    pub fn total_frames(&self) -> u64 {
        self.frames
    }

    pub fn new(waveform: &'a Waveform, rate: u32) -> Self {
        let angle = TAU * f64::from(crate::config::OFFSET_HZ) / f64::from(rate);
        Self {
            waveform,
            kernel: Kernel::new(waveform.rate, rate),
            phase: num_complex::Complex64::new(1.0, 0.0),
            step: num_complex::Complex64::from_polar(1.0, angle),
            cursor: 0,
            frames: (waveform.signal.len() as f64 * f64::from(rate) / f64::from(waveform.rate))
                .round() as u64,
            rate,
        }
    }
    pub fn next(&mut self, with_reference: bool) -> Option<(Option<Complex32>, Complex32)> {
        if self.cursor >= self.frames {
            return None;
        }
        let position = self.cursor as f64 * f64::from(self.waveform.rate) / f64::from(self.rate);
        let carrier = Complex32::new(self.phase.re as f32, self.phase.im as f32)
            * self.waveform.iq_gain as f32;
        let signal =
            with_reference.then(|| self.kernel.complex(&self.waveform.signal, position) * carrier);
        let received = match &self.waveform.propagated {
            Some(data) => self.kernel.complex(data, position) * carrier,
            None => signal
                .unwrap_or_else(|| self.kernel.complex(&self.waveform.signal, position) * carrier),
        };
        let noise = self.kernel.complex(&self.waveform.noise, position) * carrier;
        self.phase *= self.step;
        self.cursor += 1;
        if self.cursor.is_multiple_of(65_536) {
            self.phase /= self.phase.norm();
        }
        Some((signal, received + noise))
    }
}
