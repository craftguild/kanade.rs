use crate::{Domain, Frame, Geometry};

pub const POWER: u8 = 1;
pub const NOISE: u8 = 2;
pub const TARGETS: u8 = 4;
pub const PRESENCE: u8 = 8;

#[derive(Clone, Copy, Debug)]
pub struct Specification {
    pub id: &'static str,
    pub domain: Domain,
    pub requires: u8,
    pub provides: u8,
    pub invalidates: u8,
}

pub trait Stage: Send {
    fn specification(&self) -> Specification;
    fn process(&mut self, frame: &mut Frame<'_>);
    /// Declared geometry allows composition to reject incompatible stages.
    fn geometry(&self) -> Option<Geometry> {
        None
    }
    /// Reset recurrence; geometry changes require construction of a new stage.
    fn reset(&mut self);
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PipelineError {
    #[error("Stage {0} has a different signal domain")]
    Domain(&'static str),
    #[error("Stage {0} is missing required derived data")]
    Missing(&'static str),
    #[error("Stage {0} has incompatible sample/window geometry")]
    Geometry(&'static str),
}

pub struct Pipeline {
    domain: Domain,
    stages: Vec<Box<dyn Stage>>,
    geometry: Option<Geometry>,
}

impl Pipeline {
    pub fn new(
        domain: Domain,
        initial_data: u8,
        stages: Vec<Box<dyn Stage>>,
    ) -> Result<Self, PipelineError> {
        let mut available = initial_data;
        let mut geometry = None;
        for stage in &stages {
            let spec = stage.specification();
            if spec.domain != domain {
                return Err(PipelineError::Domain(spec.id));
            }
            if available & spec.requires != spec.requires {
                return Err(PipelineError::Missing(spec.id));
            }
            if let Some(current) = stage.geometry() {
                if geometry.is_some_and(|expected| expected != current) {
                    return Err(PipelineError::Geometry(spec.id));
                }
                geometry = Some(current);
            }
            available = (available & !spec.invalidates) | spec.provides;
        }
        Ok(Self {
            domain,
            stages,
            geometry,
        })
    }

    pub fn process(&mut self, frame: &mut Frame<'_>) -> Result<(), PipelineError> {
        if frame.signal.domain() != self.domain {
            return Err(PipelineError::Domain("input"));
        }
        if self.geometry.is_some_and(|g| g.rate != frame.stamp.rate) {
            return Err(PipelineError::Geometry("input"));
        }
        if let crate::Signal::Spectrum(data) = &frame.signal {
            let count = data.bins.len() / 2 + 1;
            let lengths = [
                data.powers.len(),
                data.current_powers.len(),
                data.noise.len(),
                data.reference.len(),
                data.presence.len(),
                data.shape.len(),
                data.targets.len(),
            ];
            if self
                .geometry
                .is_some_and(|g| g.size != data.bins.len() || g.hop != data.hop)
                || lengths.iter().any(|length| *length != count)
            {
                return Err(PipelineError::Geometry("input"));
            }
        }
        let length = match &frame.signal {
            crate::Signal::Complex(samples) => samples.len(),
            crate::Signal::Multiplex(samples) => samples.len(),
            _ => 0,
        };
        if frame.stamp.end_sample < length as u64 {
            return Err(PipelineError::Geometry("input clock"));
        }
        let stamp = frame.stamp;
        match &mut frame.signal {
            crate::Signal::Complex(samples) if samples.len() > 1 => {
                let length = samples.len();
                for (index, sample) in samples.iter_mut().enumerate() {
                    let mut sample_stamp = stamp;
                    sample_stamp.end_sample = stamp.end_sample - (length - 1 - index) as u64;
                    let mut sample_frame = Frame {
                        original: frame.original,
                        stamp: sample_stamp,
                        signal: crate::Signal::Complex(std::slice::from_mut(sample)),
                        observations: frame.observations,
                    };
                    for stage in &mut self.stages {
                        stage.process(&mut sample_frame);
                    }
                    frame.stamp.delay_samples = sample_frame.stamp.delay_samples;
                }
            }
            crate::Signal::Multiplex(samples) if samples.len() > 1 => {
                let length = samples.len();
                for (index, sample) in samples.iter_mut().enumerate() {
                    let mut sample_stamp = stamp;
                    sample_stamp.end_sample = stamp.end_sample - (length - 1 - index) as u64;
                    let mut sample_frame = Frame {
                        original: frame.original,
                        stamp: sample_stamp,
                        signal: crate::Signal::Multiplex(std::slice::from_mut(sample)),
                        observations: frame.observations,
                    };
                    for stage in &mut self.stages {
                        stage.process(&mut sample_frame);
                    }
                    frame.stamp.delay_samples = sample_frame.stamp.delay_samples;
                }
            }
            _ => {
                for stage in &mut self.stages {
                    stage.process(frame);
                }
            }
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    pub fn geometry(&self) -> Option<Geometry> {
        self.geometry
    }
}
