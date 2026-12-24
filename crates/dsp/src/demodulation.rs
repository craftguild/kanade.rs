use crate::SquelchMode;
use crate::{AudioMode, Mode, NrApplication, NrStatus, Receiver};
use nr_core::OriginalIq;
use num_complex::Complex32;
use std::f32::consts::TAU;
impl Receiver {
    pub(super) fn demodulate(
        &mut self,
        sample: Complex32,
        original: OriginalIq<'_>,
        output: &mut Vec<f32>,
    ) {
        let sample = if let Some(filter) = &mut self.sideband {
            filter.push(sample)
        } else {
            self.channel.push(sample, true)
        };
        if self.config.mode == Mode::Am {
            self.am_stereo.observe(sample);
        }
        let sample = self.noise_reduction.iq(sample, original, self.epoch);
        self.power += 0.001 * (sample.norm_sqr() - self.power);
        let mut reference = [0.0; 2];
        let audio = if self.config.mode == Mode::Am {
            let envelope = sample.norm();
            self.am_dc += 0.001 * (envelope - self.am_dc);
            if let Some(nr) = &mut self.baseband_nr {
                let components = self.am_stereo.components(sample, envelope - self.am_dc);
                let control = crate::baseband_nr::StereoControl {
                    blend: self.am_stereo.blend(self.config.options.audio_mode),
                    qualified: self.am_stereo.observation().carrier_locked,
                    active: self.am_stereo.audible(self.config.options.audio_mode),
                };
                nr.push(
                    components,
                    control,
                    original,
                    self.noise_reduction.stamp(self.epoch),
                )
            } else {
                self.am_stereo.decode(
                    sample,
                    envelope - self.am_dc,
                    self.config.options.audio_mode,
                )
            }
        } else if self.config.mode.is_fm() {
            let product = sample * self.previous.conj();
            let mpx = product.arg() * self.decimator.rate
                / (TAU
                    * if self.config.mode == Mode::Nfm {
                        5000.0
                    } else {
                        75_000.0
                    });
            self.previous = sample;
            // Carrier detuning becomes DC after phase discrimination. Remove
            // it before stereo decoding, audio playback and RMS metering.
            self.fm_dc += self.fm_dc_alpha * (mpx - self.fm_dc);
            let mpx = mpx - self.fm_dc;
            self.noise_low += self.fm_noise_alpha * (mpx - self.noise_low);
            self.noise_power += 0.001 * ((mpx - self.noise_low).powi(2) - self.noise_power);
            let mpx_before_nr = mpx;
            let mpx = self.noise_reduction.multiplex(mpx, original, self.epoch);
            if self.config.mode.is_wfm() {
                let (stereo, quadratures) = self.stereo.push(
                    mpx,
                    mpx_before_nr,
                    self.config.options.audio_mode,
                    self.noise_reduction.delayed_pilot(),
                );
                reference = quadratures;
                stereo
            } else {
                [mpx; 2]
            }
        } else if self.config.mode == Mode::Raw {
            [sample.re, sample.im]
        } else if self.config.mode == Mode::Cw {
            self.bfo = (self.bfo + TAU * 700.0 / self.decimator.rate).rem_euclid(TAU);
            [(sample * Complex32::from_polar(1.0, self.bfo)).re; 2]
        } else if self.config.mode == Mode::Dsb {
            let rotated = sample * Complex32::from_polar(1.0, -self.costas);
            self.costas = (self.costas + 0.005 * (rotated * rotated).arg() * 0.5).rem_euclid(TAU);
            [rotated.re; 2]
        } else {
            [sample.re; 2]
        };
        let mute = match self.config.options.squelch_mode {
            SquelchMode::Off => false,
            SquelchMode::Power => self.signal_dbfs() < self.config.squelch_dbfs,
            SquelchMode::Noise => {
                10.0 * self.noise_power.max(1e-12).log10() > self.config.squelch_dbfs
            }
        };
        self.audio.push(
            (audio, reference),
            mute,
            original,
            self.noise_reduction.stamp(self.epoch),
            self.noise_reduction.observations(),
            output,
        );
        self.update_nr_status();
    }
    fn update_nr_status(&mut self) {
        let enabled = self.config.options.noise_reduction;
        let raw = self.config.mode == Mode::Raw;
        let ready = self.audio.nr_ready();
        let main = if !enabled {
            NrApplication::Disabled
        } else if raw {
            NrApplication::Raw
        } else if !ready {
            NrApplication::WarmingUp
        } else {
            NrApplication::Active
        };
        let synchronized = if self.config.mode == Mode::Wfm {
            self.noise_reduction
                .observations()
                .pilot
                .is_some_and(|p| p.locked)
        } else if self.config.mode == Mode::Am {
            self.am_stereo.audible(self.config.options.audio_mode)
        } else {
            false
        };
        let side = if !enabled {
            NrApplication::Disabled
        } else if raw {
            NrApplication::Raw
        } else if self.config.options.audio_mode == AudioMode::Mono
            || !matches!(self.config.mode, Mode::Wfm | Mode::Am)
        {
            NrApplication::MonoOutput
        } else if !synchronized {
            NrApplication::Unsynchronized
        } else if !ready || self.baseband_nr.as_ref().is_some_and(|nr| !nr.side_ready()) {
            NrApplication::WarmingUp
        } else {
            NrApplication::Active
        };
        let upstream_delay = if let Some(nr) = &self.baseband_nr {
            nr.delay_seconds()
        } else if enabled && self.config.mode == Mode::Wfm {
            crate::nr::WFM_MPX_WINDOW as f64 / f64::from(self.decimator.rate)
        } else {
            0.0
        };
        self.nr_diagnostics.update(
            NrStatus {
                main,
                side,
                delay_seconds: upstream_delay + self.audio.nr_delay_seconds(),
            },
            self.epoch,
            self.source_position,
        );
    }
}
