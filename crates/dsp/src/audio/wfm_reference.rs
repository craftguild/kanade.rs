use crate::{filters::StereoFir, processing::AudioFilter, wfm_nr::SideRestoration};
use nr_core::AudioNrContext;

pub(super) struct MpxReference {
    samples: Vec<f32>,
    cursor: usize,
}

impl MpxReference {
    pub fn new(delay: usize) -> Self {
        Self {
            samples: vec![0.0; delay],
            cursor: 0,
        }
    }

    pub fn push(&mut self, sample: f32) -> f32 {
        let delayed = std::mem::replace(&mut self.samples[self.cursor], sample);
        self.cursor = (self.cursor + 1) % self.samples.len();
        delayed
    }
}

pub(super) struct WfmReference {
    filter: StereoFir,
    post: AudioFilter,
    emphasis_step: f32,
    previous: [f32; 2],
    current: [f32; 2],
    side: SideRestoration,
}

impl WfmReference {
    pub fn new(source: f32, rate: f32, limit: f32, emphasis_step: f32, post: [f32; 2]) -> Self {
        let filter = StereoFir::new(limit, source);
        let side = SideRestoration::new(source, rate, limit, filter.taps());
        Self {
            filter,
            post: AudioFilter::from_coefficients(post),
            emphasis_step,
            previous: [0.0; 2],
            current: [0.0; 2],
            side,
        }
    }

    pub fn filter_reference(&mut self, sample: [f32; 2]) {
        for (value, filtered) in self.current.iter_mut().zip(self.filter.push(sample)) {
            *value += self.emphasis_step * (filtered - *value);
        }
    }

    pub fn advance_reference(&mut self) {
        self.previous = self.current;
    }

    pub fn delay_seconds(&self) -> f64 {
        self.side.delay_seconds()
    }

    pub fn push(
        &mut self,
        stereo: [f32; 2],
        mute: bool,
        context: AudioNrContext,
        fraction: f32,
    ) -> ([f32; 2], bool, AudioNrContext) {
        let quadratures = self.post.push(std::array::from_fn(|channel| {
            self.previous[channel] + fraction * (self.current[channel] - self.previous[channel])
        }));
        self.side.push(stereo, quadratures, mute, context)
    }
}
