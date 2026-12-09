use crate::filters::StereoFir;
use crate::processing::AudioFilter;
use crate::{AudioMode, PilotObservation, nr_parameters::pilot, pilot::PilotTracker};

pub struct FmStereo {
    pilot: PilotTracker,
    blend: f32,
    rate: f32,
    pub locked: bool,
}

impl FmStereo {
    pub fn new(rate: f32) -> Self {
        Self {
            pilot: PilotTracker::new(rate),
            blend: 0.0,
            rate,
            locked: false,
        }
    }
    pub fn push(
        &mut self,
        mpx: f32,
        mode: AudioMode,
        source: Option<PilotObservation>,
    ) -> [f32; 2] {
        let (phase, tracked) = self.pilot.push(mpx);
        let difference = mpx * 2.0 * (2.0 * phase).cos() * self.blend;
        // NR must not manufacture lock, and forcing full separation never
        // bypasses carrier synchronization. Source confidence is delay-aligned.
        let usable = tracked.locked && source.is_some_and(|p| p.locked);
        let target = if usable {
            match mode {
                AudioMode::Mono => 0.0,
                AudioMode::Auto => source.map_or(0.0, |p| p.confidence),
                AudioMode::ForceStereo => 1.0,
            }
        } else {
            0.0
        };
        self.locked = usable && target > 0.0;
        self.blend +=
            (1.0 - (-1.0 / (self.rate * pilot::AUDIO_BLEND_SECONDS)).exp()) * (target - self.blend);
        [mpx + difference, mpx - difference]
    }
}

pub struct Audio {
    post: AudioFilter,
    filter: StereoFir,
    rate_ratio: f64,
    phase: f64,
    previous: [f32; 2],
    emphasis: [f32; 2],
    emphasis_alpha: f32,
    envelope: f32,
    automatic_gain: bool,
}

impl Audio {
    pub fn new(source: f32, destination: f32, cutoff: f32, emphasis_us: f32, agc: bool) -> Self {
        Self {
            post: AudioFilter::new(destination, 0.0, 0.0),
            filter: StereoFir::new(cutoff.min(destination * 0.45), source),
            rate_ratio: destination as f64 / source as f64,
            phase: 0.0,
            previous: [0.0; 2],
            emphasis: [0.0; 2],
            emphasis_alpha: if emphasis_us > 0.0 {
                1.0 - (-1.0 / (source * emphasis_us * 1e-6)).exp()
            } else {
                1.0
            },
            envelope: 0.1,
            automatic_gain: agc,
        }
    }
    pub fn with_filters(mut self, rate: f32, high_pass: f32, low_pass: f32) -> Self {
        self.post = AudioFilter::new(rate, high_pass, low_pass);
        self
    }
    pub fn push(&mut self, sample: [f32; 2], mute: bool, output: &mut Vec<f32>) {
        let mut sample = self.filter.push(sample);
        for (channel, value) in sample.iter_mut().enumerate() {
            self.emphasis[channel] += self.emphasis_alpha * (*value - self.emphasis[channel]);
            *value = self.emphasis[channel];
        }
        self.phase += self.rate_ratio;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            let fraction = (1.0 - self.phase / self.rate_ratio) as f32;
            let values = self.post.push([
                self.previous[0] + fraction * (sample[0] - self.previous[0]),
                self.previous[1] + fraction * (sample[1] - self.previous[1]),
            ]);
            let peak = values[0].abs().max(values[1].abs());
            let speed = if peak > self.envelope { 0.005 } else { 0.00005 };
            self.envelope += speed * (peak - self.envelope);
            let gain = if self.automatic_gain {
                (0.3 / self.envelope.max(0.01)).min(30.0)
            } else {
                1.0
            };
            for value in values {
                output.push(if mute {
                    0.0
                } else {
                    (value * gain).clamp(-1.0, 1.0)
                });
            }
        }
        self.previous = sample;
    }
}
