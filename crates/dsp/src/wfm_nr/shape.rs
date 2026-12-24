use nr_core::{Domain, Frame, Signal, Specification, Stage, TARGETS, smoothing};
use std::f32::consts::{PI, TAU};

pub(super) fn taper(hz: f32, low: f32, high: f32) -> f32 {
    let raised_cosine = |x: f32| (1.0 - (PI * x.clamp(0.0, 1.0)).cos()) * 0.5;
    raised_cosine((hz - low) / 1000.0) * raised_cosine((high - hz) / 1000.0)
}

pub(super) fn treble_response(hz: f32, source: f32, taps: &[f32]) -> f32 {
    let middle = (taps.len() / 2) as f32;
    let response: f32 = taps
        .iter()
        .enumerate()
        .map(|(n, tap)| tap * (TAU * hz * (n as f32 - middle) / source).cos())
        .sum();
    1.0 / response.clamp(0.55, 1.0)
}

pub(crate) struct MainTreble {
    bins: Vec<f32>,
    mix: f32,
    step: f32,
}

impl MainTreble {
    pub fn new(rate: f32, size: usize, limit: f32) -> Self {
        let bins = (0..=size / 2)
            .map(|bin| {
                let hz = bin as f32 * rate / size as f32;
                taper(hz, 11_500.0, (limit + 500.0).min(15_500.0))
            })
            .collect();
        Self {
            bins,
            mix: 0.0,
            step: smoothing(rate, size / 4, 0.20),
        }
    }
}

impl Stage for MainTreble {
    fn specification(&self) -> Specification {
        Specification {
            id: "wfm-main-treble-retention",
            domain: Domain::Spectrum,
            requires: TARGETS,
            provides: TARGETS,
            invalidates: 0,
        }
    }

    fn process(&mut self, frame: &mut Frame<'_>) {
        let synchronized = frame
            .observations
            .audio
            .and_then(|audio| audio.pilot)
            .is_some_and(|pilot| pilot.locked);
        self.mix += self.step * (f32::from(synchronized) - self.mix);
        if let Signal::Spectrum(spectrum) = &mut frame.signal {
            for (target, &mix) in spectrum.targets.iter_mut().zip(&self.bins) {
                *target += self.mix * mix * (1.0 - *target);
            }
        }
    }

    fn reset(&mut self) {
        self.mix = 0.0;
    }
}

pub(super) fn fixed_gain(hz: f32) -> f32 {
    // A broad, stationary side profile. The slopes retain bass and reduce the
    // higher discriminator-noise floor without following the music envelope.
    const POINTS: [(f32, f32); 6] = [
        (0.0, 7.0),
        (400.0, 3.5),
        (1000.0, 4.0),
        (2200.0, 8.0),
        (4000.0, 13.0),
        (15_500.0, 13.0),
    ];
    let db = POINTS.windows(2).find_map(|pair| {
        let [(start, a), (end, b)] = [pair[0], pair[1]];
        (hz <= end).then(|| a + (b - a) * ((hz - start) / (end - start)))
    });
    10.0_f32.powf(-db.unwrap_or(13.0) / 20.0)
}
