use crate::Stft;
use nr_core::{Domain, Frame, PilotObservation, Signal, Specification, Stage};

/// One full-band path, or disjoint main and difference-region reconstructions.
pub struct MultiplexFilter {
    main: Stft,
    side: Option<Stft>,
    alignment: Vec<f32>,
    cursor: usize,
    pilots: Vec<PilotObservation>,
    pilot_cursor: usize,
}

impl MultiplexFilter {
    pub fn new(main: Stft, side: Option<Stft>) -> Self {
        if let Some(side) = &side {
            assert_eq!(main.rate(), side.rate(), "Reconstruction rates differ");
        }
        let difference = side
            .as_ref()
            .map_or(0, |side| main.delay_samples() - side.delay_samples());
        let delay = main.delay_samples();
        Self {
            main,
            side,
            alignment: vec![0.0; difference],
            cursor: 0,
            pilots: vec![PilotObservation::default(); delay],
            pilot_cursor: 0,
        }
    }
}

impl Stage for MultiplexFilter {
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(nr_core::Geometry::stream(self.main.rate()))
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "spectral-multiplex-reconstruction",
            domain: Domain::Multiplex,
            requires: 0,
            provides: 0,
            invalidates: u8::MAX,
        }
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Multiplex(samples) = &mut frame.signal else {
            return;
        };
        let length = samples.len();
        for (index, sample) in samples.iter_mut().enumerate() {
            let mut stamp = frame.stamp;
            stamp.end_sample -= (length - 1 - index) as u64;
            let delayed = self.pilots[self.pilot_cursor];
            self.pilots[self.pilot_cursor] = frame.observations.pilot.unwrap_or_default();
            self.pilot_cursor = (self.pilot_cursor + 1) % self.pilots.len();
            let mut output = self
                .main
                .push(*sample, frame.original, stamp, frame.observations);
            if let Some(side) = &mut self.side {
                let current = side.push(*sample, frame.original, stamp, frame.observations);
                let aligned = if self.alignment.is_empty() {
                    current
                } else {
                    let old = self.alignment[self.cursor];
                    self.alignment[self.cursor] = current;
                    self.cursor = (self.cursor + 1) % self.alignment.len();
                    old
                };
                output += aligned;
            }
            *sample = output;
            frame.observations.delayed_pilot = Some(delayed);
        }
        frame.stamp.delay_samples += self.main.delay_samples();
    }
    fn reset(&mut self) {
        self.main.reset();
        if let Some(side) = &mut self.side {
            side.reset();
        }
        self.alignment.fill(0.0);
        self.pilots.fill(PilotObservation::default());
        self.cursor = 0;
        self.pilot_cursor = 0;
    }
}
