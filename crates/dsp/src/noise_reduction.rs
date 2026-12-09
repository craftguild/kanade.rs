use crate::wfm_noise::WfmNoiseReduction;
use crate::{
    Mode, PilotObservation, SignalObservations, fm_noise::FmNoiseReduction,
    processing::NoiseBlanker, rf_observations::RfObservations,
};
use num_complex::Complex32;

/// Select once per receiver configuration; every filter shares its lifetime.
/// FM estimates continuous discriminator noise after demodulation. Other modes
/// retain input impulse blanking, without assuming FM's noise slope or pilot.
pub struct NoiseReduction {
    filter: Filter,
    observations: SignalObservations,
    rf: Option<RfObservations>,
}

enum Filter {
    Bypass,
    Multiplex(Box<FmNoiseReduction>),
    Stereo(Box<WfmNoiseReduction>),
    Impulse(NoiseBlanker),
}

impl NoiseReduction {
    pub fn new(mode: Mode, enabled: bool, rate: f32, bandwidth: f32) -> Self {
        let filter = match mode {
            Mode::Wfm => Filter::Stereo(Box::new(WfmNoiseReduction::new(rate, enabled))),
            _ if !enabled => Filter::Bypass,
            Mode::Nfm => Filter::Multiplex(Box::new(FmNoiseReduction::new(rate, false, false))),
            Mode::Am | Mode::Dsb | Mode::Usb | Mode::Lsb | Mode::Cw | Mode::Raw => {
                Filter::Impulse(NoiseBlanker::default())
            }
        };
        let sideband_width = bandwidth
            * if matches!(mode, Mode::Usb | Mode::Lsb) {
                1.0
            } else {
                0.5
            };
        Self {
            filter,
            observations: SignalObservations::default(),
            rf: (enabled && !mode.is_fm()).then(|| RfObservations::new(rate, sideband_width)),
        }
    }

    pub fn iq(&mut self, sample: Complex32) -> Complex32 {
        self.observations.input_power = sample.norm_sqr();
        if let Some(observer) = &mut self.rf
            && let Some(sidebands) = observer.push(sample)
        {
            self.observations.sidebands = Some(sidebands);
        }
        match &mut self.filter {
            Filter::Impulse(filter) => filter.push(sample, &self.observations),
            _ => sample,
        }
    }

    pub fn multiplex(&mut self, sample: f32) -> f32 {
        match &mut self.filter {
            Filter::Multiplex(filter) => filter.push(sample, &mut self.observations),
            Filter::Stereo(filter) => filter.push(sample, &mut self.observations),
            _ => sample,
        }
    }

    pub fn delayed_pilot(&self) -> Option<PilotObservation> {
        match &self.filter {
            Filter::Stereo(filter) => Some(filter.delayed_pilot()),
            _ => None,
        }
    }

    pub fn observations(&self) -> SignalObservations {
        self.observations
    }
}
