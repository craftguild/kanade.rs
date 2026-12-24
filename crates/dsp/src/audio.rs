mod evidence;
mod wfm_reference;
use crate::filters::StereoFir;
use crate::main_nr::MainNr;
use crate::processing::AudioFilter;
use crate::{AudioMode, PilotObservation};
use evidence::Evidence;
use nr_core::{AudioNrContext, OriginalIq, SignalObservations, Stamp, stereo_carriers};
use nr_spectral::PilotTracker;
use wfm_reference::{MpxReference, WfmReference};

const AUDIO_BLEND_SECONDS: f32 = 0.030;

pub struct FmStereo {
    pilot: PilotTracker,
    blend: f32,
    blend_alpha: f32,
    pub locked: bool,
    reference: Option<MpxReference>,
}

impl FmStereo {
    pub fn new(rate: f32, reference_delay: Option<usize>) -> Self {
        Self {
            pilot: PilotTracker::new(rate),
            blend: 0.0,
            blend_alpha: 1.0 - (-1.0 / (rate * AUDIO_BLEND_SECONDS)).exp(),
            locked: false,
            reference: reference_delay.map(MpxReference::new),
        }
    }
    pub fn push(
        &mut self,
        mpx: f32,
        input_mpx: f32,
        mode: AudioMode,
        source: Option<PilotObservation>,
    ) -> ([f32; 2], [f32; 2]) {
        let (phase, tracked) = self.pilot.push(mpx);
        let (i, q) = stereo_carriers(phase);
        let difference = mpx * 2.0 * i * self.blend;
        let reference = self.reference.as_mut().map_or([0.0; 2], |delay| {
            let raw = delay.push(input_mpx) * (2.0 * self.blend);
            [raw * i, raw * q]
        });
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
        self.blend += self.blend_alpha * (target - self.blend);
        ([mpx + difference, mpx - difference], reference)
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
    source: f32,
    destination: f32,
    limit: f32,
    main_nr: Option<MainNr>,
    wfm: Option<WfmReference>,
    evidence: Evidence,
    context: Option<AudioNrContext>,
    previous_context: AudioNrContext,
    previous_mute: bool,
    upstream_delay: usize,
    samples: u64,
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
            source,
            destination,
            limit: cutoff.min(destination * 0.45),
            main_nr: None,
            wfm: None,
            evidence: Evidence::new(0),
            context: None,
            previous_context: AudioNrContext::default(),
            previous_mute: true,
            upstream_delay: 0,
            samples: 0,
        }
    }
    pub fn with_filters(mut self, rate: f32, high_pass: f32, low_pass: f32) -> Self {
        self.post = AudioFilter::new(rate, high_pass, low_pass);
        self
    }
    pub fn with_wfm_restoration(mut self, enabled: bool) -> Self {
        if enabled {
            self.wfm = Some(WfmReference::new(
                self.source,
                self.destination,
                self.limit,
                self.emphasis_alpha,
                self.post.coefficients(),
            ));
        }
        self
    }
    pub fn with_nr(mut self, enabled: bool, upstream_delay: usize) -> Self {
        if enabled {
            self.main_nr = Some(MainNr::new(
                self.source,
                self.destination,
                self.limit,
                self.filter.taps(),
                self.emphasis_alpha,
                self.post.coefficients(),
                self.wfm.is_some(),
            ));
            self.upstream_delay = upstream_delay;
            self.evidence = Evidence::new(upstream_delay);
        }
        self
    }
    pub fn nr_ready(&self) -> bool {
        self.main_nr.as_ref().is_none_or(|nr| nr.ready())
    }
    pub fn nr_delay_seconds(&self) -> f64 {
        self.main_nr.as_ref().map_or(0.0, MainNr::delay_seconds)
            + self.wfm.as_ref().map_or(0.0, WfmReference::delay_seconds)
    }
    pub fn context(&self) -> Option<AudioNrContext> {
        self.context
    }
    pub fn push(
        &mut self,
        (sample, reference): ([f32; 2], [f32; 2]),
        mute: bool,
        original: OriginalIq<'_>,
        mut stamp: Stamp,
        observations: SignalObservations,
        output: &mut Vec<f32>,
    ) {
        stamp.delay_samples = self.upstream_delay + 63;
        if self.previous_context.source.rate == 0.0 {
            self.previous_context.source = Stamp {
                end_sample: stamp.end_sample.saturating_sub(1),
                ..stamp
            };
        }
        let (context, delayed_mute) = self.evidence.push(stamp, observations, mute);
        let mute = if self.main_nr.is_some() {
            delayed_mute
        } else {
            mute
        };
        let mut sample = self.filter.push(sample);
        for (channel, value) in sample.iter_mut().enumerate() {
            self.emphasis[channel] += self.emphasis_alpha * (*value - self.emphasis[channel]);
            *value = self.emphasis[channel];
        }
        if let Some(wfm) = &mut self.wfm {
            wfm.filter_reference(reference);
        }
        self.phase += self.rate_ratio;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            let fraction = (1.0 - self.phase / self.rate_ratio) as f32;
            let mut values = self.post.push([
                self.previous[0] + fraction * (sample[0] - self.previous[0]),
                self.previous[1] + fraction * (sample[1] - self.previous[1]),
            ]);
            let mut context = if fraction < 1.0 {
                self.previous_context
            } else {
                context
            };
            self.samples += 1;
            context.audio_sample = self.samples;
            context.audio_rate = self.destination;
            let mut mute = if self.main_nr.is_some() && fraction < 1.0 {
                self.previous_mute
            } else {
                mute
            };
            if let Some(wfm) = &mut self.wfm {
                // Main NR receives the source context of the same delayed M/D pair.
                (values, mute, context) = wfm.push(values, mute, context, fraction);
            }
            let mute = if let Some(nr) = &mut self.main_nr {
                let (filtered, delayed) = nr.push(values, mute, context, original);
                values = filtered;
                self.context = nr.context;
                delayed
            } else {
                self.context = Some(context);
                mute
            };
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
        if let Some(wfm) = &mut self.wfm {
            wfm.advance_reference();
        }
        self.previous = sample;
        self.previous_context = context;
        self.previous_mute = mute;
    }
}
